//! The rules, on our own tree: tables and WITH names, columns, sizes, text growth and series. They also rewrite the
//! tree so that names cannot be confused: tables become schema-qualified with the spelling the workspace stores, and
//! WITH queries get generated names that are aliased back where they are used.

use std::collections::HashMap;

use chrono::{Datelike, Months, NaiveDate, NaiveDateTime, TimeDelta};
use dbsc_core::{AllowedObjects, DbKind, GuardLimits, ReadTable, Rejection};

use crate::lower::{Lowered, NOT_ONE_SELECT, RECURSIVE};
use crate::names::{self, Class};
use crate::tree::*;

/// The size of a value: at most `k` times the largest stored value plus `c` written characters. `d` is how many stored
/// numbers are multiplied into it: their digits add up.
#[derive(Debug, Clone, Copy)]
struct Size {
    k: u64,
    c: u64,
    d: u64,
}

impl Size {
    /// A stored value, and anything computed that is not longer than one.
    const STORED: Size = Size { k: 1, c: 0, d: 1 };
    const NONE: Size = Size { k: 0, c: 0, d: 0 };

    fn written(c: u64) -> Size {
        Size { k: 0, c, d: 0 }
    }

    /// One or the other.
    fn or(self, other: Size) -> Size {
        Size { k: self.k.max(other.k), c: self.c.max(other.c), d: self.d.max(other.d) }
    }

    /// One after the other.
    fn and(self, other: Size) -> Size {
        Size { k: self.k.saturating_add(other.k), c: self.c.saturating_add(other.c), d: self.d.max(other.d) }
    }

    /// One number times or over the other: the result can have the digits of both.
    fn product(self, other: Size) -> Size {
        Size { k: self.k.max(other.k), c: self.c.saturating_add(other.c), d: self.d.saturating_add(other.d) }
    }

    fn times(self, n: u64) -> Size {
        Size { k: self.k.saturating_mul(n), c: self.c.saturating_mul(n), d: self.d }
    }
}

/// Returns the tables the statement reads, each once, with the columns the catalog holds for it, and the most columns
/// a star of it gives.
pub(crate) fn apply(
    query: &mut Query,
    kind: DbKind,
    allowed: &AllowedObjects,
    limits: &GuardLimits,
) -> Lowered<(Vec<ReadTable>, u64)> {
    let case_sensitive = match kind {
        DbKind::Postgres => true,
        // The database's own rule, so a WITH name never hides a table the server would read.
        DbKind::SqlServer => allowed.case_sensitive.ok_or_else(|| {
            Rejection::new("How this database compares names is not known. Save the database connection again.")
        })?,
    };
    if matches!(query.body, Body::Values(_)) {
        return Err(Rejection::fixable(NOT_ONE_SELECT));
    }
    let mut rules = Rules {
        kind,
        allowed,
        limits,
        case_sensitive,
        ctes: Vec::new(),
        generated: 0,
        itself: None,
        sources: Vec::new(),
        all_sources: Vec::new(),
        qualified: Vec::new(),
        read: Vec::new(),
        cut: Vec::new(),
        hidden: Vec::new(),
        queries: 0,
        string_calls: 0,
        rows: 1,
        row: Size::NONE,
        held: Size::NONE,
        statement_held: Size::NONE,
        row_written: 0,
        total: Size::STORED,
        all_growth: 0,
        widest_star: 0,
        wide_rows: false,
        padded: 0,
        seen: 1,
        found: 1,
        enclosing: 1,
    };
    rules.query(query, true)?;
    rules.sql_server_columns()?;
    // char(n) pads every value, so it is bounded together with the rows the series make.
    if rules.padded.saturating_mul(rules.rows) > u128::from(GuardLimits::MAX_PADDED_CHARACTERS) {
        return Err(Rejection::fixable(GuardLimits::TOO_MUCH_PADDING));
    }
    // So are written texts and numbers: a sort writes every row of them to the server's disk.
    if u128::from(rules.row_written).saturating_mul(rules.rows) > u128::from(GuardLimits::MAX_PADDED_CHARACTERS) {
        return Err(Rejection::fixable(format!(
            "Written texts and numbers in the rows, over all rows of the series, may be {} characters at most. Write less or make fewer rows.",
            GuardLimits::MAX_PADDED_CHARACTERS
        )));
    }
    if rules.wide_rows {
        return Err(Rejection::fixable(format!(
            "Written texts and numbers may be {MAX_WRITTEN_OF_ONE_OF_MANY_ROWS} characters in one row at most when the \
             rows do not come from one row. Write less."
        )));
    }
    Ok((rules.read, rules.widest_star))
}

/// The written characters one row may hold when the rows come from anything but one row or a series (those are
/// counted by their number): a sort writes every row to the server's disk.
const MAX_WRITTEN_OF_ONE_OF_MANY_ROWS: u64 = 10_000;

/// What a query or a source gives. The names are those known for sure, one for every position, with an empty one for
/// a column without a known name. Complete: every name is known.
#[derive(Debug, Clone, Default)]
struct Columns {
    names: Vec<Name>,
    /// PostgreSQL: what is known of the type of each name, at the same position.
    families: Vec<Option<Family>>,
    complete: bool,
    /// How many columns a star over it gives, also those without a known name.
    width: u64,
    /// A star whose columns are not all listed stands among them, so no type is known from there on.
    shifted: bool,
    /// The rows can be more than one for a reason a series does not count: a table, VALUES, a set operation, a join.
    many: bool,
}

impl Columns {
    fn family_at(&self, at: usize) -> Option<Family> {
        self.families.get(at).copied().flatten()
    }

    /// The columns of a source behind a star.
    fn add(&mut self, source: &Columns) {
        // The positions after a source that does not list every column are not those of this list.
        let listed = source.names.len() as u64 == source.width;
        for (at, name) in source.names.iter().enumerate() {
            self.names.push(name.clone());
            self.families.push(if self.shifted || !listed { None } else { source.family_at(at) });
        }
        self.shifted |= source.shifted || !listed;
    }

    /// A column list after an alias renames the first columns and hides their old names.
    fn renamed(&self, names: &[Name]) -> Columns {
        if names.is_empty() {
            return self.clone();
        }
        let mut all = names.to_vec();
        // Only a complete list is known by position.
        let mut families = Vec::new();
        if self.complete {
            all.extend(self.names.iter().skip(names.len()).cloned());
            families = self.families.clone();
        }
        Columns { names: all, families, ..*self }
    }
}

/// One table-like thing a name can point at. `schema` is set only for a table used without an alias.
struct Source<'a> {
    /// Empty for a sub-query without a name: nothing can point at it, but its columns are in view.
    name: Name,
    schema: Option<Name>,
    columns: Columns,
    /// A table used with its own column names: the catalog types. Only those of `columns` may be asked (`type_of`).
    types: Option<&'a HashMap<String, String>>,
    /// PostgreSQL: the name written alone is the whole row. Not so for a series, which gives one value.
    row: bool,
}

impl<'a> Source<'a> {
    /// The catalog type of a column the server can see here; a hidden column is not one.
    fn type_of(&self, name: &Name) -> Option<&'a String> {
        self.types.filter(|_| self.columns.names.contains(name)).and_then(|types| types.get(name))
    }
}

/// What the catalog type of a column says.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Number,
    /// An array, json or jsonb: not one value to `||`.
    Nested,
    Other,
}

fn kind_of(catalog_type: &str) -> Kind {
    match catalog_type {
        "smallint" | "integer" | "bigint" | "real" | "double precision" | "numeric" => Kind::Number,
        "json" | "jsonb" => Kind::Nested,
        other if other.ends_with("[]") => Kind::Nested,
        other if other.starts_with("numeric(") => Kind::Number,
        _ => Kind::Other,
    }
}

/// What is known of the type of a PostgreSQL value, to give a written text beside it a type. A wrong answer only
/// makes the server refuse the statement: the types a text is cast to are all bounded.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Family {
    Text,
    Boolean,
    Integer,
    BigInt,
    Numeric,
    Date,
    Time,
    Timestamp,
    TimestampTz,
    Interval,
    Uuid,
    /// json, jsonb, an array, a range or a multirange.
    Nested,
    /// A type of the database's own: an enum, a domain, a composite.
    Named,
    Citext,
}

impl Family {
    /// The type written for a text read as this one; `None`: it stays a text.
    fn cast(self) -> Option<SqlType> {
        Some(match self {
            Family::Boolean => SqlType::Boolean,
            Family::Integer => SqlType::Int,
            Family::BigInt => SqlType::BigInt,
            Family::Numeric => SqlType::Numeric(Exact::Scale(MAX_PRECISION, DEFAULT_SCALE)),
            Family::Date => SqlType::Date,
            Family::Time => SqlType::Time(None),
            Family::Timestamp => SqlType::Timestamp(None),
            Family::TimestampTz => SqlType::TimestampTz(None),
            Family::Interval => SqlType::Interval,
            Family::Uuid => SqlType::Uuid,
            Family::Text | Family::Nested | Family::Named | Family::Citext => return None,
        })
    }

    fn number(self) -> bool {
        matches!(self, Family::Integer | Family::BigInt | Family::Numeric)
    }
}

/// The family of a catalog type as `format_type` writes it with only `pg_catalog` on the search path, so that every
/// type of the database's own has a schema. `None`: none of those a text is given.
fn family_of(catalog_type: &str) -> Option<Family> {
    if catalog_type.ends_with("[]") {
        return Some(Family::Nested);
    }
    if catalog_type.contains('.') && !catalog_type.starts_with("numeric(") {
        return Some(if catalog_type.trim_end_matches('"').ends_with("citext") { Family::Citext } else { Family::Named });
    }
    // Sizes are written inside the name: `timestamp(3) without time zone`.
    let plain = match (catalog_type.find('('), catalog_type.find(')')) {
        (Some(from), Some(to)) if from < to => format!("{}{}", &catalog_type[..from], &catalog_type[to + 1..]),
        _ => catalog_type.to_string(),
    };
    Some(match plain.as_str() {
        "text" | "character varying" | "character" | "bpchar" | "name" => Family::Text,
        "boolean" => Family::Boolean,
        "smallint" | "integer" => Family::Integer,
        "bigint" => Family::BigInt,
        "numeric" => Family::Numeric,
        "date" => Family::Date,
        "time without time zone" => Family::Time,
        "timestamp without time zone" => Family::Timestamp,
        "timestamp with time zone" => Family::TimestampTz,
        "interval" => Family::Interval,
        "uuid" => Family::Uuid,
        "json" | "jsonb" => Family::Nested,
        other if other.ends_with("range") => Family::Nested,
        _ => return None,
    })
}

/// The family of a value cast to `to`.
fn family_of_type(to: SqlType) -> Option<Family> {
    Some(match to {
        SqlType::Text | SqlType::Varchar(_) | SqlType::Char(_) => Family::Text,
        SqlType::Boolean => Family::Boolean,
        SqlType::SmallInt | SqlType::Int => Family::Integer,
        SqlType::BigInt => Family::BigInt,
        SqlType::Numeric(_) | SqlType::Decimal(_) => Family::Numeric,
        SqlType::Date => Family::Date,
        SqlType::Time(_) => Family::Time,
        SqlType::Timestamp(_) => Family::Timestamp,
        SqlType::TimestampTz(_) => Family::TimestampTz,
        SqlType::Interval => Family::Interval,
        SqlType::Uuid => Family::Uuid,
        _ => return None,
    })
}

/// One family for several values: the same one, or the wider number. Anything else is not known.
fn merged(left: Family, right: Family) -> Option<Family> {
    match (left, right) {
        _ if left == right => Some(left),
        _ if left.number() && right.number() => {
            Some(if left == Family::Numeric || right == Family::Numeric { Family::Numeric } else { Family::BigInt })
        }
        _ => None,
    }
}

/// `(SELECT columns FROM schema.table) AS alias`.
fn only(table: Vec<Name>, columns: Vec<Name>, alias: Alias) -> Factor {
    let item = |column| Item::Expr { expr: Expr::Column(vec![column]), alias: None };
    let select = Select {
        distinct: Distinct::No,
        top: None,
        items: columns.into_iter().map(item).collect(),
        from: vec![From { first: Factor::Table { name: table, alias: None }, joins: Vec::new() }],
        filter: None,
        group_by: Vec::new(),
        having: None,
        windows: Vec::new(),
    };
    let query = Query {
        with: Vec::new(),
        body: Body::Select(Box::new(select)),
        order_by: Vec::new(),
        limit: None,
        offset: None,
        fetch: None,
    };
    Factor::Derived { lateral: false, query: Box::new(query), alias: Some(alias) }
}

fn is_str(expr: &Expr) -> bool {
    matches!(expr, Expr::Str { .. })
}

/// Writes the type around a written text.
fn give(expr: &mut Expr, to: SqlType) {
    let value = std::mem::replace(expr, Expr::Null);
    *expr = Expr::Cast { try_: false, expr: Box::new(value), to };
}

/// A plain decimal that fits `NUMERIC(38,10)` without being rounded.
fn fits_numeric(text: &str) -> bool {
    let number = text.trim();
    let number = number.strip_prefix(['+', '-']).unwrap_or(number);
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let decimals = DEFAULT_SCALE.unsigned_abs();
    digits(whole)
        && digits(fraction)
        && !(whole.is_empty() && fraction.is_empty())
        && whole.len() as u64 <= MAX_PRECISION - decimals
        && fraction.len() as u64 <= decimals
}

fn nested_refusal() -> Rejection {
    Rejection::fixable(
        "A written text cannot be compared or mixed with an array or JSON value, or a range, here. Compare its \
         text, CAST(column AS text).",
    )
}

fn citext_refusal() -> Rejection {
    Rejection::fixable(
        "A citext column would be compared as ordinary text here, with upper and lower case different. Write \
         lower(CAST(column AS text)) and the text in lower case.",
    )
}

fn named_refusal() -> Rejection {
    Rejection::fixable(
        "A written text cannot be mixed with a column of a type of the database's own here. Write CAST(column AS text).",
    )
}

/// A WITH query in view: the name it was written with, the name it is printed with, and what it gives.
struct With {
    written: Name,
    generated: Name,
    columns: Columns,
    rows: u128,
    degree: u64,
}

struct Rules<'a> {
    kind: DbKind,
    allowed: &'a AllowedObjects,
    limits: &'a GuardLimits,
    case_sensitive: bool,
    ctes: Vec<With>,
    generated: usize,
    /// SQL Server: the WITH query being read, which would be recursive if it named itself.
    itself: Option<Name>,
    /// PostgreSQL: the sources of this query and the ones around it.
    sources: Vec<Source<'a>>,
    /// SQL Server: every source name of the statement, and the qualified columns to check against them.
    all_sources: Vec<Name>,
    qualified: Vec<Vec<Name>>,
    /// The tables read, for the check before a run.
    read: Vec<ReadTable>,
    /// The tables read that have hidden columns, and the names of those columns (ADR 0004, M3 b).
    cut: Vec<(Name, Name)>,
    hidden: Vec<Name>,
    queries: usize,
    string_calls: usize,
    /// Rows the series make, multiplied over every use.
    rows: u128,
    /// The sizes of everything that makes one row of the query being read, added up.
    row: Size,
    /// The sizes of every value of every expression of the query level being read, added up: the server holds all of
    /// them until the row is done.
    held: Size,
    /// `held` of every query level read, added up, each in stored values and written characters.
    statement_held: Size,
    /// The written characters of one row of every query level, added up: each level may sort its rows.
    row_written: u64,
    /// The size composed over every query level read so far.
    total: Size,
    /// `k` of every string-building call together.
    all_growth: u64,
    /// The most columns a star of the statement gives.
    widest_star: u64,
    /// A level of many rows holds more written characters in a row than it may.
    wide_rows: bool,
    /// Characters each row is padded to by char(n).
    padded: u128,
    /// PostgreSQL, how many stored numbers can be multiplied into one value: the most among the sources this query can
    /// read (`seen`), among its sub-queries (`found`), and what was in view around the current SELECT (`enclosing`).
    /// Queries side by side take the most of each other; only a query that reads another multiplies with it.
    seen: u64,
    found: u64,
    enclosing: u64,
}

impl<'a> Rules<'a> {
    fn postgres(&self) -> bool {
        self.kind == DbKind::Postgres
    }

    /// The server's name rule. Case is only ignored for ASCII letters; other characters must match exactly.
    fn same(&self, left: &str, right: &str) -> bool {
        if self.case_sensitive { left == right } else { left.eq_ignore_ascii_case(right) }
    }

    fn fits(&self, size: Size) -> Lowered<()> {
        if size.k > self.limits.max_text_growth as u64 {
            return Err(Rejection::fixable(format!(
                "Joining or replacing text could make a value more than {} times longer. Build the text with fewer steps.",
                self.limits.max_text_growth
            )));
        }
        if size.c > GuardLimits::MAX_WRITTEN_CHARACTERS {
            return Err(Rejection::fixable(format!(
                "Written texts could make a value more than {} characters longer. Write less text or join it fewer times.",
                GuardLimits::MAX_WRITTEN_CHARACTERS
            )));
        }
        Ok(())
    }

    /// `size` is in values of the levels below (`self.total`), each of its own size, plus its own written characters.
    /// This is it in stored values and written characters.
    fn composed(&self, size: Size) -> Size {
        let written = size.k.saturating_mul(self.total.c).saturating_add(size.c);
        Size { k: size.k.saturating_mul(self.total.k), c: written, d: 0 }
    }

    /// One value can be bounded and many together still not: the server builds all of them in memory at once.
    fn together_fits(&self, size: Size, what: &str) -> Lowered<()> {
        if size.k > GuardLimits::MAX_GROWTH_OF_ALL_CALLS || size.c > GuardLimits::MAX_WRITTEN_CHARACTERS {
            return Err(Rejection::fixable(format!(
                "All {what} together could be more than {} times longer than a value, or more than {} characters of \
                 written text. Use fewer or shorter columns.",
                GuardLimits::MAX_GROWTH_OF_ALL_CALLS,
                GuardLimits::MAX_WRITTEN_CHARACTERS
            )));
        }
        Ok(())
    }

    /// How often SQL Server holds an operand of a form it writes as CASE. A column or a written value is not counted
    /// again: it cannot grow when the form is nested. PostgreSQL evaluates these operands once.
    fn case_copies(&self, operand: &Expr, written: usize) -> u64 {
        if self.postgres() || matches!(operand, Expr::Column(_)) || written_value(operand) { 1 } else { written as u64 }
    }

    fn hold(&mut self, size: Size) {
        self.held = self.held.and(size);
    }

    fn widen(&mut self, size: Size) {
        self.row = self.row.and(size);
    }

    /// Returns the columns and the degree of what the query gives (see `seen`).
    fn query(&mut self, query: &mut Query, top: bool) -> Lowered<(Columns, u64)> {
        self.queries += 1;
        if self.queries > GuardLimits::MAX_QUERY_DEPTH {
            return Err(Rejection::fixable(format!(
                "Queries are nested more than {} levels deep.",
                GuardLimits::MAX_QUERY_DEPTH
            )));
        }
        // PostgreSQL hands an ORDER BY written after a bracketed SELECT to that SELECT, where its sources are in view
        // again, a whole row among them.
        if self.postgres() && matches!(query.body, Body::Nested(_)) && !query.order_by.is_empty() {
            return Err(Rejection::fixable("Write ORDER BY inside the brackets, not after them."));
        }
        // Sorting VALUES puts its rows in view under the name "*VALUES*", a whole row the guard does not know.
        if self.postgres() && matches!(query.body, Body::Values(_)) && !query.order_by.is_empty() {
            return Err(Rejection::fixable("ORDER BY is not allowed on VALUES. Sort where its rows are read."));
        }
        let ctes = self.ctes.len();
        if !query.with.is_empty() && !top && !self.postgres() {
            return Err(Rejection::fixable("WITH is only allowed at the start of the statement."));
        }
        for cte in &mut query.with {
            let written = cte.name.clone();
            if self.ctes[ctes..].iter().any(|other| self.same(&other.written, &written)) {
                return Err(Rejection::fixable(format!("The WITH name {written} is used twice.")));
            }
            let before = std::mem::replace(&mut self.rows, 1);
            if !self.postgres() {
                self.itself = Some(written.clone());
            }
            let (columns, degree) = self.query(&mut cte.query, false)?;
            let columns = columns.renamed(&cte.columns);
            cte.materialized = self.postgres() && computed(&cte.query);
            self.itself = None;
            let rows = std::mem::replace(&mut self.rows, before); // counted each time it is used
            self.generated += 1;
            cte.name = format!("__c{}", self.generated);
            self.ctes.push(With { written, generated: cte.name.clone(), columns, rows, degree });
        }
        let (seen, found) = (self.seen, std::mem::replace(&mut self.found, 1));
        let sources = self.sources.len();
        let mut block = Size::STORED;
        let row = std::mem::replace(&mut self.row, Size::NONE);
        let held = std::mem::replace(&mut self.held, Size::NONE);
        // Leaves the sources of a plain SELECT in view, for its ORDER BY.
        let columns = self.body(&mut query.body, &mut block)?;
        for order in &mut query.order_by {
            let size = self.expr(&mut order.expr)?;
            self.widen(size);
            block = block.or(size);
        }
        for bound in [&mut query.limit, &mut query.offset].into_iter().flatten() {
            // The fence written below is not counted, so that the printed text reads back with the same sizes.
            if matches!(&**bound, Expr::Number(number) if number == "0") {
                continue;
            }
            block = block.or(self.expr(bound)?);
        }
        if let Some(fetch) = &mut query.fetch {
            block = block.or(self.expr(&mut fetch.quantity)?);
        }
        let (of_row, of_level) = (self.composed(self.row), self.composed(self.held));
        self.together_fits(of_row, "columns of one row")?;
        self.together_fits(of_level, "expressions of one query")?;
        self.statement_held = self.statement_held.and(of_level);
        self.together_fits(self.statement_held, "expressions of the statement")?;
        // Refused at the end, so that a statement with another fault is told that one.
        self.wide_rows |= columns.many && of_row.c > MAX_WRITTEN_OF_ONE_OF_MANY_ROWS;
        self.row_written = self.row_written.saturating_add(of_row.c);
        (self.row, self.held) = (row, held);
        self.sources.truncate(sources);
        self.ctes.truncate(ctes);
        self.queries -= 1;
        let degree = block.d.max(1).saturating_mul(self.seen.max(self.found));
        (self.seen, self.found) = (seen, found);
        if degree > self.limits.max_text_growth as u64 {
            return Err(Rejection::fixable(format!(
                "Multiplying computed numbers over and over could make a number more than {} times longer. Compute it in fewer steps.",
                self.limits.max_text_growth
            )));
        }
        // This level reads what the inner ones built: `k` times their value, then its own written characters.
        let k = block.k.max(1);
        self.total = self.total.times(k).and(Size::written(block.c));
        self.fits(self.total)?;
        Ok((columns, degree))
    }

    /// A query used as a value or a test inside an expression.
    fn subquery(&mut self, query: &mut Query) -> Lowered<Option<Family>> {
        let (columns, degree) = self.query(query, false)?;
        self.found = self.found.max(degree);
        Ok(columns.family_at(0))
    }

    /// PostgreSQL, the fence of a set operation under IN, ANY or ALL: without it the server writes the join test
    /// again for every branch.
    fn fence_set_operation(&self, query: &mut Query) {
        if self.postgres() && set_operation(query) && !bounded(query) {
            query.offset = Some(Box::new(Expr::Number("0".to_string())));
        }
    }

    fn body(&mut self, body: &mut Body, block: &mut Size) -> Lowered<Columns> {
        match body {
            Body::Select(select) => self.select(select, block),
            Body::Nested(query) => {
                let (columns, degree) = self.query(query, false)?;
                self.found = self.found.max(degree);
                Ok(columns)
            }
            Body::Set { left, right, .. } => {
                let (mark, seen) = (self.sources.len(), self.seen);
                // Each side makes rows of its own.
                let before = std::mem::replace(&mut self.row, Size::NONE);
                let before_held = std::mem::replace(&mut self.held, Size::NONE);
                let mut columns = self.body(left, block)?;
                let left_held = std::mem::replace(&mut self.held, Size::NONE);
                let left_row = std::mem::replace(&mut self.row, Size::NONE);
                self.sources.truncate(mark);
                let left_seen = std::mem::replace(&mut self.seen, seen);
                let other = self.body(right, block)?;
                // A written text in one side takes the type of the other side's column. A column of which the sides
                // have two types has none that is known: the server takes the wider one, or refuses.
                for at in 0..columns.names.len().max(other.names.len()) {
                    let (own, theirs) = (columns.family_at(at), other.family_at(at));
                    let (own_written, theirs_written) = (written_at(left, at), written_at(right, at));
                    set_texts(left, at, theirs)?;
                    set_texts(right, at, own)?;
                    if let Some(slot) = columns.families.get_mut(at) {
                        *slot = match (own_written, theirs_written) {
                            (true, false) => theirs,
                            (false, true) => own,
                            _ => own.filter(|own| Some(*own) == theirs),
                        };
                    }
                }
                self.row = before.and(left_row.or(self.row));
                self.held = before_held.and(left_held).and(self.held);
                self.sources.truncate(mark);
                self.seen = self.seen.max(left_seen);
                columns.many = true;
                Ok(columns)
            }
            Body::Values(rows) => {
                let width = rows.first().map_or(0, Vec::len);
                let mut families = Vec::new();
                let mut widest = Size::NONE;
                for row in rows.iter_mut() {
                    let mut sum = Size::NONE;
                    for expr in row {
                        let size = self.expr(expr)?;
                        *block = block.or(size);
                        sum = sum.and(size);
                    }
                    widest = widest.or(sum);
                }
                self.widen(widest);
                for at in 0..width {
                    let mut column: Vec<&mut Expr> = rows.iter_mut().filter_map(|row| row.get_mut(at)).collect();
                    // Only texts and NULL give a text; values of two types give no known type.
                    let written = column.iter().all(|value| matches!(**value, Expr::Str { .. } | Expr::Null));
                    families.push(self.choose(&mut column)?.or_else(|| written.then_some(Family::Text)));
                }
                let names = (1..=width).map(|i| format!("column{i}")).collect();
                let many = rows.len() > 1;
                Ok(Columns { names, families, complete: true, width: width as u64, shifted: false, many })
            }
        }
    }

    fn select(&mut self, select: &mut Select, block: &mut Size) -> Lowered<Columns> {
        let Select { distinct, top, items, from, filter, group_by, having, windows } = select;
        let own = self.sources.len();
        let enclosing = std::mem::replace(&mut self.enclosing, self.seen);
        for from in from.iter_mut() {
            self.sources_of(from, block)?;
        }
        // Join conditions see every source of this query.
        for from in from.iter_mut() {
            self.conditions(from, block)?;
        }
        let mut most = *block;
        if let Distinct::On(list) = distinct {
            for expr in list {
                let size = self.expr(expr)?;
                self.widen(size);
                most = most.or(size);
            }
        }
        if let Some(top) = top {
            most = most.or(self.expr(&mut top.quantity)?);
        }
        // NATURAL and USING merge columns, so the positions of a star over them are not the positions listed here.
        let merged = from.iter().any(merges_columns);
        let joined = from.len() > 1 || from.iter().any(|from| !from.joins.is_empty());
        let many = joined || self.sources[own..].iter().any(|source| source.columns.many);
        let mut columns = Columns { complete: true, many, ..Columns::default() };
        for item in items {
            match item {
                Item::Star => {
                    columns.complete &= !merged;
                    columns.shifted |= merged;
                    let mut width = 0u64;
                    for source in &self.sources[own..] {
                        columns.add(&source.columns);
                        columns.complete &= source.columns.complete;
                        width = width.saturating_add(source.columns.width);
                    }
                    columns.width = columns.width.saturating_add(width);
                    self.widest_star = self.widest_star.max(width);
                    self.widen(Size::STORED.times(width));
                    self.hold(Size::STORED.times(width));
                }
                Item::QualifiedStar(parts) => {
                    self.whole_values_row(parts)?;
                    self.no_schema_name(parts)?;
                    // Part by part, as the server reads it, never as one joined text: a name, or the schema and name of
                    // a table used without an alias. A miss means the columns are not known.
                    let mut matches = self.sources[own..].iter().filter(|s| match parts.as_slice() {
                        [name] => self.same(&s.name, name),
                        [schema, name] => s.schema.as_ref().is_some_and(|own| self.same(own, schema)) && self.same(&s.name, name),
                        _ => false,
                    });
                    let width = match (matches.next(), matches.next()) {
                        (Some(source), None) => {
                            columns.add(&source.columns);
                            source.columns.width
                        }
                        // Which source the server takes is not known: as wide as all of them.
                        _ => {
                            columns.shifted = true;
                            self.sources.iter().fold(0u64, |sum, source| sum.saturating_add(source.columns.width))
                        }
                    };
                    columns.complete = false;
                    columns.width = columns.width.saturating_add(width);
                    self.widest_star = self.widest_star.max(width);
                    self.widen(Size::STORED.times(width));
                    self.hold(Size::STORED.times(width));
                }
                Item::Expr { expr, alias } => {
                    let size = self.expr(expr)?;
                    self.widen(size);
                    most = most.or(size);
                    columns.width = columns.width.saturating_add(1);
                    // The cast around a written text would name the column "text"; the server's own name for it stays.
                    if self.kind == DbKind::Postgres && alias.is_none() && is_str(expr) {
                        *alias = Some("?column?".to_string());
                    }
                    // Every position has its type, known or not; a column without a known name has an empty one.
                    let name = alias.clone().or_else(|| output_name(expr));
                    columns.complete &= name.is_some();
                    columns.names.push(name.unwrap_or_default());
                    // A sub-query gives a written text as a text.
                    let family = if is_str(expr) { Some(Family::Text) } else { self.family(expr) };
                    columns.families.push(family.filter(|_| !columns.shifted));
                }
            }
        }
        for expr in group_by.iter_mut() {
            let size = self.expr(expr)?;
            self.widen(size);
            most = most.or(size);
        }
        for expr in filter.iter_mut().chain(having.iter_mut()) {
            most = most.or(self.expr(expr)?);
        }
        for (_, window) in windows {
            most = most.or(self.window(window)?);
        }
        *block = most;
        self.enclosing = enclosing;
        Ok(columns)
    }

    fn sources_of(&mut self, from: &mut From, block: &mut Size) -> Lowered<()> {
        self.factor(&mut from.first, block)?;
        for join in &mut from.joins {
            self.factor(&mut join.factor, block)?;
        }
        Ok(())
    }

    fn conditions(&mut self, from: &mut From, block: &mut Size) -> Lowered<()> {
        if let Factor::Nested(inner) = &mut from.first {
            self.conditions(inner, block)?;
        }
        for join in &mut from.joins {
            if let Factor::Nested(inner) = &mut join.factor {
                self.conditions(inner, block)?;
            }
            match &mut join.on {
                On::Expr(expr) => *block = block.or(self.expr(expr)?),
                On::Using(columns) => {
                    for column in columns {
                        self.not_hidden(std::slice::from_ref(column))?;
                    }
                }
                On::None | On::Natural => {}
            }
        }
        Ok(())
    }

    fn source(&mut self, source: Source<'a>) {
        if !self.postgres() {
            self.all_sources.push(source.name.clone());
        }
        self.sources.push(source);
    }

    fn factor(&mut self, factor: &mut Factor, block: &mut Size) -> Lowered<()> {
        match factor {
            Factor::Table { name, alias } => {
                if let Some(cut) = self.table(name, alias)? {
                    *factor = cut;
                }
                Ok(())
            }
            Factor::Series { args, alias, .. } => {
                for arg in args.iter_mut() {
                    *block = block.or(self.expr(arg)?);
                }
                self.series(args)?;
                // A series gives one value: its column is named by the column list, else like the alias.
                let name = alias.as_ref().map_or_else(|| "generate_series".to_string(), |a| a.name.clone());
                let names = match alias {
                    Some(alias) if !alias.columns.is_empty() => alias.columns.clone(),
                    _ => vec![name.clone()],
                };
                let families = vec![self.series_family(args); names.len()];
                let columns = Columns { names, families, complete: false, width: 1, shifted: false, many: false };
                self.source(Source { name, schema: None, columns, types: None, row: false });
                self.series_texts(args);
                Ok(())
            }
            Factor::Derived { query, alias, lateral } => {
                // Only LATERAL reads the sources beside it.
                let seen = self.seen;
                if !*lateral {
                    self.seen = self.enclosing;
                }
                let (columns, degree) = self.query(query, false)?;
                if self.postgres() && computed(query) && !bounded(query) {
                    query.offset = Some(Box::new(Expr::Number("0".to_string())));
                }
                self.seen = seen.max(degree);
                let (name, columns) = match alias {
                    Some(alias) => (alias.name.clone(), columns.renamed(&alias.columns)),
                    None => (String::new(), columns),
                };
                self.source(Source { name, schema: None, columns, types: None, row: true });
                Ok(())
            }
            Factor::Nested(from) => self.sources_of(from, block),
        }
    }

    /// A table with hidden columns is answered by a sub-query of its visible columns, to be written in its place
    /// under the same name, so the server never resolves a hidden one (ADR 0004, M3 b).
    fn table(&mut self, name: &mut Vec<Name>, alias: &mut Option<Alias>) -> Lowered<Option<Factor>> {
        let written = name.clone();
        if let [one] = written.as_slice() {
            if self.itself.as_ref().is_some_and(|itself| self.same(itself, one)) {
                return Err(Rejection::fixable(RECURSIVE));
            }
            if let Some(found) = self.ctes.iter().rposition(|cte| self.same(&cte.written, one)) {
                let With { generated, columns, rows, degree, written: _ } = &self.ctes[found];
                let (generated, rows) = (generated.clone(), *rows);
                self.seen = self.seen.max(*degree);
                let alias = alias.get_or_insert_with(|| Alias { name: one.clone(), columns: Vec::new() });
                let columns = columns.renamed(&alias.columns);
                *name = vec![generated];
                let used = alias.name.clone();
                self.source(Source { name: used, schema: None, columns, types: None, row: true });
                self.multiply(rows)?;
                return Ok(None);
            }
        }
        let default = if self.postgres() { "public" } else { "dbo" };
        let (schema, table) = match written.as_slice() {
            // pg_ names would resolve to the catalog first.
            [table] if !(self.postgres() && table.starts_with("pg_")) => (default, table.as_str()),
            [schema, table] => (schema.as_str(), table.as_str()),
            _ => return Err(unknown_table(&written)),
        };
        // The system schemas are never read, whatever the list holds.
        let lower = schema.to_ascii_lowercase();
        if lower.starts_with("pg_") || lower == "information_schema" || lower == "sys" {
            return Err(unknown_table(&written));
        }
        // Stored entries with more than one point cannot be told apart, so they are never matched.
        let stored = self
            .allowed
            .tables
            .iter()
            .filter_map(|entry| Some((entry, entry.split_once('.')?)))
            .filter(|(_, (s, t))| !t.contains('.') && self.same(s, schema) && self.same(t, table));
        let mut matches: Vec<_> = stored.collect();
        if matches.len() > 1 {
            matches.retain(|(_, (s, t))| *s == schema && *t == table);
        }
        let [(entry, (stored_schema, stored_table))] = matches.as_slice() else {
            return Err(unknown_table(&written));
        };
        let allowed: &'a AllowedObjects = self.allowed;
        let offered = allowed.columns.as_ref().and_then(|all| all.get(*entry));
        // Every column the table has, and those of them this workspace offers.
        let all = allowed.catalog.get(*entry).or(offered).cloned().unwrap_or_default();
        let visible: Vec<Name> = all.iter().filter(|c| offered.is_some_and(|o| o.contains(c))).cloned().collect();
        let cut = visible.len() < all.len();
        if cut && visible.is_empty() {
            return Err(Rejection::fixable(format!(
                "Every column of {table} is marked \"Do not use\" or is not in this workspace, so it cannot be read."
            )));
        }
        let renames = alias.as_ref().is_some_and(|alias| !alias.columns.is_empty());
        let names = if cut { visible.clone() } else { offered.cloned().unwrap_or_default() };
        let width = names.len() as u64;
        let types = allowed.types.get(*entry);
        let families = names.iter().map(|name| types.and_then(|t| t.get(name)).and_then(|t| family_of(t))).collect();
        let mut columns = Columns { names, families, complete: true, width, shifted: false, many: true };
        let mut types = types;
        match alias {
            // The sub-query gives exactly the visible columns, so a renaming list lines up with them.
            Some(alias) if renames && cut => (columns, types) = (columns.renamed(&alias.columns), None),
            // Stored columns may skip unreadable ones, so a renaming list cannot be lined up with them.
            Some(alias) if renames => {
                let names = alias.columns.clone();
                columns = Columns { names, families: Vec::new(), complete: false, width, shifted: false, many: true };
                types = None;
            }
            _ => {}
        }
        *name = vec![stored_schema.to_string(), stored_table.to_string()];
        if !self.read.iter().any(|t| t.schema == *stored_schema && t.name == *stored_table) {
            let listed = || self.allowed.columns.as_ref().and_then(|all| all.get(*entry));
            // Without any column list the run compares with none, and so refuses a table that has columns.
            let names = allowed.catalog.get(*entry).or_else(listed).cloned().unwrap_or_default();
            let typed = |name: Name| {
                let stored = allowed.types.get(*entry).and_then(|types| types.get(&name)).cloned();
                (name, stored.unwrap_or_default())
            };
            let columns = names.into_iter().map(typed).collect();
            self.read.push(ReadTable { schema: stored_schema.to_string(), name: stored_table.to_string(), columns });
        }
        let source = alias.as_ref().map_or_else(|| table.to_string(), |a| a.name.clone());
        if !cut {
            let schema = alias.is_none().then(|| schema.to_string());
            self.source(Source { name: source, schema, columns, types, row: true });
            return Ok(None);
        }
        self.cut.push((stored_schema.to_string(), stored_table.to_string()));
        self.hidden.extend(all.into_iter().filter(|column| !visible.contains(column)));
        self.source(Source { name: source.clone(), schema: None, columns, types, row: true });
        let renaming = alias.take().map(|alias| alias.columns).unwrap_or_default();
        Ok(Some(only(std::mem::take(name), visible, Alias { name: source, columns: renaming })))
    }

    /// A name the server could only take for a hidden column: refused here, so that it is never written.
    fn not_hidden(&self, parts: &[Name]) -> Lowered<()> {
        let Some(last) = parts.last() else { return Ok(()) };
        if !self.hidden.iter().any(|hidden| self.same(hidden, last)) {
            return Ok(());
        }
        let meant = |source: &&Source<'a>| match parts {
            [_] => true,
            [name, _] => self.same(&source.name, name),
            [schema, name, _] => {
                source.schema.as_ref().is_some_and(|own| self.same(own, schema)) && self.same(&source.name, name)
            }
            _ => false,
        };
        let mut sources = self.sources.iter().filter(meant);
        if sources.any(|source| source.columns.names.iter().any(|name| self.same(name, last))) {
            return Ok(());
        }
        Err(unknown_column(parts))
    }

    /// The sub-query in place of a table with hidden columns has only its alias, so schema.table names nothing.
    fn no_schema_name(&self, table: &[Name]) -> Lowered<()> {
        let [schema, name] = table else { return Ok(()) };
        if self.cut.iter().any(|(s, t)| self.same(s, schema) && self.same(t, name)) {
            return Err(Rejection::fixable(format!(
                "{schema}.{name} has columns marked \"Do not use\", so it cannot be named with its schema here. Use an \
                 alias: FROM {schema}.{name} AS x, then x.column."
            )));
        }
        Ok(())
    }

    /// PostgreSQL reads `alias.name` as `name(alias)` when there is no such column, which would call any function. So
    /// every source the name can mean must have that column.
    ///
    /// PostgreSQL also reads a name written alone as the whole row of that source, when no column in view has it. Its
    /// text holds every column, so it is not one value: any name that means a source is refused, in every position,
    /// also where the server would find a column first.
    fn column(&mut self, parts: &[Name]) -> Lowered<()> {
        self.whole_values_row(parts)?;
        if let [table @ .., _] = parts {
            self.no_schema_name(table)?;
        }
        if let [name] = parts {
            if self.postgres() && self.sources.iter().any(|source| source.row && source.name == *name) {
                return Err(Rejection::fixable(format!(
                    "{name} is the name of a table or query here, so it would be its whole row. Write the column as table.column."
                )));
            }
            return self.not_hidden(parts);
        }
        self.not_hidden(parts)?;
        if !self.postgres() {
            self.qualified.push(parts.to_vec());
            return Ok(());
        }
        let last = parts.last().cloned().unwrap_or_default();
        let mut meant = self.sources.iter().filter(|source| meant_by(source, parts));
        let Some(first) = meant.next() else { return Err(unknown_column(parts)) };
        if std::iter::once(first).chain(meant).all(|source| source.columns.names.contains(&last)) {
            Ok(())
        } else {
            Err(unknown_column(parts))
        }
    }

    fn whole_values_row(&self, parts: &[Name]) -> Lowered<()> {
        if self.postgres() && parts.iter().any(|part| part == "*VALUES*") {
            return Err(Rejection::fixable("*VALUES* is the whole row of VALUES. Name the columns."));
        }
        Ok(())
    }

    /// The catalog kinds of every column `parts` could mean to the server, and whether it could also mean something
    /// without a catalog type. PostgreSQL takes the innermost query that has the name, so all in view are asked.
    fn kinds(&self, parts: &[Name]) -> (Vec<Kind>, bool) {
        let Some(name) = parts.last() else { return (Vec::new(), true) };
        let (mut kinds, mut unknown) = (Vec::new(), false);
        for source in self.sources.iter().filter(|source| parts.len() == 1 || meant_by(source, parts)) {
            match source.type_of(name) {
                Some(catalog_type) => kinds.push(kind_of(catalog_type)),
                // A table with types has no other columns than those; anything else may have the name.
                None => {
                    unknown |= source.columns.names.contains(name) || (source.types.is_none() && !source.columns.complete);
                    unknown |= parts.len() > 1;
                }
            }
        }
        (kinds, unknown)
    }

    /// An array or JSON column, which `||` would not join as texts. Also behind `coalesce`.
    fn nested(&self, expr: &Expr) -> Option<Name> {
        match expr {
            Expr::Column(parts) if self.kinds(parts).0.contains(&Kind::Nested) => Some(parts.join(".")),
            Expr::Function(call) if call.name == "coalesce" => call.args.iter().find_map(|arg| match arg {
                Arg::Expr(expr) => self.nested(expr),
                _ => None,
            }),
            _ => None,
        }
    }

    /// PostgreSQL, a value that is a number before it is cast to one. Everything else may be a text, and a short text
    /// such as `'1e100000'` is a number of 100,001 digits. When unsure the answer is no.
    fn is_provably_number(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Number(_) | Expr::Extract(..) | Expr::Position { .. } => true,
            Expr::Column(parts) => {
                let (kinds, unknown) = self.kinds(parts);
                !unknown && !kinds.is_empty() && kinds.iter().all(|kind| *kind == Kind::Number)
            }
            Expr::Unary(UnOp::Minus | UnOp::Plus, inner) => self.is_provably_number(inner),
            Expr::Binary(left, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Power, right) => {
                self.is_provably_number(left) && self.is_provably_number(right)
            }
            Expr::Function(call) => {
                NUMBER_FUNCTIONS.contains(&call.name) && names::class(self.kind, call.name) == Some(Class::Scalar)
            }
            _ => false,
        }
    }

    /// PostgreSQL `numeric` and `decimal`: without a written size the server builds a number of any length, so the
    /// size is written in unless the value is a number already. Then the server refuses a long one itself, wherever
    /// the text came from. Returns the longest a sized one can be.
    fn exact_number(&self, to: &mut SqlType, value: &Expr) -> Lowered<Size> {
        let (SqlType::Numeric(size) | SqlType::Decimal(size)) = to else { return Ok(Size::NONE) };
        if *size == Exact::Unsized && !self.is_provably_number(value) {
            *size = Exact::Scale(MAX_PRECISION, DEFAULT_SCALE);
        }
        let fits = match *size {
            Exact::Unsized => return Ok(Size::NONE),
            Exact::Precision(precision) => precision <= MAX_PRECISION,
            Exact::Scale(precision, scale) => {
                precision <= MAX_PRECISION && u64::try_from(scale).is_ok_and(|scale| scale <= MAX_PRECISION)
            }
        };
        if !fits {
            return Err(Rejection::fixable(format!(
                "NUMERIC and DECIMAL take a precision of {MAX_PRECISION} at most, with a scale from 0 to {MAX_PRECISION}."
            )));
        }
        // The digits, a sign, a point and a leading zero.
        Ok(Size::written(MAX_PRECISION + 3))
    }

    /// SQL Server: `alias.name` or `schema.table.name`. Anything with another first part can be a property or method
    /// of a column's own type, which runs code without looking like a call.
    fn sql_server_columns(&self) -> Lowered<()> {
        for parts in &self.qualified {
            let known = match parts.as_slice() {
                [source, _] => self.all_sources.iter().any(|name| self.same(name, source)),
                [schema, table, _] => self
                    .allowed
                    .tables
                    .iter()
                    .any(|entry| entry.split_once('.').is_some_and(|(s, t)| self.same(s, schema) && self.same(t, table))),
                _ => false,
            };
            if !known {
                return Err(unknown_column(parts));
            }
        }
        Ok(())
    }

    fn text(&self, text: &str) -> Lowered<()> {
        if text.encode_utf16().count() > self.limits.max_text_length {
            return Err(Rejection::fixable(format!("A written text is limited to {} characters.", self.limits.max_text_length)));
        }
        Ok(())
    }

    /// Checks a type; a value cast to `char(n)` is padded to `n` characters.
    fn data_type(&mut self, to: SqlType) -> Lowered<Size> {
        let (length, pads) = match to {
            SqlType::Varchar(length) | SqlType::NVarchar(length) => (length, false),
            SqlType::Char(length) | SqlType::NChar(length) => (length, true),
            _ => return Ok(Size::NONE),
        };
        let Length::Sized(n) = length else {
            // Without a length `char` is 1 character on PostgreSQL and 30 in a SQL Server cast.
            return Ok(if pads { Size::written(30) } else { Size::NONE });
        };
        if n > self.limits.max_text_length as u64 {
            return Err(Rejection::fixable(format!(
                "A sized text type is limited to {} characters.",
                self.limits.max_text_length
            )));
        }
        if !pads {
            return Ok(Size::NONE);
        }
        self.padded = self.padded.saturating_add(u128::from(n));
        Ok(Size::written(n))
    }

    fn window(&mut self, window: &mut Window) -> Lowered<Size> {
        let mut most = Size::STORED;
        for expr in window.partition_by.iter_mut().chain(window.order_by.iter_mut().map(|order| &mut order.expr)) {
            let size = self.expr(expr)?;
            self.widen(size);
            most = most.or(size);
        }
        Ok(most)
    }

    fn all(&mut self, list: &mut [Expr]) -> Lowered<Size> {
        list.iter_mut().try_fold(Size::NONE, |most, expr| Ok(most.or(self.expr(expr)?)))
    }

    /// Checks an expression, and counts what it makes the server hold: every column, written value and result of a
    /// call, operator or cast, each at its full size, however deeply it is nested. A truth value is not counted; what
    /// is under it is. The uses of a sub-query's value by IN, ANY and ALL are counted in `value`.
    fn expr(&mut self, expr: &mut Expr) -> Lowered<Size> {
        let size = self.value(expr)?;
        let made = match expr {
            Expr::Column(_)
            | Expr::Number(_)
            | Expr::Str { .. }
            | Expr::Typed(..)
            | Expr::Interval(..)
            | Expr::Subquery(_)
            | Expr::Cast { .. }
            | Expr::Convert { .. }
            | Expr::Function(_)
            | Expr::Substring { .. }
            | Expr::Trim { .. }
            | Expr::Overlay { .. }
            | Expr::AtTimeZone(..)
            | Expr::Unary(UnOp::Minus | UnOp::Plus | UnOp::BitNot, _) => true,
            Expr::Binary(_, op, _) => match op {
                BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Div
                | BinOp::Mod
                | BinOp::Power
                | BinOp::Concat
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor => true,
                BinOp::Gt
                | BinOp::Lt
                | BinOp::GtEq
                | BinOp::LtEq
                | BinOp::Eq
                | BinOp::NotEq
                | BinOp::And
                | BinOp::Or
                | BinOp::Match
                | BinOp::IMatch
                | BinOp::NotMatch
                | BinOp::NotIMatch => false,
            },
            // CASE gives one of its branches, which is counted where it is made.
            Expr::Case { .. }
            | Expr::Unary(UnOp::Not, _)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::Is(..)
            | Expr::Distinct { .. }
            | Expr::Between { .. }
            | Expr::InList { .. }
            | Expr::InQuery { .. }
            | Expr::Like { .. }
            | Expr::Quantified { .. }
            | Expr::Exists { .. }
            | Expr::Extract(..)
            | Expr::Position { .. }
            | Expr::Rollup(_)
            | Expr::Cube(_)
            | Expr::GroupingSets(_) => false,
        };
        if made {
            self.hold(size);
        }
        Ok(size)
    }

    /// Checks an operand that the server writes `times` times: everything it holds counts that often.
    fn copied(&mut self, operand: &mut Expr, times: u64) -> Lowered<Size> {
        let (held, statement) = (self.held, self.statement_held);
        let size = self.expr(operand)?;
        let more = times.saturating_sub(1);
        let again = |now: Size, before: Size| Size {
            k: now.k.saturating_add(now.k.saturating_sub(before.k).saturating_mul(more)),
            c: now.c.saturating_add(now.c.saturating_sub(before.c).saturating_mul(more)),
            d: now.d,
        };
        (self.held, self.statement_held) = (again(self.held, held), again(self.statement_held, statement));
        Ok(size)
    }

    /// Checks an expression and everything under it; returns how big its value, or anything built on the way, can be.
    fn value(&mut self, expr: &mut Expr) -> Lowered<Size> {
        let size = match expr {
            Expr::Column(parts) => {
                self.column(parts)?;
                Size::STORED
            }
            Expr::Number(number) => Size::written(number_length(number)),
            Expr::Bool(_) => Size::written(5),
            Expr::Null => Size::NONE,
            Expr::Str { value, .. } => {
                self.text(value)?;
                Size::written(written_length(value))
            }
            // Only dates, times and intervals are left as typed texts.
            Expr::Typed(to, value) => {
                let padded = self.data_type(*to)?;
                self.text(value)?;
                padded.or(Size::written(written_length(value)))
            }
            Expr::Interval(value, _) => {
                self.text(value)?;
                Size::written(length(value))
            }
            Expr::Binary(left, op, right) => {
                let (left_size, right_size) = (self.expr(left)?, self.expr(right)?);
                // PostgreSQL appends to an array and joins JSON with ||, which writes the earlier text again, escaped.
                // With both sides cast to text it only ever joins texts.
                if self.postgres() && *op == BinOp::Concat {
                    for (side, size) in [(&mut *left, left_size), (&mut *right, right_size)] {
                        if let Some(column) = self.nested(side) {
                            return Err(Rejection::fixable(format!(
                                "{column} is an array or JSON column, and || only joins texts here. Use concat(...) to \
                                 join its text."
                            )));
                        }
                        // The text the server makes of the value is one more.
                        if as_text(side) {
                            self.hold(size);
                        }
                    }
                }
                // In SQL Server + also joins text: a written number beside it says which.
                let joins = match op {
                    BinOp::Concat => true,
                    BinOp::Add => !self.postgres() && !is_number(left) && !is_number(right),
                    _ => false,
                };
                match op {
                    _ if joins => self.grown(left_size.and(right_size))?,
                    BinOp::Power if self.postgres() => power(left_size, right)?,
                    // SQL Server's numbers are bounded by their types.
                    BinOp::Mul | BinOp::Div if self.postgres() => left_size.product(right_size),
                    _ => left_size.or(right_size),
                }
            }
            Expr::Unary(_, inner) | Expr::Is(inner, _) | Expr::Extract(_, inner) => self.expr(inner)?,
            Expr::Distinct { left, right, .. } => self.expr(left)?.or(self.expr(right)?),
            Expr::Between { expr, low, high, .. } => {
                // PostgreSQL writes `x >= low AND x <= high`.
                let tested = self.copied(expr, 2)?;
                tested.or(self.expr(low)?).or(self.expr(high)?)
            }
            Expr::InList { expr, list, .. } => {
                // One copy for each item that is not a written value, and one for the written ones together.
                let others = list.iter().filter(|item| !written_value(item)).count();
                let times = others + usize::from(others < list.len());
                self.copied(expr, times as u64)?.or(self.all(list)?)
            }
            Expr::InQuery { expr, query, .. } => {
                let most = self.expr(expr)?;
                let given = self.subquery(query)?;
                self.fence_set_operation(query);
                self.hold(Size::STORED);
                against(expr, given)?;
                most
            }
            Expr::Like { expr, pattern, escape, .. } => {
                if let Some(escape) = escape {
                    self.text(escape)?;
                }
                self.expr(expr)?.or(self.expr(pattern)?)
            }
            Expr::Quantified { left, query, .. } => {
                let most = self.expr(left)?;
                let given = self.subquery(query)?;
                self.fence_set_operation(query);
                self.hold(Size::STORED);
                against(left, given)?;
                most
            }
            // What the inner query builds is composed when it is read.
            Expr::Exists { query, .. } | Expr::Subquery(query) => {
                self.subquery(query)?;
                Size::STORED
            }
            Expr::Case { operand, branches, otherwise } => {
                let mut most = Size::NONE;
                // SQL Server writes `CASE x WHEN a` as `CASE WHEN x = a` for every branch.
                if let Some(operand) = operand {
                    let times = self.case_copies(operand, branches.len());
                    most = self.copied(operand, times)?;
                }
                if let Some(expr) = otherwise {
                    most = most.or(self.expr(expr)?);
                }
                for (condition, result) in branches {
                    most = most.or(self.expr(condition)?).or(self.expr(result)?);
                }
                most
            }
            Expr::Cast { expr, to, .. } | Expr::Convert { expr, to, .. } => {
                let padded = self.data_type(*to)?;
                let inner = self.expr(expr)?;
                let digits = if self.postgres() { self.exact_number(to, expr)? } else { Size::NONE };
                padded.or(inner).or(digits)
            }
            Expr::Function(call) => self.call(call)?,
            Expr::Substring { expr, from, count } => {
                let mut most = self.expr(expr)?;
                for part in from.iter_mut().chain(count.iter_mut()) {
                    most = most.or(self.expr(part)?);
                }
                most
            }
            Expr::Trim { what, expr, characters, .. } => {
                let mut most = self.expr(expr)?.or(self.all(characters)?);
                if let Some(what) = what {
                    most = most.or(self.expr(what)?);
                }
                most
            }
            Expr::Position { needle, hay } => self.expr(needle)?.or(self.expr(hay)?),
            Expr::Overlay { expr, what, from, count } => {
                let (text, with) = (self.expr(expr)?, self.expr(what)?);
                let mut inside = text.or(with).or(self.expr(from)?);
                if let Some(count) = count {
                    inside = inside.or(self.expr(count)?);
                }
                inside.or(self.grown(text.and(with))?)
            }
            Expr::AtTimeZone(time, zone) => self.expr(time)?.or(self.expr(zone)?),
            Expr::Rollup(sets) | Expr::Cube(sets) | Expr::GroupingSets(sets) => {
                let mut most = Size::NONE;
                for expr in sets.iter_mut().flatten() {
                    let size = self.expr(expr)?;
                    self.widen(size);
                    most = most.or(size);
                }
                most
            }
        };
        if self.postgres() {
            self.type_texts(expr)?;
        }
        Ok(size)
    }

    /// PostgreSQL: what is known of the type of a value whose parts are checked and in view.
    fn family(&self, expr: &Expr) -> Option<Family> {
        match expr {
            Expr::Column(parts) => self.column_family(parts),
            Expr::Number(number) => Some(match number.parse::<i64>() {
                Ok(value) if i32::try_from(value).is_ok() => Family::Integer,
                Ok(_) => Family::BigInt,
                Err(_) => Family::Numeric,
            }),
            Expr::Bool(_) | Expr::Is(..) | Expr::Distinct { .. } | Expr::Between { .. } | Expr::InList { .. } => {
                Some(Family::Boolean)
            }
            Expr::InQuery { .. } | Expr::Like { .. } | Expr::Quantified { .. } | Expr::Exists { .. } => Some(Family::Boolean),
            Expr::Typed(to, _) | Expr::Cast { to, .. } | Expr::Convert { to, .. } => family_of_type(*to),
            Expr::Interval(..) => Some(Family::Interval),
            Expr::Extract(..) => Some(Family::Numeric),
            Expr::Position { .. } => Some(Family::Integer),
            Expr::Unary(UnOp::Not, _) => Some(Family::Boolean),
            Expr::Unary(_, inner) => self.family(inner),
            Expr::Binary(left, op, right) => match op {
                BinOp::Concat => Some(Family::Text),
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Power => {
                    let (left, right) = (self.family(left)?, self.family(right)?);
                    match (left, right) {
                        _ if left.number() && right.number() => merged(left, right),
                        (Family::Date | Family::Timestamp, Family::Interval) => Some(Family::Timestamp),
                        (Family::Interval, Family::Date | Family::Timestamp) if *op == BinOp::Add => Some(Family::Timestamp),
                        (Family::TimestampTz, Family::Interval) => Some(Family::TimestampTz),
                        _ => None,
                    }
                }
                _ => Some(Family::Boolean),
            },
            Expr::Case { branches, otherwise, .. } => {
                self.shared(branches.iter().map(|(_, result)| result).chain(otherwise.as_deref()))
            }
            Expr::Function(call) => self.call_family(call),
            Expr::Substring { .. } | Expr::Trim { .. } | Expr::Overlay { .. } => Some(Family::Text),
            _ => None,
        }
    }

    /// The family of values of which the server gives one. A written text and NULL take what the others are.
    fn shared<'e>(&self, values: impl Iterator<Item = &'e Expr>) -> Option<Family> {
        let mut shared = None;
        let mut texts = false;
        for value in values {
            match value {
                Expr::Null => {}
                Expr::Str { .. } => texts = true,
                other => {
                    let family = self.family(other)?;
                    if shared.is_some_and(|before| before != family) {
                        return None;
                    }
                    shared = Some(family);
                }
            }
        }
        shared.or(texts.then_some(Family::Text))
    }

    fn call_family(&self, call: &Call) -> Option<Family> {
        let args: Vec<&Expr> = call
            .args
            .iter()
            .filter_map(|arg| match arg {
                Arg::Expr(expr) | Arg::Named(_, expr) => Some(expr),
                Arg::Star | Arg::Part(_) => None,
            })
            .collect();
        let first = || args.first().and_then(|expr| self.family(expr));
        match call.name {
            "coalesce" | "greatest" | "least" => self.shared(args.iter().copied()),
            "nullif" | "first_value" | "last_value" | "nth_value" | "min" | "max" => first(),
            // The value and the default may be of two types.
            "lag" | "lead" => self.shared(args.first().into_iter().chain(args.get(2)).copied()),
            "date_trunc" => match args.get(1).and_then(|expr| self.family(expr))? {
                Family::Timestamp => Some(Family::Timestamp),
                Family::TimestampTz | Family::Date => Some(Family::TimestampTz),
                Family::Interval => Some(Family::Interval),
                _ => None,
            },
            "now" | "current_timestamp" => Some(Family::TimestampTz),
            "current_date" => Some(Family::Date),
            "localtimestamp" => Some(Family::Timestamp),
            "localtime" => Some(Family::Time),
            "count" | "row_number" | "rank" | "dense_rank" => Some(Family::BigInt),
            "ntile" | "length" | "char_length" | "character_length" | "octet_length" | "strpos" | "ascii" => {
                Some(Family::Integer)
            }
            "sum" | "avg" | "abs" | "round" | "ceil" | "ceiling" | "floor" | "trunc" => first().filter(|f| f.number()),
            "lower" | "upper" | "concat" | "concat_ws" | "replace" | "left" | "right" | "btrim" | "substr" | "to_char" => {
                Some(Family::Text)
            }
            "generate_series" => self.series_family_of(&args),
            _ => None,
        }
    }

    /// As `kinds`: every source the name can mean has to agree.
    fn column_family(&self, parts: &[Name]) -> Option<Family> {
        let name = parts.last()?;
        let mut found: Option<Family> = None;
        for source in self.sources.iter().filter(|source| parts.len() == 1 || meant_by(source, parts)) {
            let family = match source.type_of(name) {
                Some(catalog_type) => family_of(catalog_type)?,
                None => {
                    let columns = &source.columns;
                    let mut at = columns.names.iter().enumerate().filter(|(_, n)| *n == name).map(|(at, _)| at).peekable();
                    if at.peek().is_none() {
                        if source.types.is_none() && !columns.complete {
                            return None;
                        }
                        continue;
                    }
                    let mut family = None;
                    for at in at {
                        let this = columns.family_at(at)?;
                        if family.is_some_and(|before| before != this) {
                            return None;
                        }
                        family = Some(this);
                    }
                    family?
                }
            };
            if found.is_some_and(|before| before != family) {
                return None;
            }
            found = Some(family);
        }
        found
    }

    /// Texts compared with a value: they take its type. The tested side says which, when it is not a text itself.
    /// `ordering` is `<`, `>` and BETWEEN, which a text of a type of the database's own would answer differently.
    /// `list` is IN with a written list, where the server picks one type for the values that hold no column.
    fn compare<'e>(&self, tested: &'e mut Expr, mut others: Vec<&'e mut Expr>, ordering: bool, list: bool) -> Lowered<()> {
        if !is_str(tested) && !others.iter().any(|other| is_str(other)) {
            return Ok(());
        }
        let mut all: Vec<&mut Expr> = vec![tested];
        all.append(&mut others);
        let families: Vec<Option<Family>> = all.iter().map(|expr| if is_str(expr) { None } else { self.family(expr) }).collect();
        if families.contains(&Some(Family::Nested)) {
            return Err(nested_refusal());
        }
        if families.contains(&Some(Family::Citext)) {
            return Err(citext_refusal());
        }
        if families.contains(&Some(Family::Named)) {
            let digits = all.iter().any(|expr| {
                matches!(&**expr, Expr::Str { value, .. }
                    if value.trim_start().starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.')))
            });
            if ordering || digits {
                return Err(named_refusal());
            }
            for (expr, family) in all.into_iter().zip(families) {
                if family == Some(Family::Named) {
                    give(expr, SqlType::Text);
                }
            }
            return Ok(());
        }
        // The first is the tested value. A value of no known type gives the texts none; a tested text takes the type
        // of the others only when they have one between them. In a list they take none when the values beside them,
        // the tested one too, have two types or one of them has none known: `d IN (now(), '..')` reads the text as
        // now() is typed, not as `d` is (re-check 3298, R-5).
        let typed = || all.iter().map(|expr| &**expr).filter(|expr| !is_str(expr) && **expr != Expr::Null);
        if list && typed().next().is_some() && self.shared(typed()).is_none() {
            return Ok(());
        }
        let lead = match all.split_first() {
            Some((tested, others)) if is_str(tested) => self.shared(others.iter().map(|expr| &**expr)),
            _ => families.first().copied().flatten(),
        };
        for expr in all {
            against(expr, lead)?;
        }
        Ok(())
    }

    /// Texts among values of which the server gives one (CASE, coalesce, greatest, VALUES): they take the type of the
    /// others. Returns the family of the value given.
    fn choose(&self, values: &mut [&mut Expr]) -> Lowered<Option<Family>> {
        let shared = self.shared(values.iter().map(|value| &**value));
        if values.iter().any(|value| is_str(value)) {
            for value in values.iter().filter(|value| !is_str(value)) {
                match self.family(value) {
                    Some(Family::Nested) => return Err(nested_refusal()),
                    Some(Family::Named) => return Err(named_refusal()),
                    _ => {}
                }
            }
            for value in values.iter_mut() {
                against(value, shared)?;
            }
        }
        Ok(shared)
    }

    /// PostgreSQL: the written texts directly under `expr` take a type from what stands beside them.
    fn type_texts(&self, expr: &mut Expr) -> Lowered<()> {
        match expr {
            Expr::Binary(left, op, right) if op.compares() => {
                let ordering = !matches!(op, BinOp::Eq | BinOp::NotEq);
                self.compare(left, vec![&mut **right], ordering, false)
            }
            Expr::Binary(left, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Power, right) => {
                self.arithmetic(left, right)
            }
            Expr::Unary(UnOp::Minus | UnOp::Plus, inner) if is_str(inner) => Err(untyped_refusal()),
            Expr::Distinct { left, right, .. } => self.compare(left, vec![&mut **right], false, false),
            Expr::Between { expr, low, high, .. } => self.compare(expr, vec![&mut **low, &mut **high], true, false),
            Expr::InList { expr, list, .. } => self.compare(expr, list.iter_mut().collect(), false, true),
            Expr::Case { operand, branches, otherwise } => {
                let (mut whens, mut results): (Vec<&mut Expr>, Vec<&mut Expr>) =
                    branches.iter_mut().map(|(when, then)| (when, then)).unzip();
                if let Some(operand) = operand {
                    self.compare(operand, std::mem::take(&mut whens), false, false)?;
                }
                results.extend(otherwise.as_deref_mut());
                self.choose(&mut results).map(|_| ())
            }
            Expr::Function(call) => self.call_texts(call),
            _ => Ok(()),
        }
    }

    /// A written number beside a number takes its type. Beside anything else it stays a text, which the server refuses;
    /// beside a bare NULL it could mean another operator than the one written, so it is refused here.
    fn arithmetic(&self, left: &mut Expr, right: &mut Expr) -> Lowered<()> {
        let (text, other) = match (is_str(left), is_str(right)) {
            (true, false) => (left, right),
            (false, true) => (right, left),
            _ => return Ok(()),
        };
        if *other == Expr::Null {
            return Err(untyped_refusal());
        }
        match self.family(other) {
            Some(family) if family.number() => against(text, Some(family)),
            _ => Ok(()),
        }
    }

    fn call_texts(&self, call: &mut Call) -> Lowered<()> {
        let name = call.name;
        let mut args: Vec<&mut Expr> = call
            .args
            .iter_mut()
            .filter_map(|arg| match arg {
                Arg::Expr(expr) | Arg::Named(_, expr) => Some(expr),
                Arg::Star | Arg::Part(_) => None,
            })
            .collect();
        match (name, args.as_mut_slice()) {
            ("coalesce" | "greatest" | "least", _) => self.choose(&mut args).map(|_| ()),
            ("nullif", [first, second]) => {
                // It gives a value, so a type of the database's own is refused before the comparison could cast it.
                self.choose(&mut [&mut **first, &mut **second])?;
                self.compare(first, vec![&mut **second], false, false)
            }
            ("lag" | "lead", [value, _, default]) => self.choose(&mut [&mut **value, &mut **default]).map(|_| ()),
            ("date_trunc", [_, value, ..]) => against(value, Some(Family::TimestampTz)),
            ("age", [first, second]) => {
                let other = if is_str(first) { &**second } else { &**first };
                let to = match self.family(other) {
                    Some(Family::Timestamp) => Family::Timestamp,
                    _ => Family::TimestampTz,
                };
                against(first, Some(to))?;
                against(second, Some(to))
            }
            ("date_bin", [stride, value, origin]) => {
                let other = if is_str(value) { &**origin } else { &**value };
                let to = match self.family(other) {
                    Some(Family::Timestamp) => Family::Timestamp,
                    _ => Family::TimestampTz,
                };
                against(stride, Some(Family::Interval))?;
                against(value, Some(to))?;
                against(origin, Some(to))
            }
            _ => Ok(()),
        }
    }

    /// The type of the values of a series: dates give timestamps with a time zone.
    fn series_family_of(&self, args: &[&Expr]) -> Option<Family> {
        let bounds = args.get(..2)?;
        match self.shared(bounds.iter().copied())? {
            Family::Date | Family::TimestampTz => Some(Family::TimestampTz),
            Family::Text if args.len() == 3 => Some(Family::TimestampTz),
            Family::Text => None,
            other => Some(other),
        }
    }

    fn series_family(&self, args: &[Expr]) -> Option<Family> {
        self.series_family_of(&args.iter().collect::<Vec<_>>())
    }

    /// Written dates of a series take their type, after the series has been counted. A written step never gets this
    /// far: the count needs it as an INTERVAL.
    fn series_texts(&self, args: &mut [Expr]) {
        let Some(to) = self.series_family(args).and_then(Family::cast) else { return };
        for bound in args.iter_mut().take(2).filter(|bound| is_str(bound)) {
            give(bound, to);
        }
    }

    /// Counts one step that builds text and checks what it can build.
    fn grown(&mut self, size: Size) -> Lowered<Size> {
        self.string_calls += 1;
        if self.string_calls > GuardLimits::MAX_STRING_CALLS {
            return Err(Rejection::fixable(format!(
                "A query may join or replace text {} times at most.",
                GuardLimits::MAX_STRING_CALLS
            )));
        }
        self.fits(size)?;
        self.all_growth = self.all_growth.saturating_add(size.k);
        if self.all_growth > GuardLimits::MAX_GROWTH_OF_ALL_CALLS {
            return Err(Rejection::fixable(format!(
                "All joined and replaced texts together could be more than {} times longer than a value. Join fewer columns.",
                GuardLimits::MAX_GROWTH_OF_ALL_CALLS
            )));
        }
        Ok(size)
    }

    fn call(&mut self, call: &mut Call) -> Lowered<Size> {
        let Call { name, args, order_by, within_group, filter, over, .. } = call;
        let name = *name;
        let mut sizes = Vec::with_capacity(args.len());
        let count = args.len();
        for (at, arg) in args.iter_mut().enumerate() {
            sizes.push(match arg {
                Arg::Expr(expr) | Arg::Named(_, expr) => {
                    // SQL Server writes these as CASE: COALESCE every value but the last twice, NULLIF its first
                    // twice, CHOOSE its index once for each value.
                    let written = match (name, at) {
                        ("coalesce", at) if at + 1 < count => 2,
                        ("nullif", 0) => 2,
                        ("choose", 0) => count - 1,
                        _ => 1,
                    };
                    let times = self.case_copies(expr, written);
                    self.copied(expr, times)?
                }
                Arg::Star | Arg::Part(_) => Size::NONE,
            });
        }
        // The largest thing built anywhere inside the call.
        let mut inside = sizes.iter().fold(Size::NONE, |most, size| most.or(*size));
        for order in order_by.iter_mut().chain(within_group.iter_mut()) {
            inside = inside.or(self.expr(&mut order.expr)?);
        }
        if let Some(filter) = filter {
            inside = inside.or(self.expr(filter)?);
        }
        if let Some(Over::Spec(window)) = over.as_deref_mut() {
            inside = inside.or(self.window(window)?);
        }
        // Plain values only: `None` when a part is `*`, a date part or a named argument.
        let values: Option<Vec<&Expr>> = args
            .iter()
            .map(|arg| match arg {
                Arg::Expr(expr) => Some(expr),
                Arg::Star | Arg::Named(..) | Arg::Part(_) => None,
            })
            .collect();
        let shape = || Rejection::fixable(format!("{} cannot be used with these arguments.", name.to_ascii_uppercase()));
        let Some(class) = names::class(self.kind, name) else {
            return Err(Rejection::fixable(format!("Function {name} is not allowed.")));
        };
        // An array of fractions gives one copy of the value for each.
        if matches!(name, "percentile_disc" | "percentile_cont") && !matches!(values.as_deref(), Some([Expr::Number(_)])) {
            return Err(Rejection::fixable(format!("{name} needs its fraction as a written number, such as 0.5.")));
        }
        let own = match class {
            Class::Scalar => self.number(name, values, &sizes)?,
            Class::NotLonger => Size::NONE,
            Class::Joined => {
                let values = values.ok_or_else(shape)?;
                let joined = |parts: &[Size]| parts.iter().fold(Size::NONE, |sum, part| sum.and(*part));
                let size = match (name, values.len()) {
                    ("concat", _) => joined(&sizes),
                    // The separator is written between every pair of parts.
                    ("concat_ws", 2..) => joined(&sizes[1..]).and(sizes[0].times(sizes.len() as u64 - 2)),
                    ("stuff", 4) => sizes[0].and(sizes[3]),
                    ("overlay", 3 | 4) => sizes[0].and(sizes[1]),
                    _ => return Err(shape()),
                };
                self.grown(size)?
            }
            Class::Replaced => {
                let values = values.ok_or_else(shape)?;
                let [_, Expr::Str { value: find, .. }, Expr::Str { value: with, .. }] = values.as_slice() else {
                    return Err(Rejection::fixable(
                        "REPLACE needs the text to find and the new text as written texts, such as 'Ltd'.",
                    ));
                };
                // The shortest way to count what is found, the longest way to count what is written. SQL Server's
                // collations can match less than what is written ('ss' finds one 'ß'), so a match is one character.
                let found = if self.postgres() { (find.chars().count() as u64).max(1) } else { 1 };
                let factor = length(with).div_ceil(found).max(1);
                self.grown(sizes[0].times(factor))?
            }
            Class::Formatted => match values.ok_or_else(shape)?.get(1) {
                Some(Expr::Str { value, .. }) if length(value) <= MAX_FORMAT => Size::written(10 * length(value)),
                _ => {
                    return Err(Rejection::fixable(format!(
                        "{} needs its format as a written text of {MAX_FORMAT} characters at most.",
                        name.to_ascii_uppercase()
                    )));
                }
            },
            Class::Sized => {
                let width = match values.ok_or_else(shape)?.get(1) {
                    None => Some(10),
                    Some(width) => whole(width),
                };
                match width {
                    Some(width) if width <= self.limits.max_text_length as i128 => Size::written(width.max(0) as u64),
                    _ => {
                        return Err(Rejection::fixable(format!("STR is limited to {} characters.", self.limits.max_text_length)));
                    }
                }
            }
            Class::Collected => {
                if values.ok_or_else(shape)?.len() != 2 {
                    return Err(shape());
                }
                // The result of `nvarchar(4000)` input is `nvarchar(4000)`.
                self.grown(Size::written(4_000))?
            }
            Class::Rows => {
                if !self.postgres() {
                    return Err(Rejection::fixable("GENERATE_SERIES is only allowed after FROM."));
                }
                let values: Vec<Expr> = values.ok_or_else(|| self.series_refusal())?.into_iter().cloned().collect();
                self.series(&values)?;
                let mut series: Vec<Expr> = values;
                self.series_texts(&mut series);
                for (arg, typed) in args.iter_mut().zip(series) {
                    *arg = Arg::Expr(typed);
                }
                Size::NONE
            }
        };
        Ok(inside.or(own))
    }

    /// A function that gives a number, a date or a truth value. On PostgreSQL a `numeric` can be very long, so the
    /// ones that can make it long are bounded here.
    fn number(&self, name: &str, values: Option<Vec<&Expr>>, sizes: &[Size]) -> Lowered<Size> {
        let written = || values.as_deref().ok_or_else(exponent_refusal);
        Ok(match name {
            // Both servers: the exponent is a small written number.
            "power" => match (written()?, sizes) {
                ([_, exponent], [base, _]) => power(*base, exponent)?,
                _ => return Err(exponent_refusal()),
            },
            "exp" => match written()? {
                [argument] => power(Size::NONE, argument)?,
                _ => return Err(exponent_refusal()),
            },
            "round" | "trunc" if self.postgres() && sizes.len() == 2 => match values.as_deref().and_then(|all| whole(all[1])) {
                Some(places) if places.unsigned_abs() <= MAX_PLACES => Size::STORED,
                _ => {
                    return Err(Rejection::fixable(format!(
                        "{} needs its places as a written whole number from -{MAX_PLACES} to {MAX_PLACES}.",
                        name.to_ascii_uppercase()
                    )));
                }
            },
            "div" if sizes.len() == 2 => sizes[0].product(sizes[1]),
            // Squares of the values.
            "variance" | "var_pop" | "var_samp" if sizes.len() == 1 => sizes[0].product(sizes[0]).or(Size::STORED),
            _ => Size::STORED,
        })
    }

    fn multiply(&mut self, count: u128) -> Lowered<()> {
        let max = u128::try_from(self.limits.max_series_length).unwrap_or(0);
        self.rows = self.rows.saturating_mul(count.max(1)).min(max + 1);
        if self.rows > max { Err(self.series_refusal()) } else { Ok(()) }
    }

    fn series_refusal(&self) -> Rejection {
        let how = if self.postgres() {
            "write its limits as whole numbers, or as dates like '2026-01-31' (or current_date) with an interval step such as '1 month'"
        } else {
            "use whole numbers written in the query"
        };
        Rejection::fixable(format!(
            "generate_series is limited to {} values, counting every time it is used: {how}.",
            self.limits.max_series_length
        ))
    }

    /// A series in FROM is written to the server's temporary files before the first row, so the statement timeout
    /// alone is not enough: its size must be known here. All series in one query count together.
    fn series(&mut self, values: &[Expr]) -> Lowered<()> {
        match self.count(values) {
            Some(count) => self.multiply(count),
            None => Err(self.series_refusal()),
        }
    }

    fn count(&self, values: &[Expr]) -> Option<u128> {
        if !(2..=3).contains(&values.len()) {
            return None;
        }
        if self.postgres()
            && values.len() == 3
            && let Some((months, seconds)) = span(&values[2])
        {
            let (from, to) = (when(&values[0])?, when(&values[1])?);
            // A month counts as 28 days, the shortest.
            let step = i128::from(months) * 28 * 86_400 + i128::from(seconds);
            let length = i128::from((to - from).num_seconds()).unsigned_abs();
            return Some(length / step.unsigned_abs().max(1) + 1);
        }
        let numbers = values.iter().map(whole).collect::<Option<Vec<_>>>()?;
        let step = numbers.get(2).copied().unwrap_or(1);
        if step == 0 {
            return None;
        }
        Some((numbers[1] - numbers[0]).unsigned_abs() / step.unsigned_abs() + 1)
    }
}

/// PostgreSQL, the fence of a sub-query in FROM and of a WITH query. The server puts such a query inside the one
/// that reads it, and then writes a computed column again at every use. Only plain columns are not computed; what
/// cannot be told apart here (a set operation, VALUES, a merged column of a join, no FROM) counts as computed.
fn computed(query: &Query) -> bool {
    match &query.body {
        Body::Select(select) => {
            let Select { distinct: _, top: _, items, from, filter: _, group_by: _, having: _, windows: _ } = &**select;
            from.is_empty()
                || from.iter().any(merges_columns)
                || !items.iter().all(|item| match item {
                    Item::Star | Item::QualifiedStar(_) => true,
                    Item::Expr { expr, alias: _ } => matches!(expr, Expr::Column(_)),
                })
        }
        Body::Nested(query) => computed(query),
        Body::Set { .. } | Body::Values(_) => true,
    }
}

/// Whether the rows come from UNION, EXCEPT or INTERSECT, also inside brackets.
fn set_operation(query: &Query) -> bool {
    match &query.body {
        Body::Set { .. } => true,
        Body::Nested(query) => set_operation(query),
        Body::Select(_) | Body::Values(_) => false,
    }
}

/// Whether the query already ends in a row limit or OFFSET, also inside brackets that add only an order: the server
/// does not put such a query inside the one that reads it, and takes no second OFFSET. LIMIT NULL and OFFSET NULL
/// bound nothing (re-check 3298, R-7).
fn bounded(query: &Query) -> bool {
    let Query { with: _, body, order_by: _, limit, offset, fetch } = query;
    let set = |bound: &Option<Box<Expr>>| bound.as_deref().is_some_and(|bound| *bound != Expr::Null);
    set(limit) || set(offset) || fetch.is_some() || matches!(body, Body::Nested(inner) if bounded(inner))
}

/// The sources a qualified column name can mean.
fn meant_by(source: &Source<'_>, parts: &[Name]) -> bool {
    match parts {
        [name, _] => source.name == *name,
        [schema, name, _] => source.schema.as_ref() == Some(schema) && source.name == *name,
        _ => false,
    }
}

/// The operand of `||`, cast to text unless it is one already. Says whether it was.
fn as_text(side: &mut Box<Expr>) -> bool {
    // A written text is printed as a text already.
    if !matches!(**side, Expr::Str { .. } | Expr::Cast { to: SqlType::Text, .. } | Expr::Binary(_, BinOp::Concat, _)) {
        let value = std::mem::replace(&mut **side, Expr::Null);
        **side = Expr::Cast { try_: false, expr: Box::new(value), to: SqlType::Text };
        return true;
    }
    false
}

fn untyped_refusal() -> Rejection {
    Rejection::fixable("Write the value as a number or as a typed literal, such as 5 or DATE '2024-01-31'.")
}

/// A written text read as the type of `family`; any other value is left as it is.
fn against(expr: &mut Expr, family: Option<Family>) -> Lowered<()> {
    let Expr::Str { value, .. } = expr else { return Ok(()) };
    let to = match family {
        Some(Family::Nested) => return Err(nested_refusal()),
        Some(Family::Named) => return Err(named_refusal()),
        Some(Family::Citext) | None => return Ok(()),
        // A number that would be rounded or does not fit stays a text, which the server refuses.
        Some(Family::Numeric) if !fits_numeric(value) => return Ok(()),
        Some(family) => family.cast(),
    };
    if let Some(to) = to {
        give(expr, to);
    }
    Ok(())
}

/// Whether column `at` of `body` is a written text or NULL on every side, which takes its type from elsewhere.
fn written_at(body: &Body, at: usize) -> bool {
    let written = |expr: &Expr| matches!(expr, Expr::Str { .. } | Expr::Null);
    match body {
        // A position after a star is not known.
        Body::Select(select) => {
            select.items.iter().take(at).all(|item| matches!(item, Item::Expr { .. }))
                && matches!(select.items.get(at), Some(Item::Expr { expr, .. }) if written(expr))
        }
        Body::Nested(query) => written_at(&query.body, at),
        Body::Set { left, right, .. } => written_at(left, at) && written_at(right, at),
        Body::Values(rows) => rows.iter().all(|row| row.get(at).is_some_and(written)),
    }
}

/// A written text in column `at` of one side of a set operation takes the type of the other side's column.
fn set_texts(body: &mut Body, at: usize, family: Option<Family>) -> Lowered<()> {
    if family.is_none_or(|family| family == Family::Text) {
        return Ok(());
    }
    match body {
        Body::Select(select) => {
            // A position after a star is not known.
            if select.items.iter().take(at).all(|item| matches!(item, Item::Expr { .. }))
                && let Some(Item::Expr { expr, .. }) = select.items.get_mut(at)
            {
                against(expr, family)?;
            }
            Ok(())
        }
        Body::Nested(query) => set_texts(&mut query.body, at, family),
        Body::Set { left, right, .. } => {
            set_texts(left, at, family)?;
            set_texts(right, at, family)
        }
        Body::Values(rows) => {
            for row in rows {
                if let Some(expr) = row.get_mut(at) {
                    against(expr, family)?;
                }
            }
            Ok(())
        }
    }
}

fn unknown_column(parts: &[Name]) -> Rejection {
    Rejection::fixable(format!(
        "{} is not a known column here. Use a column of a table in this query, or name it in the inner query.",
        parts.join(".")
    ))
}

/// A name that reaches for the system catalogs or another database is never worth another attempt.
fn unknown_table(parts: &[Name]) -> Rejection {
    let system = parts.len() > 2
        || parts.iter().any(|p| p.to_ascii_lowercase().starts_with("pg_"))
        || (parts.len() == 2 && (parts[0].eq_ignore_ascii_case("information_schema") || parts[0].eq_ignore_ascii_case("sys")));
    let reason = format!("Table {} is not in this workspace.", parts.join("."));
    if system { Rejection::new(reason) } else { Rejection::fixable(reason) }
}

/// The name a column of a result gets, only where it is certain.
fn output_name(expr: &Expr) -> Option<Name> {
    match expr {
        Expr::Column(parts) => parts.last().cloned(),
        Expr::Cast { expr, .. } if matches!(**expr, Expr::Column(_)) => output_name(expr),
        Expr::Function(call) => matches!(call.name, "count" | "sum" | "avg" | "min" | "max" | "coalesce" | "generate_series")
            .then(|| call.name.to_string()),
        _ => None,
    }
}

fn is_number(expr: &Expr) -> bool {
    match expr {
        Expr::Number(_) => true,
        Expr::Unary(_, inner) => is_number(inner),
        _ => false,
    }
}

const MAX_FORMAT: u64 = 100;

/// The size written into a PostgreSQL `numeric` cast of anything that may be a text.
const MAX_PRECISION: u64 = 38;
const DEFAULT_SCALE: i64 = 10;

/// Functions that give a number whatever they are given (the others fail on a text). `to_number` is bounded by its
/// format but not listed.
const NUMBER_FUNCTIONS: &[&str] = &[
    "count",
    "sum",
    "avg",
    "abs",
    "round",
    "ceil",
    "ceiling",
    "floor",
    "trunc",
    "mod",
    "div",
    "sign",
    "power",
    "sqrt",
    "exp",
    "ln",
    "log",
    "log10",
    "length",
    "char_length",
    "character_length",
    "octet_length",
    "strpos",
    "ascii",
    "row_number",
    "rank",
    "dense_rank",
    "ntile",
    "date_part",
];

/// The largest written exponent of `power`, `exp` and `^`, and the most places of `round` and `trunc`.
const MAX_EXPONENT: f64 = 12.0;
const MAX_PLACES: u128 = 100;
/// The written characters a computed power counts as, on top of its base taken that many times.
const COMPUTED_NUMBER: u64 = 1_000;

fn exponent_refusal() -> Rejection {
    Rejection::fixable(format!("power, exp and ^ need the exponent as a written number from -{MAX_EXPONENT} to {MAX_EXPONENT}."))
}

/// `base` to a small written power (for `exp` the base is a constant of the server).
fn power(base: Size, exponent: &Expr) -> Lowered<Size> {
    let number = match exponent {
        Expr::Unary(UnOp::Minus, inner) => inner,
        other => other,
    };
    let Expr::Number(number) = number else { return Err(exponent_refusal()) };
    let times = match number.parse::<f64>() {
        Ok(value) if value <= MAX_EXPONENT => (value.ceil() as u64).max(1),
        _ => return Err(exponent_refusal()),
    };
    let c = base.c.saturating_mul(times).saturating_add(COMPUTED_NUMBER);
    Ok(Size { k: base.k, c, d: base.d.saturating_mul(times) })
}

/// A written text counts as its characters, or, when the server could read it as a number with an exponent, as the
/// digits of that number: `'1e100000'` is 100,001 of them as a `numeric`.
fn written_length(text: &str) -> u64 {
    let number = text.trim();
    let number = number.strip_prefix(['+', '-']).unwrap_or(number);
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit() || b == b'.' || b == b'_');
    match number.split_once(['e', 'E']) {
        Some((mantissa, exponent)) if digits(mantissa) && digits(exponent.strip_prefix(['+', '-']).unwrap_or(exponent)) => {
            length(text).max(number_length(number))
        }
        _ => length(text),
    }
}

/// Characters as the servers count them at most.
fn length(text: &str) -> u64 {
    text.encode_utf16().count() as u64
}

/// How long a written number can be once it is text: `1e60000` has 60,001 digits.
fn number_length(number: &str) -> u64 {
    let exponent = number
        .split_once(['e', 'E'])
        .map_or(0, |(_, exponent)| exponent.trim_start_matches(['+', '-']).parse::<u64>().unwrap_or(u64::MAX));
    (number.len() as u64).saturating_add(exponent)
}

fn merges_columns(from: &From) -> bool {
    let nested = |factor: &Factor| matches!(factor, Factor::Nested(inner) if merges_columns(inner));
    nested(&from.first) || from.joins.iter().any(|join| matches!(join.on, On::Using(_) | On::Natural) || nested(&join.factor))
}

fn whole(expr: &Expr) -> Option<i128> {
    match expr {
        Expr::Number(number) => number.parse::<i64>().ok().map(i128::from),
        Expr::Unary(UnOp::Minus, inner) => whole(inner).map(|n| -n),
        _ => None,
    }
}

/// Only the ISO forms `yyyy-MM-dd[ HH:mm[:ss]]`, which the server cannot read any other way.
fn iso_date(text: &str) -> Option<NaiveDateTime> {
    let shape: String = text.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
    let forms = ["0000-00-00", "0000-00-00 00:00", "0000-00-00 00:00:00", "0000-00-00T00:00", "0000-00-00T00:00:00"];
    if !forms.contains(&shape.as_str()) {
        return None;
    }
    let number = |from: usize, to: usize| text.get(from..to).map_or(Some(0), |part| part.parse::<u32>().ok());
    let date = NaiveDate::from_ymd_opt(i32::try_from(number(0, 4)?).ok()?, number(5, 7)?, number(8, 10)?)?;
    date.and_hms_opt(number(11, 13)?, number(14, 16)?, number(17, 19)?)
}

/// The date a bound stands for, when it can be known without the database.
fn when(expr: &Expr) -> Option<NaiveDateTime> {
    match expr {
        Expr::Typed(_, value) | Expr::Str { value, .. } => iso_date(value),
        Expr::Cast { expr, .. } => when(expr),
        Expr::Function(call) => today(call),
        Expr::Binary(left, op @ (BinOp::Add | BinOp::Sub), right) => {
            let date = when(left)?;
            let (months, seconds) = span(right)?;
            let sign = if *op == BinOp::Sub { -1 } else { 1 };
            let (months, seconds) = (months.checked_mul(sign)?, seconds.checked_mul(i64::from(sign))?);
            let moved = if months < 0 {
                date.checked_sub_months(Months::new(months.unsigned_abs()))?
            } else {
                date.checked_add_months(Months::new(months.unsigned_abs()))?
            };
            moved.checked_add_signed(TimeDelta::try_seconds(seconds)?)
        }
        _ => None,
    }
}

fn today(call: &Call) -> Option<NaiveDateTime> {
    let today = chrono::Local::now().date_naive();
    if matches!(call.name, "now" | "current_date" | "current_timestamp" | "localtimestamp") {
        return today.and_hms_opt(0, 0, 0);
    }
    let [Arg::Expr(Expr::Str { value: unit, .. }), Arg::Expr(date)] = call.args.as_slice() else { return None };
    if call.name != "date_trunc" {
        return None;
    }
    let date = when(date)?;
    let day = date.date();
    let start = match unit.to_ascii_lowercase().as_str() {
        "year" => NaiveDate::from_ymd_opt(day.year(), 1, 1)?,
        "quarter" => NaiveDate::from_ymd_opt(day.year(), (day.month0() / 3) * 3 + 1, 1)?,
        "month" => NaiveDate::from_ymd_opt(day.year(), day.month(), 1)?,
        "week" => day.checked_sub_signed(TimeDelta::days(i64::from(day.weekday().num_days_from_monday())))?,
        "day" => day,
        _ => return None,
    };
    start.and_hms_opt(0, 0, 0)
}

/// A written interval of one unit, such as `'1 month'`, as (months, seconds).
fn span(expr: &Expr) -> Option<(i32, i64)> {
    let text = match expr {
        Expr::Interval(value, unit) => match unit {
            None => value.clone(),
            Some(unit) => format!("{value} {unit}"),
        },
        Expr::Typed(SqlType::Interval, value) => value.clone(),
        Expr::Cast { expr, to: SqlType::Interval, .. } => match &**expr {
            Expr::Str { value, .. } => value.clone(),
            _ => return None,
        },
        _ => return None,
    };
    let text = text.to_ascii_lowercase();
    let mut words = text.split(' ').filter(|word| !word.is_empty());
    let (count, unit, None) = (words.next()?, words.next()?, words.next()) else { return None };
    let count: i32 = count.parse().ok()?;
    if count == 0 || count.unsigned_abs() > 100_000 {
        return None;
    }
    let each: i64 = match unit.trim_end_matches('s') {
        "month" => return Some((count, 0)),
        "year" => return Some((count * 12, 0)),
        "second" => 1,
        "minute" => 60,
        "hour" => 3_600,
        "day" => 86_400,
        "week" => 604_800,
        _ => return None,
    };
    Some((0, i64::from(count) * each))
}

/// A value written in the statement, also under a sign or a cast: no column, call or sub-query.
pub(crate) fn written_value(expr: &Expr) -> bool {
    match expr {
        Expr::Number(_) | Expr::Str { .. } | Expr::Bool(_) | Expr::Null | Expr::Typed(..) | Expr::Interval(..) => true,
        Expr::Unary(UnOp::Minus | UnOp::Plus, inner) | Expr::Cast { expr: inner, .. } | Expr::Convert { expr: inner, .. } => {
            written_value(inner)
        }
        // Anything else counts as one more copy, which can only refuse more.
        _ => false,
    }
}
