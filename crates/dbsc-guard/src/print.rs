//! Writes our tree as SQL: every name quoted, one space between all words and signs, every operation in brackets,
//! every text encoded anew, no comments possible. This output is the only text a database is ever given.

use dbsc_core::DbKind;

use crate::tree::*;
use crate::{Cut, names};

pub(crate) fn print(kind: DbKind, query: &Query) -> String {
    let mut printer = Printer { kind, out: String::new() };
    printer.query(query);
    printer.out
}

/// The wrapper of `cut_large_cells`: fixed words, the column names quoted as every name is, and `inner`, which is
/// the printer's own output. The inner columns are renamed by position, so that equal names cannot be confused.
pub(crate) fn wrap(inner: &str, columns: &[(&str, Cut)]) -> String {
    let mut printer = Printer { kind: DbKind::Postgres, out: String::new() };
    let aliases: Vec<String> = (1..=columns.len()).map(|n| format!("c{n}")).collect();
    printer.word("SELECT");
    let paired: Vec<(&String, &(&str, Cut))> = aliases.iter().zip(columns).collect();
    printer.list(&paired, |p, (alias, (name, cut))| {
        let value = |p: &mut Printer| {
            p.name("r");
            p.word(".");
            p.name(alias);
        };
        match cut {
            Cut::No => value(p),
            Cut::Text => {
                p.word("pg_catalog . left");
                p.bracketed(|p| {
                    p.word("CAST");
                    p.bracketed(|p| {
                        value(p);
                        p.word("AS");
                        p.data_type(SqlType::Text);
                    });
                    p.word(", 2001");
                });
            }
            Cut::Bytes => {
                p.word("pg_catalog . substring");
                p.bracketed(|p| {
                    value(p);
                    p.word(", 1 , 65");
                });
            }
        }
        p.word("AS");
        p.name(name);
    });
    printer.word("FROM");
    printer.bracketed(|p| p.word(inner));
    printer.word("AS");
    printer.name("r");
    printer.bracketed(|p| p.list(&aliases, |p, alias| p.name(alias)));
    printer.out
}

struct Printer {
    kind: DbKind,
    out: String,
}

impl Printer {
    fn postgres(&self) -> bool {
        self.kind == DbKind::Postgres
    }

    fn word(&mut self, word: &str) {
        if !self.out.is_empty() {
            self.out.push(' ');
        }
        self.out.push_str(word);
    }

    fn name(&mut self, name: &str) {
        let quoted = match self.kind {
            DbKind::Postgres => format!("\"{}\"", name.replace('"', "\"\"")),
            DbKind::SqlServer => format!("[{}]", name.replace(']', "]]")),
        };
        self.word(&quoted);
    }

    fn dotted(&mut self, parts: &[Name]) {
        for (index, part) in parts.iter().enumerate() {
            if index > 0 {
                self.word(".");
            }
            self.name(part);
        }
    }

    /// A written text where no type is written with it. PostgreSQL would give a bare one the type of whatever stands
    /// beside it, and a short text can be a very large jsonb, array, range or composite value.
    fn value(&mut self, value: &str, national: bool) {
        if !self.postgres() {
            return self.text(value, national);
        }
        self.word("CAST");
        self.bracketed(|p| {
            p.text(value, national);
            p.word("AS");
            p.data_type(SqlType::Text);
        });
    }

    /// The literal alone, after a word or inside a cast that gives it its type.
    fn text(&mut self, value: &str, national: bool) {
        let prefix = if national { "N" } else { "" };
        let quoted = format!("{prefix}'{}'", value.replace('\'', "''"));
        self.word(&quoted);
    }

    fn list<T>(&mut self, items: &[T], mut each: impl FnMut(&mut Self, &T)) {
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                self.word(",");
            }
            each(self, item);
        }
    }

    fn bracketed(&mut self, work: impl FnOnce(&mut Self)) {
        self.word("(");
        work(self);
        self.word(")");
    }

    fn names_in_brackets(&mut self, names: &[Name]) {
        self.bracketed(|p| p.list(names, |p, name| p.name(name)));
    }

    fn query(&mut self, query: &Query) {
        let Query { with, body, order_by, limit, offset, fetch } = query;
        if !with.is_empty() {
            self.word("WITH");
            self.list(with, |p, Cte { name, columns, materialized, query }| {
                p.name(name);
                if !columns.is_empty() {
                    p.names_in_brackets(columns);
                }
                p.word("AS");
                if *materialized {
                    p.word("MATERIALIZED");
                }
                p.bracketed(|p| p.query(query));
            });
        }
        self.body(body);
        if !order_by.is_empty() {
            self.word("ORDER BY");
            self.orders(order_by);
        }
        if let Some(limit) = limit {
            self.word("LIMIT");
            self.expr(limit);
        }
        if let Some(offset) = offset {
            self.word("OFFSET");
            self.expr(offset);
            self.word("ROWS");
        }
        if let Some(Fetch { ties, percent, quantity }) = fetch {
            self.word("FETCH NEXT");
            self.expr(quantity);
            if *percent {
                self.word("PERCENT");
            }
            self.word(if *ties { "ROWS WITH TIES" } else { "ROWS ONLY" });
        }
    }

    fn body(&mut self, body: &Body) {
        match body {
            Body::Select(select) => self.select(select),
            Body::Nested(query) => self.bracketed(|p| p.query(query)),
            Body::Set { op, quantifier, left, right } => {
                // A chain of the same operation reads from the left without brackets.
                let chain = matches!(&**left, Body::Set { op: o, quantifier: q, .. } if o == op && q == quantifier);
                self.operand(left, chain);
                self.word(match op {
                    SetOp::Union => "UNION",
                    SetOp::Except => "EXCEPT",
                    SetOp::Intersect => "INTERSECT",
                });
                match quantifier {
                    Quantifier::None => {}
                    Quantifier::All => self.word("ALL"),
                    Quantifier::Distinct => self.word("DISTINCT"),
                }
                self.operand(right, false);
            }
            Body::Values(rows) => {
                self.word("VALUES");
                self.list(rows, |p, row| p.bracketed(|p| p.exprs(row)));
            }
        }
    }

    fn operand(&mut self, body: &Body, chain: bool) {
        if matches!(body, Body::Set { .. }) && !chain {
            self.bracketed(|p| p.body(body));
        } else {
            self.body(body);
        }
    }

    fn select(&mut self, select: &Select) {
        let Select { distinct, top, items, from, filter, group_by, having, windows } = select;
        self.word("SELECT");
        match distinct {
            Distinct::No => {}
            Distinct::All => self.word("ALL"),
            Distinct::Yes => self.word("DISTINCT"),
            Distinct::On(list) => {
                self.word("DISTINCT ON");
                self.bracketed(|p| p.exprs(list));
            }
        }
        if let Some(Top { quantity, percent, ties }) = top {
            self.word("TOP");
            self.bracketed(|p| p.expr(quantity));
            if *percent {
                self.word("PERCENT");
            }
            if *ties {
                self.word("WITH TIES");
            }
        }
        self.list(items, |p, item| match item {
            Item::Star => p.word("*"),
            Item::QualifiedStar(parts) => {
                p.dotted(parts);
                p.word(".");
                p.word("*");
            }
            Item::Expr { expr, alias } => {
                p.expr(expr);
                if let Some(alias) = alias {
                    p.word("AS");
                    p.name(alias);
                }
            }
        });
        if !from.is_empty() {
            self.word("FROM");
            self.list(from, |p, from| p.from(from));
        }
        if let Some(filter) = filter {
            self.word("WHERE");
            self.expr(filter);
        }
        if !group_by.is_empty() {
            self.word("GROUP BY");
            self.exprs(group_by);
        }
        if let Some(having) = having {
            self.word("HAVING");
            self.expr(having);
        }
        if !windows.is_empty() {
            self.word("WINDOW");
            self.list(windows, |p, (name, window)| {
                p.name(name);
                p.word("AS");
                p.window(window);
            });
        }
    }

    fn from(&mut self, from: &From) {
        let From { first, joins } = from;
        self.factor(first);
        for Join { kind, factor, on } in joins {
            if *on == On::Natural {
                self.word("NATURAL");
            }
            self.word(match kind {
                JoinKind::Inner => "INNER JOIN",
                JoinKind::Left => "LEFT JOIN",
                JoinKind::Right => "RIGHT JOIN",
                JoinKind::Full => "FULL JOIN",
                JoinKind::Cross => "CROSS JOIN",
                JoinKind::CrossApply => "CROSS APPLY",
                JoinKind::OuterApply => "OUTER APPLY",
            });
            self.factor(factor);
            match on {
                On::None | On::Natural => {}
                On::Expr(expr) => {
                    self.word("ON");
                    self.expr(expr);
                }
                On::Using(columns) => {
                    self.word("USING");
                    self.names_in_brackets(columns);
                }
            }
        }
    }

    fn alias(&mut self, alias: &Option<Alias>) {
        if let Some(Alias { name, columns }) = alias {
            self.word("AS");
            self.name(name);
            if !columns.is_empty() {
                self.names_in_brackets(columns);
            }
        }
    }

    fn factor(&mut self, factor: &Factor) {
        match factor {
            Factor::Table { name, alias } => {
                self.dotted(name);
                self.alias(alias);
            }
            Factor::Series { lateral, args, alias } => {
                if *lateral {
                    self.word("LATERAL");
                }
                self.function_name("generate_series");
                self.bracketed(|p| p.exprs(args));
                self.alias(alias);
            }
            Factor::Derived { lateral, query, alias } => {
                if *lateral {
                    self.word("LATERAL");
                }
                self.bracketed(|p| p.query(query));
                self.alias(alias);
            }
            Factor::Nested(from) => self.bracketed(|p| p.from(from)),
        }
    }

    /// PostgreSQL functions are written with their schema, so that a user's function cannot stand in for one.
    fn function_name(&mut self, name: &'static str) {
        if !self.postgres() {
            self.word(&name.to_ascii_uppercase());
        } else if names::is_syntax_word(name) {
            self.word(name);
        } else {
            self.word("pg_catalog");
            self.word(".");
            self.word(name);
        }
    }

    fn orders(&mut self, orders: &[Order]) {
        self.list(orders, |p, Order { expr, descending, nulls_first }| {
            p.expr(expr);
            match descending {
                None => {}
                Some(false) => p.word("ASC"),
                Some(true) => p.word("DESC"),
            }
            match nulls_first {
                None => {}
                Some(true) => p.word("NULLS FIRST"),
                Some(false) => p.word("NULLS LAST"),
            }
        });
    }

    fn exprs(&mut self, list: &[Expr]) {
        self.list(list, |p, expr| p.expr(expr));
    }

    /// An operand, in brackets so that nothing beside it can bind to a part of it.
    fn part(&mut self, expr: &Expr) {
        self.bracketed(|p| p.expr(expr));
    }

    fn sets(&mut self, sets: &[Vec<Expr>], always: bool) {
        self.bracketed(|p| {
            p.list(sets, |p, set| {
                if !always && set.len() == 1 {
                    p.expr(&set[0]);
                } else {
                    p.bracketed(|p| p.exprs(set));
                }
            })
        });
    }

    fn negation(&mut self, negated: bool) {
        if negated {
            self.word("NOT");
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Column(parts) => self.dotted(parts),
            Expr::Number(number) => self.word(number),
            Expr::Str { value, national } => self.value(value, *national),
            Expr::Bool(value) => self.word(if *value { "TRUE" } else { "FALSE" }),
            Expr::Null => self.word("NULL"),
            Expr::Typed(to, value) => {
                self.data_type(*to);
                self.text(value, false);
            }
            Expr::Interval(value, unit) => {
                self.word("INTERVAL");
                self.text(value, false);
                if let Some(unit) = unit {
                    self.word(&unit.to_ascii_uppercase());
                }
            }
            Expr::Binary(left, op, right) => self.bracketed(|p| {
                p.expr(left);
                p.word(op.text());
                p.expr(right);
            }),
            Expr::Unary(op, inner) => self.bracketed(|p| {
                p.word(match op {
                    UnOp::Not => "NOT",
                    UnOp::Minus => "-",
                    UnOp::Plus => "+",
                    UnOp::BitNot => "~",
                });
                p.part(inner);
            }),
            Expr::Is(inner, kind) => self.bracketed(|p| {
                p.part(inner);
                p.word(match kind {
                    IsKind::Null => "IS NULL",
                    IsKind::NotNull => "IS NOT NULL",
                    IsKind::True => "IS TRUE",
                    IsKind::NotTrue => "IS NOT TRUE",
                    IsKind::False => "IS FALSE",
                    IsKind::NotFalse => "IS NOT FALSE",
                });
            }),
            Expr::Distinct { left, right, negated } => self.bracketed(|p| {
                p.part(left);
                p.word("IS");
                p.negation(*negated);
                p.word("DISTINCT FROM");
                p.part(right);
            }),
            Expr::Between { expr, negated, low, high } => self.bracketed(|p| {
                p.part(expr);
                p.negation(*negated);
                p.word("BETWEEN");
                p.part(low);
                p.word("AND");
                p.part(high);
            }),
            Expr::InList { expr, negated, list } => self.bracketed(|p| {
                p.part(expr);
                p.negation(*negated);
                p.word("IN");
                p.bracketed(|p| p.exprs(list));
            }),
            Expr::InQuery { expr, negated, query } => self.bracketed(|p| {
                p.part(expr);
                p.negation(*negated);
                p.word("IN");
                p.bracketed(|p| p.query(query));
            }),
            Expr::Like { expr, negated, insensitive, pattern, escape } => self.bracketed(|p| {
                p.part(expr);
                p.negation(*negated);
                p.word(if *insensitive { "ILIKE" } else { "LIKE" });
                p.part(pattern);
                if let Some(escape) = escape {
                    p.word("ESCAPE");
                    p.value(escape, false);
                }
            }),
            Expr::Quantified { left, op, all, query } => self.bracketed(|p| {
                p.part(left);
                p.word(op.text());
                p.word(if *all { "ALL" } else { "ANY" });
                p.bracketed(|p| p.query(query));
            }),
            Expr::Exists { negated, query } => self.bracketed(|p| {
                p.negation(*negated);
                p.word("EXISTS");
                p.bracketed(|p| p.query(query));
            }),
            Expr::Subquery(query) => self.bracketed(|p| p.query(query)),
            Expr::Case { operand, branches, otherwise } => {
                self.word("CASE");
                if let Some(operand) = operand {
                    self.expr(operand);
                }
                for (condition, result) in branches {
                    self.word("WHEN");
                    self.expr(condition);
                    self.word("THEN");
                    self.expr(result);
                }
                if let Some(otherwise) = otherwise {
                    self.word("ELSE");
                    self.expr(otherwise);
                }
                self.word("END");
            }
            Expr::Cast { try_, expr, to } => {
                self.word(if *try_ { "TRY_CAST" } else { "CAST" });
                let postgres = self.postgres();
                self.bracketed(|p| {
                    match &**expr {
                        Expr::Str { value, national } if postgres && to.bounded_for_text() => p.text(value, *national),
                        other => p.expr(other),
                    }
                    p.word("AS");
                    p.data_type(*to);
                });
            }
            Expr::Convert { try_, to, expr, style } => {
                self.word(if *try_ { "TRY_CONVERT" } else { "CONVERT" });
                self.bracketed(|p| {
                    p.data_type(*to);
                    p.word(",");
                    p.expr(expr);
                    if let Some(style) = style {
                        p.word(",");
                        p.word(style);
                    }
                });
            }
            Expr::Function(call) => self.call(call),
            Expr::Extract(field, inner) => {
                self.word("EXTRACT");
                self.bracketed(|p| {
                    p.word(&field.to_ascii_uppercase());
                    p.word("FROM");
                    p.expr(inner);
                });
            }
            Expr::Substring { expr, from, count } => {
                self.word("SUBSTRING");
                let postgres = self.postgres();
                self.bracketed(|p| {
                    p.expr(expr);
                    if let Some(from) = from {
                        p.word(if postgres { "FROM" } else { "," });
                        p.expr(from);
                    }
                    if let Some(count) = count {
                        p.word(if postgres { "FOR" } else { "," });
                        p.expr(count);
                    }
                });
            }
            Expr::Trim { side, what, expr, characters } => {
                // T-SQL writes FROM only after the characters to remove.
                let from = what.is_some() || (self.postgres() && side.is_some());
                self.word("TRIM");
                self.bracketed(|p| {
                    if let Some(side) = side {
                        p.word(match side {
                            TrimSide::Both => "BOTH",
                            TrimSide::Leading => "LEADING",
                            TrimSide::Trailing => "TRAILING",
                        });
                    }
                    if let Some(what) = what {
                        p.part(what);
                    }
                    if from {
                        p.word("FROM");
                    }
                    p.expr(expr);
                    for more in characters {
                        p.word(",");
                        p.expr(more);
                    }
                });
            }
            Expr::Position { needle, hay } => {
                self.word("POSITION");
                self.bracketed(|p| {
                    p.part(needle);
                    p.word("IN");
                    p.part(hay);
                });
            }
            Expr::Overlay { expr, what, from, count } => {
                self.word("OVERLAY");
                self.bracketed(|p| {
                    p.expr(expr);
                    p.word("PLACING");
                    p.expr(what);
                    p.word("FROM");
                    p.expr(from);
                    if let Some(count) = count {
                        p.word("FOR");
                        p.expr(count);
                    }
                });
            }
            Expr::AtTimeZone(time, zone) => self.bracketed(|p| {
                p.part(time);
                p.word("AT TIME ZONE");
                p.part(zone);
            }),
            Expr::Rollup(sets) => {
                self.word("ROLLUP");
                self.sets(sets, false);
            }
            Expr::Cube(sets) => {
                self.word("CUBE");
                self.sets(sets, false);
            }
            Expr::GroupingSets(sets) => {
                self.word("GROUPING SETS");
                self.sets(sets, true);
            }
        }
    }

    fn call(&mut self, call: &Call) {
        let Call { name, bare, distinct, args, order_by, within_group, filter, over } = call;
        if *bare {
            self.word(&name.to_ascii_uppercase());
        } else {
            self.function_name(name);
            self.bracketed(|p| {
                match distinct {
                    None => {}
                    Some(true) => p.word("DISTINCT"),
                    Some(false) => p.word("ALL"),
                }
                // One group of STRING_AGG cannot pass the 8,000 bytes of a type that is not `max`.
                let mut collected = *name == "string_agg";
                p.list(args, |p, arg| match arg {
                    Arg::Expr(expr) if std::mem::take(&mut collected) => {
                        p.word("CAST");
                        p.bracketed(|p| {
                            p.expr(expr);
                            p.word("AS");
                            p.data_type(SqlType::NVarchar(Length::Sized(4_000)));
                        });
                    }
                    Arg::Expr(expr) => p.expr(expr),
                    Arg::Star => p.word("*"),
                    Arg::Named(name, value) => {
                        p.name(name);
                        p.word("=>");
                        p.expr(value);
                    }
                    Arg::Part(part) => p.word(part),
                });
                if !order_by.is_empty() {
                    p.word("ORDER BY");
                    p.orders(order_by);
                }
            });
        }
        if !within_group.is_empty() {
            self.word("WITHIN GROUP");
            self.bracketed(|p| {
                p.word("ORDER BY");
                p.orders(within_group);
            });
        }
        if let Some(filter) = filter {
            self.word("FILTER");
            self.bracketed(|p| {
                p.word("WHERE");
                p.expr(filter);
            });
        }
        match over.as_deref() {
            None => {}
            Some(Over::Named(name)) => {
                self.word("OVER");
                self.name(name);
            }
            Some(Over::Spec(window)) => {
                self.word("OVER");
                self.window(window);
            }
        }
    }

    fn window(&mut self, window: &Window) {
        let Window { base, partition_by, order_by, frame } = window;
        self.bracketed(|p| {
            if let Some(base) = base {
                p.name(base);
            }
            if !partition_by.is_empty() {
                p.word("PARTITION BY");
                p.exprs(partition_by);
            }
            if !order_by.is_empty() {
                p.word("ORDER BY");
                p.orders(order_by);
            }
            if let Some(Frame { units, start, end }) = frame {
                p.word(match units {
                    FrameUnits::Rows => "ROWS",
                    FrameUnits::Range => "RANGE",
                    FrameUnits::Groups => "GROUPS",
                });
                match end {
                    None => p.bound(start),
                    Some(end) => {
                        p.word("BETWEEN");
                        p.bound(start);
                        p.word("AND");
                        p.bound(end);
                    }
                }
            }
        });
    }

    fn bound(&mut self, bound: &Bound) {
        let (rows, side) = match bound {
            Bound::CurrentRow => return self.word("CURRENT ROW"),
            Bound::Preceding(rows) => (rows, "PRECEDING"),
            Bound::Following(rows) => (rows, "FOLLOWING"),
        };
        match rows {
            None => self.word("UNBOUNDED"),
            Some(rows) => self.word(&rows.to_string()),
        }
        self.word(side);
    }

    fn data_type(&mut self, to: SqlType) {
        let sized = |word: &str, length: Length| match length {
            Length::Unsized => word.to_string(),
            Length::Sized(n) => format!("{word}({n})"),
        };
        let precise = |word: &str, precision: Option<u64>| match precision {
            None => word.to_string(),
            Some(n) => format!("{word}({n})"),
        };
        let exact = |word: &str, exact: Exact| match exact {
            Exact::Unsized => word.to_string(),
            Exact::Precision(p) => format!("{word}({p})"),
            Exact::Scale(p, s) => format!("{word}({p},{s})"),
        };
        let word = match to {
            SqlType::TinyInt => "TINYINT".to_string(),
            SqlType::SmallInt => "SMALLINT".to_string(),
            SqlType::Int => "INT".to_string(),
            SqlType::BigInt => "BIGINT".to_string(),
            SqlType::Numeric(size) => exact("NUMERIC", size),
            SqlType::Decimal(size) => exact("DECIMAL", size),
            SqlType::Real => "REAL".to_string(),
            SqlType::DoublePrecision => "DOUBLE PRECISION".to_string(),
            SqlType::Float(size) => exact("FLOAT", size),
            SqlType::Varchar(size) => sized("VARCHAR", size),
            SqlType::NVarchar(size) => sized("NVARCHAR", size),
            SqlType::Char(size) => sized("CHAR", size),
            SqlType::NChar(size) => sized("NCHAR", size),
            SqlType::Text => "TEXT".to_string(),
            SqlType::Boolean => "BOOLEAN".to_string(),
            SqlType::Bit => "BIT".to_string(),
            SqlType::Date => "DATE".to_string(),
            SqlType::Time(precision) => precise("TIME", precision),
            SqlType::Timestamp(precision) => precise("TIMESTAMP", precision),
            SqlType::TimestampTz(precision) => format!("{} WITH TIME ZONE", precise("TIMESTAMP", precision)),
            SqlType::Interval => "INTERVAL".to_string(),
            SqlType::DateTime => "DATETIME".to_string(),
            SqlType::DateTime2(precision) => precise("DATETIME2", precision),
            SqlType::SmallDateTime => "SMALLDATETIME".to_string(),
            SqlType::DateTimeOffset(precision) => precise("DATETIMEOFFSET", precision),
            SqlType::Money => "MONEY".to_string(),
            SqlType::SmallMoney => "SMALLMONEY".to_string(),
            SqlType::UniqueIdentifier => "UNIQUEIDENTIFIER".to_string(),
            SqlType::Uuid => "UUID".to_string(),
        };
        self.word(&word);
    }
}
