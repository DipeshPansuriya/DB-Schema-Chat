//! The walker: lowers what `sqlparser` read into our tree. It is total. Every struct is destructured naming every
//! field (no `..`), and every `match` on a parser enum ends in a refusing arm. So a new parser version fails to
//! compile or refuses; it cannot pass something unseen. What is not lowered here does not exist for the printer.

use dbsc_core::{DbKind, Rejection};
use sqlparser::ast;

use crate::names;
use crate::tree::*;

pub(crate) type Lowered<T> = Result<T, Rejection>;

/// Deeper trees than this are not a report query, and walking or printing them costs stack.
const MAX_TREE_DEPTH: usize = 200;

pub(crate) const RECURSIVE: &str =
    "Recursive queries are not allowed. Write it without recursion, for a calendar with generate_series.";
pub(crate) const NOT_ONE_SELECT: &str = "Only a single SELECT is allowed.";

fn not_allowed(what: &str) -> Rejection {
    Rejection::fixable(format!("Not allowed in a query: {what}."))
}

/// Writes and locks.
fn forbidden(what: &str) -> Rejection {
    Rejection::new(format!("Not allowed in a query: {what}."))
}

/// How tightly PostgreSQL and SQL Server bind, loosest first. SQL Server's `&`, `|` and `^` sit with `+` and `-`.
mod level {
    pub const OR: u8 = 0;
    pub const AND: u8 = 1;
    pub const NOT: u8 = 2;
    pub const IS: u8 = 3;
    pub const COMPARE: u8 = 4;
    pub const PREDICATE: u8 = 5;
    pub const OTHER: u8 = 6;
    pub const ADD: u8 = 7;
    pub const MULTIPLY: u8 = 8;
    pub const POWER: u8 = 9;
    pub const TIME_ZONE: u8 = 10;
    pub const TIGHT: u8 = 11;
}

fn operator_level(op: &ast::BinaryOperator, kind: DbKind) -> u8 {
    use ast::BinaryOperator as B;
    match op {
        B::Or => level::OR,
        B::And => level::AND,
        B::Gt | B::Lt | B::GtEq | B::LtEq | B::Eq | B::NotEq => level::COMPARE,
        B::Plus | B::Minus => level::ADD,
        B::BitwiseAnd | B::BitwiseOr | B::BitwiseXor if kind == DbKind::SqlServer => level::ADD,
        B::Multiply | B::Divide | B::Modulo => level::MULTIPLY,
        B::PGExp => level::POWER,
        _ => level::OTHER,
    }
}

/// An `AT TIME ZONE` that no bracket surrounds.
fn bare_time_zone(expr: &ast::Expr) -> bool {
    use ast::Expr as E;
    match expr {
        E::AtTimeZone { .. } => true,
        E::BinaryOp { left, right, .. } => bare_time_zone(left) || bare_time_zone(right),
        E::UnaryOp { expr, .. } | E::Cast { kind: ast::CastKind::DoubleColon, expr, .. } => bare_time_zone(expr),
        _ => false,
    }
}

/// The level of an expression as written without brackets of its own.
fn binding(expr: &ast::Expr, kind: DbKind) -> u8 {
    use ast::Expr as E;
    match expr {
        E::BinaryOp { op, .. } => operator_level(op, kind),
        E::UnaryOp { op: ast::UnaryOperator::Not, .. } => level::NOT,
        E::IsNull(_) | E::IsNotNull(_) | E::IsTrue(_) | E::IsNotTrue(_) | E::IsFalse(_) | E::IsNotFalse(_) => level::IS,
        E::IsDistinctFrom(..) | E::IsNotDistinctFrom(..) => level::IS,
        E::AnyOp { .. } | E::AllOp { .. } => level::COMPARE,
        E::Between { .. } | E::In { .. } | E::Like { .. } | E::ILike { .. } => level::PREDICATE,
        // Proof step 4: SQL Server reads `a + t AT TIME ZONE z` as `(a + t) AT TIME ZONE z`.
        E::AtTimeZone { .. } if kind == DbKind::SqlServer => level::OTHER,
        E::AtTimeZone { .. } => level::TIME_ZONE,
        _ => level::TIGHT,
    }
}

/// A field that must be empty.
fn empty(is_empty: bool, what: &str) -> Lowered<()> {
    if is_empty { Ok(()) } else { Err(not_allowed(what)) }
}

pub(crate) struct Lowering {
    pub kind: DbKind,
    /// True only when reading the printer's own text again, which writes `pg_catalog.` before plain functions.
    pub printed: bool,
    depth: usize,
}

impl Lowering {
    pub fn new(kind: DbKind, printed: bool) -> Self {
        Self { kind, printed, depth: 0 }
    }

    fn postgres(&self) -> bool {
        self.kind == DbKind::Postgres
    }

    /// The tree is printed with brackets as the parser read it, so it must have read the order as the server does.
    /// Where an operand binds more loosely than its place allows, the two read it differently: ask for brackets.
    fn ordered(&self, operand: &ast::Expr, least: u8) -> Lowered<()> {
        if binding(operand, self.kind) < least {
            return Err(Rejection::fixable("Add brackets to make the order of the operators clear."));
        }
        Ok(())
    }

    fn only_postgres(&self, what: &str) -> Lowered<()> {
        empty(self.postgres(), what)
    }

    fn only_sql_server(&self, what: &str) -> Lowered<()> {
        empty(!self.postgres(), what)
    }

    fn deeper<T>(&mut self, work: impl FnOnce(&mut Self) -> Lowered<T>) -> Lowered<T> {
        if self.depth >= MAX_TREE_DEPTH {
            return Err(Rejection::fixable("The SQL is nested too deeply."));
        }
        self.depth += 1;
        let result = work(self);
        self.depth -= 1;
        result
    }

    /// A name as the server will read it.
    fn name(&self, ident: &ast::Ident) -> Lowered<Name> {
        let ast::Ident { value, quote_style, span: _ } = ident;
        let name = match (self.kind, quote_style) {
            (DbKind::Postgres, None) => value.to_ascii_lowercase(),
            (DbKind::Postgres, Some('"')) => value.clone(),
            (DbKind::Postgres, Some(_)) => return Err(Rejection::fixable("Only double quotes may be used around names.")),
            (DbKind::SqlServer, None) if value.starts_with(['@', '#', '$']) => {
                return Err(if value.starts_with("@@") { forbidden(value) } else { not_allowed(value) });
            }
            (DbKind::SqlServer, None | Some('"' | '[' | '\'')) => value.clone(),
            (DbKind::SqlServer, Some(_)) => return Err(not_allowed("this kind of quoting")),
        };
        let too_long = match self.kind {
            DbKind::Postgres => name.len() > 63,
            DbKind::SqlServer => name.encode_utf16().count() > 128,
        };
        if name.is_empty() || too_long || name.chars().any(char::is_control) || name.trim() != name {
            return Err(Rejection::fixable("A name is empty, too long, or starts or ends with a space."));
        }
        // Proof step 4: SQL Server does not give this one back.
        if !self.postgres() && name.contains('\u{ffff}') {
            return Err(Rejection::fixable("A name holds a character the database cannot keep."));
        }
        Ok(name)
    }

    fn names(&self, idents: &[ast::Ident]) -> Lowered<Vec<Name>> {
        idents.iter().map(|ident| self.name(ident)).collect()
    }

    fn idents<'a>(&self, name: &'a ast::ObjectName) -> Lowered<Vec<&'a ast::Ident>> {
        let ast::ObjectName(parts) = name;
        parts
            .iter()
            .map(|part| match part {
                ast::ObjectNamePart::Identifier(ident) => Ok(ident),
                ast::ObjectNamePart::Function(_) => Err(not_allowed("a computed name")),
            })
            .collect()
    }

    fn object_name(&self, name: &ast::ObjectName) -> Lowered<Vec<Name>> {
        self.idents(name)?.into_iter().map(|ident| self.name(ident)).collect()
    }

    pub fn query(&mut self, query: &ast::Query) -> Lowered<Query> {
        self.deeper(|this| {
            let ast::Query {
                with,
                body,
                order_by,
                limit_clause,
                fetch,
                locks,
                for_clause,
                settings,
                format_clause,
                pipe_operators,
            } = query;
            if !locks.is_empty() {
                return Err(forbidden("a locking clause"));
            }
            empty(for_clause.is_none(), "FOR XML, JSON or BROWSE")?;
            empty(settings.is_none() && format_clause.is_none() && pipe_operators.is_empty(), "a query option")?;
            let with = match with {
                None => Vec::new(),
                Some(with) => {
                    let ast::With { with_token: _, recursive, cte_tables } = with;
                    if *recursive {
                        return Err(Rejection::fixable(RECURSIVE));
                    }
                    cte_tables.iter().map(|cte| this.cte(cte)).collect::<Lowered<_>>()?
                }
            };
            let body = this.body(body)?;
            let order_by = match order_by {
                None => Vec::new(),
                Some(ast::OrderBy { kind, interpolate }) => {
                    empty(interpolate.is_none(), "INTERPOLATE")?;
                    match kind {
                        ast::OrderByKind::Expressions(list) => this.orders(list)?,
                        _ => return Err(not_allowed("ORDER BY ALL")),
                    }
                }
            };
            let (mut limit, mut offset) = (None, None);
            match limit_clause {
                None => {}
                Some(ast::LimitClause::LimitOffset { limit: rows, offset: skip, limit_by }) => {
                    empty(limit_by.is_empty(), "LIMIT BY")?;
                    if let Some(rows) = rows {
                        this.only_postgres("LIMIT (SQL Server has TOP and OFFSET FETCH)")?;
                        limit = Some(this.boxed(rows)?);
                    }
                    if let Some(ast::Offset { value, rows: _ }) = skip {
                        offset = Some(this.boxed(value)?);
                    }
                }
                Some(_) => return Err(not_allowed("LIMIT with two numbers")),
            }
            let fetch = match fetch {
                None => None,
                Some(ast::Fetch { with_ties, percent, quantity: Some(quantity) }) => {
                    Some(Fetch { ties: *with_ties, percent: *percent, quantity: this.boxed(quantity)? })
                }
                Some(_) => return Err(not_allowed("FETCH without a number")),
            };
            Ok(Query { with, body, order_by, limit, offset, fetch })
        })
    }

    fn cte(&mut self, cte: &ast::Cte) -> Lowered<Cte> {
        let ast::Cte { alias, query, from, materialized, closing_paren_token: _ } = cte;
        empty(from.is_none(), "a WITH option")?;
        // Only the printer writes MATERIALIZED, so only its own text may hold it.
        let materialized = match materialized {
            None => false,
            Some(ast::CteAsMaterialized::Materialized) if self.printed && self.postgres() => true,
            Some(ast::CteAsMaterialized::Materialized | ast::CteAsMaterialized::NotMaterialized) => {
                return Err(not_allowed("a WITH option"));
            }
        };
        let alias = self.alias(alias)?;
        Ok(Cte { name: alias.name, columns: alias.columns, materialized, query: self.query(query)? })
    }

    fn alias(&mut self, alias: &ast::TableAlias) -> Lowered<Alias> {
        let ast::TableAlias { explicit: _, name, columns, at } = alias;
        empty(at.is_none(), "AT")?;
        let columns = columns
            .iter()
            .map(|column| {
                let ast::TableAliasColumnDef { name, data_type } = column;
                empty(data_type.is_none(), "a column type in an alias")?;
                self.name(name)
            })
            .collect::<Lowered<_>>()?;
        Ok(Alias { name: self.name(name)?, columns })
    }

    fn optional_alias(&mut self, alias: &Option<ast::TableAlias>) -> Lowered<Option<Alias>> {
        alias.as_ref().map(|alias| self.alias(alias)).transpose()
    }

    fn body(&mut self, body: &ast::SetExpr) -> Lowered<Body> {
        self.deeper(|this| match body {
            ast::SetExpr::Select(select) => Ok(Body::Select(Box::new(this.select(select)?))),
            ast::SetExpr::Query(query) => {
                let query = this.query(query)?;
                // Brackets alone add nothing.
                Ok(
                    if query.with.is_empty()
                        && query.order_by.is_empty()
                        && query.limit.is_none()
                        && query.offset.is_none()
                        && query.fetch.is_none()
                    {
                        query.body
                    } else {
                        Body::Nested(Box::new(query))
                    },
                )
            }
            ast::SetExpr::SetOperation { left, op, set_quantifier, right } => {
                let op = match op {
                    ast::SetOperator::Union => SetOp::Union,
                    ast::SetOperator::Except => SetOp::Except,
                    ast::SetOperator::Intersect => SetOp::Intersect,
                    _ => return Err(not_allowed("MINUS")),
                };
                let quantifier = match set_quantifier {
                    ast::SetQuantifier::None => Quantifier::None,
                    ast::SetQuantifier::All => Quantifier::All,
                    ast::SetQuantifier::Distinct => Quantifier::Distinct,
                    _ => return Err(not_allowed("BY NAME")),
                };
                let left = Box::new(this.body(left)?);
                let right = Box::new(this.body(right)?);
                // Proof step 4: SQL Server takes no ORDER BY inside a side of a set operation.
                let ordered = |side: &Body| matches!(side, Body::Nested(query) if !query.order_by.is_empty());
                if !this.postgres() && (ordered(&left) || ordered(&right)) {
                    return Err(Rejection::fixable("ORDER BY may only come after the whole UNION, EXCEPT or INTERSECT."));
                }
                Ok(Body::Set { op, quantifier, left, right })
            }
            ast::SetExpr::Values(values) => {
                let ast::Values { explicit_row, value_keyword, rows } = values;
                empty(!explicit_row && !value_keyword, "VALUES ROW")?;
                let rows = rows.iter().map(|row| this.exprs(&row.content)).collect::<Lowered<_>>()?;
                Ok(Body::Values(rows))
            }
            ast::SetExpr::Insert(_) | ast::SetExpr::Update(_) | ast::SetExpr::Delete(_) | ast::SetExpr::Merge(_) => {
                Err(forbidden("a statement that writes"))
            }
            _ => Err(not_allowed("TABLE")),
        })
    }

    fn select(&mut self, select: &ast::Select) -> Lowered<Select> {
        let ast::Select {
            select_token: _,
            optimizer_hints,
            distinct,
            select_modifiers,
            top,
            top_before_distinct,
            projection,
            exclude,
            into,
            from,
            lateral_views,
            prewhere,
            selection,
            connect_by,
            group_by,
            cluster_by,
            distribute_by,
            sort_by,
            having,
            named_window,
            qualify,
            window_before_qualify: _,
            value_table_mode,
            flavor,
        } = select;
        if into.is_some() {
            return Err(forbidden("SELECT INTO"));
        }
        empty(optimizer_hints.is_empty() && select_modifiers.is_none(), "a query hint")?;
        empty(exclude.is_none() && lateral_views.is_empty() && prewhere.is_none(), "this SELECT option")?;
        empty(connect_by.is_empty() && cluster_by.is_empty() && distribute_by.is_empty(), "this clause")?;
        empty(sort_by.is_empty() && qualify.is_none() && value_table_mode.is_none(), "this clause")?;
        empty(matches!(flavor, ast::SelectFlavor::Standard), "FROM before SELECT")?;
        let distinct = match distinct {
            None => Distinct::No,
            Some(ast::Distinct::All) => Distinct::All,
            Some(ast::Distinct::Distinct) => Distinct::Yes,
            Some(ast::Distinct::On(list)) => {
                self.only_postgres("DISTINCT ON")?;
                Distinct::On(self.exprs(list)?)
            }
        };
        let top = match top {
            None => None,
            Some(ast::Top { with_ties, percent, quantity }) => {
                self.only_sql_server("TOP")?;
                empty(!(*top_before_distinct && distinct != Distinct::No), "TOP before DISTINCT")?;
                let quantity = match quantity {
                    Some(ast::TopQuantity::Constant(number)) => Box::new(Expr::Number(number.to_string())),
                    Some(ast::TopQuantity::Expr(expr)) => self.boxed(expr)?,
                    None => return Err(not_allowed("TOP without a number")),
                };
                Some(Top { quantity, percent: *percent, ties: *with_ties })
            }
        };
        let items = projection.iter().map(|item| self.item(item)).collect::<Lowered<Vec<_>>>()?;
        empty(!items.is_empty(), "a SELECT without columns")?;
        let from = from.iter().map(|from| self.table_with_joins(from)).collect::<Lowered<_>>()?;
        let filter = self.optional(selection.as_ref())?;
        let group_by = match group_by {
            ast::GroupByExpr::Expressions(list, modifiers) => {
                empty(modifiers.is_empty(), "WITH ROLLUP or WITH CUBE; write ROLLUP(...) or CUBE(...)")?;
                list.iter().map(|expr| self.grouping(expr)).collect::<Lowered<_>>()?
            }
            ast::GroupByExpr::All(_) => return Err(not_allowed("GROUP BY ALL")),
        };
        let having = self.optional(having.as_ref())?;
        let windows = named_window
            .iter()
            .map(|ast::NamedWindowDefinition(name, window)| match window {
                ast::NamedWindowExpr::WindowSpec(spec) => Ok((self.name(name)?, self.window(spec)?)),
                _ => Err(not_allowed("a window named after another")),
            })
            .collect::<Lowered<_>>()?;
        Ok(Select { distinct, top, items, from, filter, group_by, having, windows })
    }

    fn item(&mut self, item: &ast::SelectItem) -> Lowered<Item> {
        match item {
            ast::SelectItem::UnnamedExpr(expr) => Ok(Item::Expr { expr: self.expr(expr)?, alias: None }),
            ast::SelectItem::ExprWithAlias { expr, alias } => {
                let expr = self.expr(expr)?;
                Ok(Item::Expr { expr, alias: Some(self.name(alias)?) })
            }
            ast::SelectItem::Wildcard(options) => {
                self.plain_star(options)?;
                Ok(Item::Star)
            }
            ast::SelectItem::QualifiedWildcard(kind, options) => {
                self.plain_star(options)?;
                match kind {
                    ast::SelectItemQualifiedWildcardKind::ObjectName(name) => Ok(Item::QualifiedStar(self.object_name(name)?)),
                    _ => Err(not_allowed("this use of *")),
                }
            }
            _ => Err(not_allowed("several names for one column")),
        }
    }

    fn plain_star(&self, options: &ast::WildcardAdditionalOptions) -> Lowered<()> {
        let ast::WildcardAdditionalOptions {
            wildcard_token: _,
            opt_ilike,
            opt_exclude,
            opt_except,
            opt_replace,
            opt_rename,
            opt_alias,
        } = options;
        empty(
            opt_ilike.is_none()
                && opt_exclude.is_none()
                && opt_except.is_none()
                && opt_replace.is_none()
                && opt_rename.is_none()
                && opt_alias.is_none(),
            "an option on *",
        )
    }

    fn table_with_joins(&mut self, table: &ast::TableWithJoins) -> Lowered<From> {
        let ast::TableWithJoins { relation, joins } = table;
        let first = self.factor(relation)?;
        let joins = joins.iter().map(|join| self.join(join)).collect::<Lowered<_>>()?;
        Ok(From { first, joins })
    }

    fn join(&mut self, join: &ast::Join) -> Lowered<Join> {
        let ast::Join { relation, global, join_operator } = join;
        empty(!global, "GLOBAL JOIN")?;
        use ast::JoinOperator as Op;
        let (kind, constraint) = match join_operator {
            Op::Join(on) | Op::Inner(on) => (JoinKind::Inner, Some(on)),
            Op::Left(on) | Op::LeftOuter(on) => (JoinKind::Left, Some(on)),
            Op::Right(on) | Op::RightOuter(on) => (JoinKind::Right, Some(on)),
            Op::FullOuter(on) => (JoinKind::Full, Some(on)),
            Op::CrossJoin(on) => (JoinKind::Cross, Some(on)),
            Op::CrossApply => (JoinKind::CrossApply, None),
            Op::OuterApply => (JoinKind::OuterApply, None),
            _ => return Err(not_allowed("this kind of join")),
        };
        if constraint.is_none() {
            self.only_sql_server("APPLY")?;
        }
        let factor = self.factor(relation)?;
        let on = match constraint {
            None | Some(ast::JoinConstraint::None) => On::None,
            Some(ast::JoinConstraint::On(expr)) => On::Expr(self.expr(expr)?),
            Some(ast::JoinConstraint::Using(columns)) => {
                self.only_postgres("USING")?;
                let columns = columns
                    .iter()
                    .map(|column| match self.object_name(column)?.as_slice() {
                        [one] => Ok(one.clone()),
                        _ => Err(not_allowed("a long name in USING")),
                    })
                    .collect::<Lowered<_>>()?;
                On::Using(columns)
            }
            Some(ast::JoinConstraint::Natural) => {
                self.only_postgres("NATURAL")?;
                On::Natural
            }
            Some(_) => return Err(not_allowed("this join condition")),
        };
        Ok(Join { kind, factor, on })
    }

    fn factor(&mut self, factor: &ast::TableFactor) -> Lowered<Factor> {
        self.deeper(|this| match factor {
            ast::TableFactor::Table {
                name,
                alias,
                args,
                with_hints,
                version,
                with_ordinality,
                partitions,
                json_path,
                sample,
                index_directives,
                inheritance,
            } => {
                if !with_hints.is_empty() || !index_directives.is_empty() {
                    return Err(forbidden("a table hint"));
                }
                empty(version.is_none() && !with_ordinality && partitions.is_empty(), "a table option")?;
                empty(json_path.is_none() && sample.is_none() && inheritance.is_none(), "a table option")?;
                let alias = this.optional_alias(alias)?;
                match args {
                    None => Ok(Factor::Table { name: this.object_name(name)?, alias }),
                    Some(ast::TableFunctionArgs { args, settings }) => {
                        empty(settings.is_none(), "a table setting")?;
                        this.series(false, name, args, alias)
                    }
                }
            }
            ast::TableFactor::Function { lateral, name, args, with_ordinality, alias } => {
                empty(!with_ordinality, "WITH ORDINALITY")?;
                let alias = this.optional_alias(alias)?;
                this.series(*lateral, name, args, alias)
            }
            ast::TableFactor::Derived { lateral, subquery, alias, sample } => {
                empty(sample.is_none(), "TABLESAMPLE")?;
                if *lateral {
                    this.only_postgres("LATERAL")?;
                }
                let query = Box::new(this.query(subquery)?);
                Ok(Factor::Derived { lateral: *lateral, query, alias: this.optional_alias(alias)? })
            }
            ast::TableFactor::NestedJoin { table_with_joins, alias } => {
                empty(alias.is_none(), "a name for a bracketed join")?;
                Ok(Factor::Nested(Box::new(this.table_with_joins(table_with_joins)?)))
            }
            _ => Err(not_allowed("this kind of table")),
        })
    }

    /// The only table function is `generate_series`.
    fn series(
        &mut self,
        lateral: bool,
        name: &ast::ObjectName,
        args: &[ast::FunctionArg],
        alias: Option<Alias>,
    ) -> Lowered<Factor> {
        if lateral {
            self.only_postgres("LATERAL")?;
        }
        if self.function_name(name)? != "generate_series" {
            return Err(Rejection::fixable("The only table function allowed is generate_series."));
        }
        let args = args
            .iter()
            .map(|arg| match arg {
                ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Expr(expr)) => self.expr(expr),
                _ => Err(not_allowed("this argument of generate_series")),
            })
            .collect::<Lowered<_>>()?;
        Ok(Factor::Series { lateral, args, alias })
    }

    /// The allow-list word for a function, or the refusal. No schema may be written before a function.
    fn function_name(&self, name: &ast::ObjectName) -> Lowered<&'static str> {
        let idents = self.idents(name)?;
        let mut parts = idents.iter().map(|ident| self.name(ident)).collect::<Lowered<Vec<_>>>()?;
        if self.printed && self.postgres() && parts.len() == 2 && parts[0] == "pg_catalog" {
            parts.remove(0);
        }
        let reason = format!("Function {} is not allowed.", parts.join("."));
        let last = parts.last().map(String::as_str).unwrap_or_default();
        let word = match parts.as_slice() {
            [one] if self.postgres() => names::function(self.kind, one),
            [one] => names::function(self.kind, &one.to_ascii_lowercase()),
            _ => None,
        };
        word.ok_or_else(|| {
            let system = parts.iter().any(|part| part.to_ascii_lowercase().starts_with("pg_"));
            if names::is_unsafe(last) || system { Rejection::new(reason) } else { Rejection::fixable(reason) }
        })
    }

    pub fn expr(&mut self, expr: &ast::Expr) -> Lowered<Expr> {
        self.deeper(|this| this.expr_here(expr))
    }

    fn boxed(&mut self, expr: &ast::Expr) -> Lowered<Box<Expr>> {
        Ok(Box::new(self.expr(expr)?))
    }

    fn optional(&mut self, expr: Option<&ast::Expr>) -> Lowered<Option<Expr>> {
        expr.map(|expr| self.expr(expr)).transpose()
    }

    fn optional_box(&mut self, expr: &Option<Box<ast::Expr>>) -> Lowered<Option<Box<Expr>>> {
        expr.as_ref().map(|expr| self.boxed(expr)).transpose()
    }

    fn exprs(&mut self, list: &[ast::Expr]) -> Lowered<Vec<Expr>> {
        list.iter().map(|expr| self.expr(expr)).collect()
    }

    /// `ROLLUP`, `CUBE` and `GROUPING SETS` are only understood as an item of `GROUP BY`.
    fn grouping(&mut self, expr: &ast::Expr) -> Lowered<Expr> {
        let sets = |this: &mut Self, sets: &[Vec<ast::Expr>]| sets.iter().map(|set| this.exprs(set)).collect::<Lowered<Vec<_>>>();
        match expr {
            ast::Expr::Rollup(list) => Ok(Expr::Rollup(sets(self, list)?)),
            ast::Expr::Cube(list) => Ok(Expr::Cube(sets(self, list)?)),
            ast::Expr::GroupingSets(list) => Ok(Expr::GroupingSets(sets(self, list)?)),
            // For SQL Server the parser reads ROLLUP(...) and CUBE(...) as calls.
            ast::Expr::Function(function) if !self.postgres() => match self.old_grouping(function)? {
                Some(grouping) => Ok(grouping),
                None => self.expr(expr),
            },
            _ => self.expr(expr),
        }
    }

    fn old_grouping(&mut self, function: &ast::Function) -> Lowered<Option<Expr>> {
        let ast::Function { name, uses_odbc_syntax, parameters, args, within_group, filter, null_treatment, over } = function;
        let idents = self.idents(name)?;
        let [ident] = idents.as_slice() else { return Ok(None) };
        let rollup = ident.value.eq_ignore_ascii_case("rollup");
        if ident.quote_style.is_some() || !(rollup || ident.value.eq_ignore_ascii_case("cube")) {
            return Ok(None);
        }
        empty(
            !uses_odbc_syntax
                && matches!(parameters, ast::FunctionArguments::None)
                && within_group.is_empty()
                && filter.is_none()
                && null_treatment.is_none()
                && over.is_none(),
            "an option on ROLLUP or CUBE",
        )?;
        let ast::FunctionArguments::List(ast::FunctionArgumentList { duplicate_treatment, args, clauses }) = args else {
            return Err(not_allowed("ROLLUP or CUBE without columns"));
        };
        empty(duplicate_treatment.is_none() && clauses.is_empty(), "an option on ROLLUP or CUBE")?;
        let list = args
            .iter()
            .map(|arg| match arg {
                ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Expr(expr)) => Ok(vec![self.expr(expr)?]),
                _ => Err(not_allowed("this column of ROLLUP or CUBE")),
            })
            .collect::<Lowered<_>>()?;
        Ok(Some(if rollup { Expr::Rollup(list) } else { Expr::Cube(list) }))
    }

    fn expr_here(&mut self, expr: &ast::Expr) -> Lowered<Expr> {
        use ast::Expr as E;
        Ok(match expr {
            E::Identifier(ident) => {
                // Quoting one of these would turn a request for the login into a column; say no instead.
                empty(ident.quote_style.is_some() || !names::is_niladic(&ident.value), &ident.value)?;
                Expr::Column(vec![self.name(ident)?])
            }
            E::CompoundIdentifier(idents) => {
                empty((2..=3).contains(&idents.len()), "a name with that many parts")?;
                Expr::Column(self.names(idents)?)
            }
            E::Nested(inner) => self.expr(inner)?,
            E::Value(value) => self.value(value)?,
            E::IsNull(inner) => self.is(inner, IsKind::Null)?,
            E::IsNotNull(inner) => self.is(inner, IsKind::NotNull)?,
            E::IsTrue(inner) => self.truth(inner, IsKind::True)?,
            E::IsNotTrue(inner) => self.truth(inner, IsKind::NotTrue)?,
            E::IsFalse(inner) => self.truth(inner, IsKind::False)?,
            E::IsNotFalse(inner) => self.truth(inner, IsKind::NotFalse)?,
            E::IsDistinctFrom(left, right) => self.distinct(left, right, false)?,
            E::IsNotDistinctFrom(left, right) => self.distinct(left, right, true)?,
            E::Between { expr, negated, low, high } => {
                for operand in [expr, low, high] {
                    self.ordered(operand, level::OTHER)?;
                }
                // PostgreSQL's lower bound takes no AT TIME ZONE.
                if self.postgres() && bare_time_zone(low) {
                    return Err(Rejection::fixable("Add brackets around the lower bound of BETWEEN."));
                }
                Expr::Between { expr: self.boxed(expr)?, negated: *negated, low: self.boxed(low)?, high: self.boxed(high)? }
            }
            E::In { expr, target, negated, global } => {
                empty(!global, "GLOBAL IN")?;
                self.ordered(expr, level::OTHER)?;
                let expr = self.boxed(expr)?;
                match target {
                    ast::InTarget::List(list) => {
                        let mut list = self.exprs(list)?;
                        // `IN ((SELECT ...))` is the subquery form to a server, so it is one tree here too.
                        match (list.len(), list.pop()) {
                            (1, Some(Expr::Subquery(query))) => Expr::InQuery { expr, negated: *negated, query },
                            (_, last) => {
                                list.extend(last);
                                Expr::InList { expr, negated: *negated, list }
                            }
                        }
                    }
                    ast::InTarget::Subquery(query) => {
                        Expr::InQuery { expr, negated: *negated, query: Box::new(self.query(query)?) }
                    }
                    _ => return Err(not_allowed("this kind of IN")),
                }
            }
            E::BinaryOp { left, op, right } => {
                // Both servers read equal levels from the left, but PostgreSQL does not chain comparisons at all.
                let own = operator_level(op, self.kind);
                let op = self.operator(op)?;
                let chains = !(self.postgres() && own == level::COMPARE);
                self.ordered(left, if chains { own } else { own + 1 })?;
                self.ordered(right, own + 1)?;
                Expr::Binary(self.boxed(left)?, op, self.boxed(right)?)
            }
            E::UnaryOp { op, expr } => {
                let least = if matches!(op, ast::UnaryOperator::Not) { level::NOT } else { level::TIGHT };
                self.ordered(expr, least)?;
                let op = match op {
                    ast::UnaryOperator::Not => UnOp::Not,
                    ast::UnaryOperator::Minus => UnOp::Minus,
                    ast::UnaryOperator::Plus => UnOp::Plus,
                    ast::UnaryOperator::BitwiseNot if !self.postgres() => UnOp::BitNot,
                    _ => return Err(not_allowed("this operator")),
                };
                Expr::Unary(op, self.boxed(expr)?)
            }
            E::Like { negated, any, expr, pattern, escape_char } => {
                empty(!any, "LIKE ANY")?;
                self.like(expr, *negated, false, pattern, escape_char)?
            }
            E::ILike { negated, any, expr, pattern, escape_char } => {
                self.only_postgres("ILIKE")?;
                empty(!any, "ILIKE ANY")?;
                self.like(expr, *negated, true, pattern, escape_char)?
            }
            E::AnyOp { left, compare_op, right, is_some: _ } => self.quantified(left, compare_op, right, false)?,
            E::AllOp { left, compare_op, right } => self.quantified(left, compare_op, right, true)?,
            E::Exists { subquery, negated } => Expr::Exists { negated: *negated, query: Box::new(self.query(subquery)?) },
            E::Subquery(query) => Expr::Subquery(Box::new(self.query(query)?)),
            E::Case { case_token: _, end_token: _, operand, conditions, else_result } => {
                let operand = self.optional_box(operand)?;
                let branches = conditions
                    .iter()
                    .map(|ast::CaseWhen { condition, result }| Ok((self.expr(condition)?, self.expr(result)?)))
                    .collect::<Lowered<_>>()?;
                Expr::Case { operand, branches, otherwise: self.optional_box(else_result)? }
            }
            E::Cast { kind, expr, data_type, format } => {
                empty(format.is_none(), "FORMAT in a cast")?;
                let try_ = match kind {
                    ast::CastKind::Cast => false,
                    ast::CastKind::DoubleColon => {
                        self.only_postgres("::")?;
                        self.ordered(expr, level::TIGHT)?;
                        false
                    }
                    ast::CastKind::TryCast => {
                        self.only_sql_server("TRY_CAST")?;
                        true
                    }
                    _ => return Err(not_allowed("SAFE_CAST")),
                };
                let (inner, to) = (self.expr(expr)?, self.data_type(data_type)?);
                match inner {
                    // The printer writes this around every written text, so it is the text itself.
                    Expr::Str { value, national: false } if self.postgres() && to == SqlType::Text => {
                        Expr::Str { value, national: false }
                    }
                    // Only a written text is cast to uuid.
                    inner if to == SqlType::Uuid && !matches!(inner, Expr::Str { .. }) => {
                        return Err(not_allowed("this data type"));
                    }
                    inner => Expr::Cast { try_, expr: Box::new(inner), to },
                }
            }
            E::Convert { is_try, expr, data_type, charset, target_before_value, styles } => {
                self.only_sql_server("CONVERT")?;
                empty(charset.is_none() && *target_before_value, "this CONVERT")?;
                let Some(data_type) = data_type else { return Err(not_allowed("CONVERT without a type")) };
                let to = self.data_type(data_type)?;
                let style = match styles.as_slice() {
                    [] => None,
                    [style] => match self.expr(style)? {
                        Expr::Number(style) => Some(style),
                        _ => return Err(not_allowed("a CONVERT style that is not a number")),
                    },
                    _ => return Err(not_allowed("several CONVERT styles")),
                };
                Expr::Convert { try_: *is_try, to, expr: self.boxed(expr)?, style }
            }
            E::TypedString(ast::TypedString { data_type, value, uses_odbc_syntax }) => {
                self.only_postgres("a typed text")?;
                empty(!uses_odbc_syntax, "ODBC syntax")?;
                let to = self.data_type(data_type)?;
                match self.value(value)? {
                    Expr::Str { value, national: false } => match to {
                        SqlType::Date | SqlType::Time(None) | SqlType::Timestamp(None) | SqlType::Interval => {
                            Expr::Typed(to, value)
                        }
                        SqlType::Text => Expr::Str { value, national: false },
                        to => Expr::Cast { try_: false, expr: Box::new(Expr::Str { value, national: false }), to },
                    },
                    _ => return Err(not_allowed("this typed value")),
                }
            }
            E::Interval(ast::Interval { value, leading_field, leading_precision, last_field, fractional_seconds_precision }) => {
                self.only_postgres("INTERVAL")?;
                empty(
                    leading_precision.is_none() && last_field.is_none() && fractional_seconds_precision.is_none(),
                    "this INTERVAL",
                )?;
                let unit = match leading_field {
                    None => None,
                    Some(field) => Some(self.field(field, names::INTERVAL_UNITS)?),
                };
                match self.expr(value)? {
                    Expr::Str { value, national: false } => Expr::Interval(value, unit),
                    _ => return Err(not_allowed("an INTERVAL that is not written text")),
                }
            }
            E::Function(function) => self.function(function)?,
            E::Extract { field, syntax, expr } => {
                self.only_postgres("EXTRACT")?;
                empty(matches!(syntax, ast::ExtractSyntax::From), "EXTRACT with a comma")?;
                Expr::Extract(self.field(field, names::EXTRACT_FIELDS)?, self.boxed(expr)?)
            }
            E::Ceil { expr, field } => self.rounding("ceiling", "ceil", expr, field)?,
            E::Floor { expr, field } => self.rounding("floor", "floor", expr, field)?,
            E::Substring { expr, substring_from, substring_for, special: _, shorthand: _ } => {
                // With the value alone PostgreSQL looks the function up by name like any other; T-SQL needs all three.
                let whole = match self.kind {
                    DbKind::Postgres => substring_from.is_some() || substring_for.is_some(),
                    DbKind::SqlServer => substring_from.is_some() && substring_for.is_some(),
                };
                empty(whole, "SUBSTRING without a start or a length")?;
                Expr::Substring {
                    expr: self.boxed(expr)?,
                    from: self.optional_box(substring_from)?,
                    count: self.optional_box(substring_for)?,
                }
            }
            E::Trim { trim_where, trim_what, expr, trim_characters } => Expr::Trim {
                side: match trim_where {
                    None => None,
                    Some(ast::TrimWhereField::Both) => Some(TrimSide::Both),
                    Some(ast::TrimWhereField::Leading) => Some(TrimSide::Leading),
                    Some(ast::TrimWhereField::Trailing) => Some(TrimSide::Trailing),
                },
                what: self.optional_box(trim_what)?,
                expr: self.boxed(expr)?,
                characters: match trim_characters {
                    None => Vec::new(),
                    Some(list) => self.exprs(list)?,
                },
            },
            E::Position { expr, r#in } => {
                self.only_postgres("POSITION")?;
                Expr::Position { needle: self.boxed(expr)?, hay: self.boxed(r#in)? }
            }
            E::Overlay { expr, overlay_what, overlay_from, overlay_for } => {
                self.only_postgres("OVERLAY")?;
                Expr::Overlay {
                    expr: self.boxed(expr)?,
                    what: self.boxed(overlay_what)?,
                    from: self.boxed(overlay_from)?,
                    count: self.optional_box(overlay_for)?,
                }
            }
            E::AtTimeZone { timestamp, time_zone } => {
                self.ordered(timestamp, if self.postgres() { level::TIME_ZONE } else { level::OTHER })?;
                self.ordered(time_zone, level::TIGHT)?;
                Expr::AtTimeZone(self.boxed(timestamp)?, self.boxed(time_zone)?)
            }
            _ => return Err(not_allowed("this expression")),
        })
    }

    fn truth(&mut self, inner: &ast::Expr, kind: IsKind) -> Lowered<Expr> {
        self.only_postgres("IS TRUE or IS FALSE")?;
        self.is(inner, kind)
    }

    fn is(&mut self, inner: &ast::Expr, kind: IsKind) -> Lowered<Expr> {
        self.ordered(inner, level::IS)?;
        // PostgreSQL does not read `a IS DISTINCT FROM b IS NULL`.
        if matches!(inner, ast::Expr::IsDistinctFrom(..) | ast::Expr::IsNotDistinctFrom(..)) {
            return Err(Rejection::fixable("Add brackets to make the order of the operators clear."));
        }
        Ok(Expr::Is(self.boxed(inner)?, kind))
    }

    fn distinct(&mut self, left: &ast::Expr, right: &ast::Expr, negated: bool) -> Lowered<Expr> {
        self.ordered(left, level::COMPARE)?;
        self.ordered(right, level::COMPARE)?;
        Ok(Expr::Distinct { left: self.boxed(left)?, right: self.boxed(right)?, negated })
    }

    fn like(
        &mut self,
        expr: &ast::Expr,
        negated: bool,
        insensitive: bool,
        pattern: &ast::Expr,
        escape: &Option<Box<ast::Expr>>,
    ) -> Lowered<Expr> {
        self.ordered(expr, level::OTHER)?;
        self.ordered(pattern, level::OTHER)?;
        let escape = match escape {
            None => None,
            Some(escape) => match self.expr(escape)? {
                Expr::Str { value, national: false } if value.chars().count() == 1 => Some(value),
                _ => return Err(not_allowed("this ESCAPE")),
            },
        };
        Ok(Expr::Like { expr: self.boxed(expr)?, negated, insensitive, pattern: self.boxed(pattern)?, escape })
    }

    fn quantified(&mut self, left: &ast::Expr, op: &ast::BinaryOperator, right: &ast::Expr, all: bool) -> Lowered<Expr> {
        let op = self.operator(op)?;
        empty(op.compares(), "this operator before ANY or ALL")?;
        self.ordered(left, level::PREDICATE)?;
        let left = self.boxed(left)?;
        match right {
            ast::Expr::Subquery(query) => Ok(Expr::Quantified { left, op, all, query: Box::new(self.query(query)?) }),
            _ => Err(not_allowed("ANY or ALL over anything but a subquery")),
        }
    }

    fn operator(&self, op: &ast::BinaryOperator) -> Lowered<BinOp> {
        use ast::BinaryOperator as B;
        let postgres = self.postgres();
        Ok(match op {
            B::Plus => BinOp::Add,
            B::Minus => BinOp::Sub,
            B::Multiply => BinOp::Mul,
            B::Divide => BinOp::Div,
            B::Modulo => BinOp::Mod,
            B::StringConcat if postgres => BinOp::Concat,
            B::Gt => BinOp::Gt,
            B::Lt => BinOp::Lt,
            B::GtEq => BinOp::GtEq,
            B::LtEq => BinOp::LtEq,
            B::Eq => BinOp::Eq,
            B::NotEq => BinOp::NotEq,
            B::And => BinOp::And,
            B::Or => BinOp::Or,
            B::PGExp if postgres => BinOp::Power,
            B::PGRegexMatch if postgres => BinOp::Match,
            B::PGRegexIMatch if postgres => BinOp::IMatch,
            B::PGRegexNotMatch if postgres => BinOp::NotMatch,
            B::PGRegexNotIMatch if postgres => BinOp::NotIMatch,
            B::BitwiseAnd if !postgres => BinOp::BitAnd,
            B::BitwiseOr if !postgres => BinOp::BitOr,
            B::BitwiseXor if !postgres => BinOp::BitXor,
            _ => return Err(Rejection::fixable("Only the ordinary built-in operators are allowed.")),
        })
    }

    fn value(&mut self, value: &ast::ValueWithSpan) -> Lowered<Expr> {
        let ast::ValueWithSpan { value, span: _ } = value;
        let text = |value: &str, national| {
            if value.contains('\\') || value.chars().any(char::is_control) {
                Err(Rejection::fixable("Backslashes and control characters are not allowed in a text."))
            } else {
                Ok(Expr::Str { value: value.to_string(), national })
            }
        };
        match value {
            ast::Value::Number(number, false) if is_number(number) => Ok(Expr::Number(number.clone())),
            // Proof step 4: SQL Server turns a plain literal into the database's code page, which the guard does not
            // know, and changes what is not in it. N'...' is kept as written.
            ast::Value::SingleQuotedString(value) if !self.postgres() && !value.is_ascii() => {
                Err(Rejection::fixable("Write a text that is not plain ASCII as N'...'."))
            }
            ast::Value::SingleQuotedString(value) => text(value, false),
            ast::Value::NationalStringLiteral(value) => {
                self.only_sql_server("N'...'")?;
                text(value, true)
            }
            ast::Value::Boolean(value) => {
                self.only_postgres("TRUE or FALSE")?;
                Ok(Expr::Bool(*value))
            }
            ast::Value::Null => Ok(Expr::Null),
            _ => Err(not_allowed("this kind of value")),
        }
    }

    fn field(&self, field: &ast::DateTimeField, list: &'static [&'static str]) -> Lowered<DatePart> {
        use ast::DateTimeField as F;
        let word = match field {
            F::Year => "year",
            F::Quarter => "quarter",
            F::Month => "month",
            F::Week(None) => "week",
            F::Day => "day",
            F::Hour => "hour",
            F::Minute => "minute",
            F::Second => "second",
            F::Dow => "dow",
            F::Doy => "doy",
            F::Epoch => "epoch",
            F::Isodow => "isodow",
            _ => return Err(not_allowed("this date field")),
        };
        names::word_in(list, word).ok_or_else(|| not_allowed("this date field"))
    }

    fn rounding(
        &mut self,
        sql_server: &'static str,
        postgres: &'static str,
        expr: &ast::Expr,
        field: &ast::CeilFloorKind,
    ) -> Lowered<Expr> {
        empty(matches!(field, ast::CeilFloorKind::DateTimeField(ast::DateTimeField::NoDateTime)), "this form of CEIL or FLOOR")?;
        let name = if self.postgres() { postgres } else { sql_server };
        Ok(Expr::Function(Box::new(plain_call(name, vec![Arg::Expr(self.expr(expr)?)]))))
    }

    fn data_type(&self, data_type: &ast::DataType) -> Lowered<SqlType> {
        use ast::DataType as D;
        let refused = || not_allowed("this data type");
        let length = |length: &Option<ast::CharacterLength>| match length {
            None => Ok(Length::Unsized),
            Some(ast::CharacterLength::IntegerLength { length, unit: None }) => Ok(Length::Sized(*length)),
            Some(_) => Err(refused()),
        };
        let exact = |info: &ast::ExactNumberInfo| match info {
            ast::ExactNumberInfo::None => Exact::Unsized,
            ast::ExactNumberInfo::Precision(precision) => Exact::Precision(*precision),
            ast::ExactNumberInfo::PrecisionAndScale(precision, scale) => Exact::Scale(*precision, *scale),
        };
        let postgres = self.postgres();
        let plain = |width: &Option<u64>, to: SqlType| if width.is_none() { Ok(to) } else { Err(refused()) };
        match data_type {
            D::Int(width) | D::Integer(width) => plain(width, SqlType::Int),
            D::Int4(width) if postgres => plain(width, SqlType::Int),
            D::SmallInt(width) => plain(width, SqlType::SmallInt),
            D::Int2(width) if postgres => plain(width, SqlType::SmallInt),
            D::BigInt(width) => plain(width, SqlType::BigInt),
            D::Int8(width) if postgres => plain(width, SqlType::BigInt),
            D::TinyInt(width) if !postgres => plain(width, SqlType::TinyInt),
            D::Numeric(info) => Ok(SqlType::Numeric(exact(info))),
            D::Decimal(info) | D::Dec(info) => Ok(SqlType::Decimal(exact(info))),
            D::Real => Ok(SqlType::Real),
            D::Float4 if postgres => Ok(SqlType::Real),
            D::DoublePrecision => Ok(SqlType::DoublePrecision),
            D::Float8 if postgres => Ok(SqlType::DoublePrecision),
            D::Double(ast::ExactNumberInfo::None) => Ok(SqlType::DoublePrecision),
            D::Float(info) => Ok(SqlType::Float(exact(info))),
            D::Varchar(size) | D::CharacterVarying(size) | D::CharVarying(size) => Ok(SqlType::Varchar(length(size)?)),
            D::Nvarchar(size) if !postgres => Ok(SqlType::NVarchar(length(size)?)),
            D::Char(size) | D::Character(size) => Ok(SqlType::Char(length(size)?)),
            D::Text => Ok(SqlType::Text),
            D::Boolean | D::Bool if postgres => Ok(SqlType::Boolean),
            D::Bit(width) if !postgres => plain(width, SqlType::Bit),
            D::Date => Ok(SqlType::Date),
            D::Time(precision, ast::TimezoneInfo::None | ast::TimezoneInfo::WithoutTimeZone) => Ok(SqlType::Time(*precision)),
            D::Timestamp(precision, zone) if postgres => Ok(match zone {
                ast::TimezoneInfo::None | ast::TimezoneInfo::WithoutTimeZone => SqlType::Timestamp(*precision),
                ast::TimezoneInfo::WithTimeZone | ast::TimezoneInfo::Tz => SqlType::TimestampTz(*precision),
            }),
            D::Interval { fields: None, precision: None } if postgres => Ok(SqlType::Interval),
            D::Uuid if postgres => Ok(SqlType::Uuid),
            D::Datetime(precision) if !postgres => plain(precision, SqlType::DateTime),
            D::Custom(name, modifiers) if !postgres => self.named_type(name, modifiers),
            _ => Err(refused()),
        }
    }

    /// SQL Server types the parser has no variant for. Only these; a user's own type is refused.
    fn named_type(&self, name: &ast::ObjectName, modifiers: &[ast::TypeModifier]) -> Lowered<SqlType> {
        let refused = || not_allowed("this data type");
        let idents = self.idents(name)?;
        let [ident] = idents.as_slice() else { return Err(refused()) };
        let size = match modifiers {
            [] => None,
            [ast::TypeModifier::Number(number, false)] => Some(number.parse::<u64>().map_err(|_| refused())?),
            _ => return Err(refused()),
        };
        match (ident.value.to_ascii_lowercase().as_str(), size) {
            ("datetime2", precision) => Ok(SqlType::DateTime2(precision)),
            ("datetimeoffset", precision) => Ok(SqlType::DateTimeOffset(precision)),
            ("smalldatetime", None) => Ok(SqlType::SmallDateTime),
            ("money", None) => Ok(SqlType::Money),
            ("smallmoney", None) => Ok(SqlType::SmallMoney),
            ("uniqueidentifier", None) => Ok(SqlType::UniqueIdentifier),
            ("nchar", None) => Ok(SqlType::NChar(Length::Unsized)),
            ("nchar", Some(size)) => Ok(SqlType::NChar(Length::Sized(size))),
            _ => Err(refused()),
        }
    }

    fn orders(&mut self, list: &[ast::OrderByExpr]) -> Lowered<Vec<Order>> {
        list.iter()
            .map(|order| {
                let ast::OrderByExpr { expr, options, with_fill } = order;
                empty(with_fill.is_none(), "WITH FILL")?;
                let ast::OrderByOptions { sort, nulls_first } = options;
                let descending = match sort {
                    None => None,
                    Some(ast::OrderBySort::Asc) => Some(false),
                    Some(ast::OrderBySort::Desc) => Some(true),
                    Some(_) => return Err(not_allowed("ORDER BY USING")),
                };
                if nulls_first.is_some() {
                    self.only_postgres("NULLS FIRST or LAST")?;
                }
                Ok(Order { expr: self.expr(expr)?, descending, nulls_first: *nulls_first })
            })
            .collect()
    }

    fn window(&mut self, spec: &ast::WindowSpec) -> Lowered<Window> {
        let ast::WindowSpec { window_name, partition_by, order_by, window_frame } = spec;
        let base = window_name.as_ref().map(|name| self.name(name)).transpose()?;
        let partition_by = self.exprs(partition_by)?;
        let order_by = self.orders(order_by)?;
        let frame = match window_frame {
            None => None,
            Some(ast::WindowFrame { units, start_bound, end_bound }) => Some(Frame {
                units: match units {
                    ast::WindowFrameUnits::Rows => FrameUnits::Rows,
                    ast::WindowFrameUnits::Range => FrameUnits::Range,
                    ast::WindowFrameUnits::Groups => {
                        self.only_postgres("GROUPS")?;
                        FrameUnits::Groups
                    }
                },
                start: self.bound(start_bound)?,
                end: end_bound.as_ref().map(|bound| self.bound(bound)).transpose()?,
            }),
        };
        Ok(Window { base, partition_by, order_by, frame })
    }

    fn bound(&mut self, bound: &ast::WindowFrameBound) -> Lowered<Bound> {
        let mut rows = |rows: &Option<Box<ast::Expr>>| match rows {
            None => Ok(None),
            Some(rows) => match self.expr(rows)? {
                Expr::Number(number) => number.parse().map(Some).map_err(|_| not_allowed("this window frame")),
                _ => Err(not_allowed("this window frame")),
            },
        };
        Ok(match bound {
            ast::WindowFrameBound::CurrentRow => Bound::CurrentRow,
            ast::WindowFrameBound::Preceding(count) => Bound::Preceding(rows(count)?),
            ast::WindowFrameBound::Following(count) => Bound::Following(rows(count)?),
        })
    }

    fn function(&mut self, function: &ast::Function) -> Lowered<Expr> {
        let ast::Function { name, uses_odbc_syntax, parameters, args, within_group, filter, null_treatment, over } = function;
        let name = self.function_name(name)?;
        empty(!uses_odbc_syntax, "ODBC syntax")?;
        empty(matches!(parameters, ast::FunctionArguments::None), "function parameters")?;
        empty(null_treatment.is_none(), "IGNORE NULLS")?;
        let mut call = plain_call(name, Vec::new());
        match args {
            ast::FunctionArguments::None => {
                let allowed = match self.kind {
                    DbKind::Postgres => {
                        matches!(name, "current_date" | "current_time" | "current_timestamp" | "localtime" | "localtimestamp")
                    }
                    DbKind::SqlServer => name == "current_timestamp",
                };
                empty(allowed, "a function without brackets")?;
                call.bare = true;
            }
            ast::FunctionArguments::List(ast::FunctionArgumentList { duplicate_treatment, args, clauses }) => {
                empty(!(name == "current_timestamp" && !self.postgres()), "CURRENT_TIMESTAMP with brackets")?;
                call.distinct = match duplicate_treatment {
                    None => None,
                    Some(ast::DuplicateTreatment::Distinct) => Some(true),
                    Some(ast::DuplicateTreatment::All) => Some(false),
                };
                for (index, arg) in args.iter().enumerate() {
                    call.args.push(self.arg(name, index, arg)?);
                }
                for clause in clauses {
                    match clause {
                        ast::FunctionArgumentClause::OrderBy(list) if call.order_by.is_empty() => {
                            call.order_by = self.orders(list)?;
                        }
                        _ => return Err(not_allowed("this clause inside a function")),
                    }
                }
            }
            ast::FunctionArguments::Subquery(_) => return Err(not_allowed("a query as a function argument")),
        }
        // The printer adds this cast itself, so reading its text again takes it off.
        if self.printed && name == "string_agg" {
            match call.args.first_mut() {
                Some(Arg::Expr(Expr::Cast { try_: false, expr, to: SqlType::NVarchar(Length::Sized(4_000)) })) => {
                    let inner = std::mem::replace(&mut **expr, Expr::Null);
                    call.args[0] = Arg::Expr(inner);
                }
                _ => return Err(not_allowed("this argument of STRING_AGG")),
            }
        }
        call.within_group = self.orders(within_group)?;
        if let Some(filter) = filter {
            self.only_postgres("FILTER")?;
            call.filter = Some(self.boxed(filter)?);
        }
        call.over = match over {
            None => None,
            Some(ast::WindowType::NamedWindow(name)) => Some(Box::new(Over::Named(self.name(name)?))),
            Some(ast::WindowType::WindowSpec(spec)) => Some(Box::new(Over::Spec(self.window(spec)?))),
        };
        Ok(Expr::Function(Box::new(call)))
    }

    fn arg(&mut self, function: &str, index: usize, arg: &ast::FunctionArg) -> Lowered<Arg> {
        if index == 0 && !self.postgres() && names::takes_date_part(function) {
            let ident = match arg {
                ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Expr(ast::Expr::Identifier(ident))) => ident,
                _ => return Err(not_allowed("this date part")),
            };
            return names::word_in(names::DATE_PARTS, &ident.value).map(Arg::Part).ok_or_else(|| not_allowed("this date part"));
        }
        match arg {
            ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Expr(expr)) => Ok(Arg::Expr(self.expr(expr)?)),
            ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Wildcard) => {
                empty(matches!(function, "count" | "count_big"), "* in this function")?;
                Ok(Arg::Star)
            }
            ast::FunctionArg::Named { name, arg: ast::FunctionArgExpr::Expr(expr), operator } => {
                self.named_arg(name, expr, operator)
            }
            ast::FunctionArg::ExprNamed {
                name: ast::Expr::Identifier(name),
                arg: ast::FunctionArgExpr::Expr(expr),
                operator,
            } => self.named_arg(name, expr, operator),
            _ => Err(not_allowed("this function argument")),
        }
    }

    /// `name => value`, PostgreSQL only.
    fn named_arg(&mut self, name: &ast::Ident, value: &ast::Expr, operator: &ast::FunctionArgOperator) -> Lowered<Arg> {
        self.only_postgres("a named argument")?;
        empty(matches!(operator, ast::FunctionArgOperator::RightArrow), "this named argument")?;
        Ok(Arg::Named(self.name(name)?, self.expr(value)?))
    }
}

pub(crate) fn plain_call(name: &'static str, args: Vec<Arg>) -> Call {
    Call { name, bare: false, distinct: None, args, order_by: Vec::new(), within_group: Vec::new(), filter: None, over: None }
}

/// Digits, one optional point, an optional exponent: nothing else is ever printed as a number.
fn is_number(text: &str) -> bool {
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent.strip_prefix(['+', '-']).unwrap_or(exponent))),
        None => (text, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    digits(whole)
        && digits(fraction)
        && !(whole.is_empty() && fraction.is_empty())
        && exponent.is_none_or(|exponent| !exponent.is_empty() && digits(exponent))
}
