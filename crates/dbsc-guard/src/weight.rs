//! One weight for the parts a server copies (ADR 0004, sections 15 and 16): one pass over the tree the printer
//! writes, so after the rules, fences and casts included. `weight(node) = 1 + the sum over its children of the copy
//! factor times weight(child)`. Every node costs at least 1. Every `match` here names every variant and every field,
//! so a new form does not compile until it has a weight. All copy factors stand in `factor`.
//!
//! This is a count, not a measurement: a copy that `factor` does not name is not seen.

use std::collections::HashMap;

use dbsc_core::{DbKind, GuardLimits, Rejection};

use crate::tree::*;

/// Where a server writes a part more than once.
enum Copies<'a> {
    /// The value an IN list tests.
    InTested(&'a [Expr]),
    /// The value BETWEEN tests.
    BetweenTested,
    /// The sub-query of EXISTS: the planner can plan it twice.
    Exists,
    /// The WHERE of a SELECT without GROUP BY and window that calls `min` or `max` this often.
    ExtremeFilter(u64),
    CoalesceBeforeLast,
    NullifFirst,
    /// The index of CHOOSE, with this many values.
    ChooseIndex(usize),
    /// `x` of `CASE x WHEN`, with this many branches.
    CaseOperand(usize),
}

fn factor(kind: DbKind, copies: Copies<'_>) -> u64 {
    let postgres = kind == DbKind::Postgres;
    let factor = match copies {
        // One copy for every item, written ones too. PostgreSQL uses one array for written values only when they and
        // the tested value are of one type category (K-1); how SQL Server holds a list is not known.
        Copies::InTested(list) => list.len() as u64,
        Copies::BetweenTested | Copies::Exists => 2,
        // The planner may build one sub-plan for every call.
        Copies::ExtremeFilter(calls) if postgres => calls.saturating_add(1),
        Copies::ExtremeFilter(_) => 1,
        // SQL Server writes these forms as CASE.
        Copies::CoalesceBeforeLast | Copies::NullifFirst if !postgres => 2,
        Copies::ChooseIndex(values) if !postgres => values as u64,
        Copies::CaseOperand(branches) if !postgres => branches as u64,
        Copies::CoalesceBeforeLast | Copies::NullifFirst | Copies::ChooseIndex(_) | Copies::CaseOperand(_) => 1,
    };
    factor.max(1)
}

/// Refuses a statement of which the server would write parts more often than the limit allows.
pub(crate) fn check(kind: DbKind, query: &Query, widest_star: u64) -> Result<(), Rejection> {
    if weigh(kind, query, widest_star) > GuardLimits::MAX_EXPANDED_NODES {
        return Err(Rejection::fixable(GuardLimits::TOO_MANY_PARTS));
    }
    Ok(())
}

/// The weight of the statement. `widest_star` is the most columns a star of it gives.
pub(crate) fn weigh(kind: DbKind, query: &Query, widest_star: u64) -> u64 {
    Weigher { kind, widest_star, with: HashMap::new(), extremes: 0, windowed: false }.query(query)
}

struct Weigher {
    kind: DbKind,
    widest_star: u64,
    /// The weight of every WITH query so far, under its generated name.
    with: HashMap<Name, u64>,
    /// `min` and `max` calls of the SELECT being weighed, and whether it has a window call.
    extremes: u64,
    windowed: bool,
}

fn add(sum: u64, more: u64) -> u64 {
    sum.saturating_add(more)
}

impl Weigher {
    fn query(&mut self, query: &Query) -> u64 {
        let Query { with, body, order_by, limit, offset, fetch } = query;
        let mut weight = 1;
        for Cte { name, columns: _, materialized: _, query } in with {
            let own = self.query(query);
            self.with.insert(name.clone(), own);
            weight = add(weight, own);
        }
        // The calls in ORDER BY belong to the SELECT it sorts.
        let outer = (std::mem::take(&mut self.extremes), std::mem::take(&mut self.windowed));
        weight = add(weight, self.orders(order_by));
        weight = add(weight, self.body(body));
        (self.extremes, self.windowed) = outer;
        for bound in limit.iter().chain(offset) {
            weight = add(weight, self.expr(bound));
        }
        if let Some(Fetch { ties: _, percent: _, quantity }) = fetch {
            weight = add(weight, self.expr(quantity));
        }
        weight
    }

    fn body(&mut self, body: &Body) -> u64 {
        match body {
            Body::Select(select) => self.select(select),
            Body::Nested(query) => self.query(query),
            Body::Set { op: _, quantifier: _, left, right } => add(add(1, self.body(left)), self.body(right)),
            Body::Values(rows) => rows.iter().fold(1, |sum, row| add(sum, self.exprs(row))),
        }
    }

    fn select(&mut self, select: &Select) -> u64 {
        let Select { distinct, top, items, from, filter, group_by, having, windows } = select;
        let mut weight = 1;
        match distinct {
            Distinct::No | Distinct::All | Distinct::Yes => {}
            Distinct::On(list) => weight = add(weight, self.exprs(list)),
        }
        if let Some(Top { quantity, percent: _, ties: _ }) = top {
            weight = add(weight, self.expr(quantity));
        }
        for item in items {
            weight = add(
                weight,
                match item {
                    Item::Star | Item::QualifiedStar(_) => add(1, self.widest_star),
                    Item::Expr { expr, alias: _ } => self.expr(expr),
                },
            );
        }
        for from in from {
            weight = add(weight, self.from(from));
        }
        weight = add(weight, self.exprs(group_by));
        if let Some(having) = having {
            weight = add(weight, self.expr(having));
        }
        for (_, window) in windows {
            weight = add(weight, self.window(window));
        }
        // Read before the filter, whose sub-queries have calls of their own.
        let calls = if group_by.is_empty() && !self.windowed { self.extremes } else { 0 };
        if let Some(filter) = filter {
            let times = factor(self.kind, Copies::ExtremeFilter(calls));
            weight = add(weight, self.expr(filter).saturating_mul(times));
        }
        // A set operation weighs its next SELECT from nothing.
        (self.extremes, self.windowed) = (0, false);
        weight
    }

    fn from(&mut self, from: &From) -> u64 {
        let From { first, joins } = from;
        let mut weight = self.factor_of(first);
        for Join { kind: _, factor, on } in joins {
            weight = add(weight, self.factor_of(factor));
            match on {
                On::None | On::Using(_) | On::Natural => {}
                On::Expr(expr) => weight = add(weight, self.expr(expr)),
            }
        }
        weight
    }

    /// A source in FROM.
    fn factor_of(&mut self, source: &Factor) -> u64 {
        match source {
            // A WITH query costs its full weight again wherever it is read. Only it has a name of one part here.
            Factor::Table { name, alias: _ } => match name.as_slice() {
                [name] => add(1, self.with.get(name).copied().unwrap_or(0)),
                _ => 1,
            },
            Factor::Series { lateral: _, args, alias: _ } => add(1, self.exprs(args)),
            Factor::Derived { lateral: _, query, alias: _ } => add(1, self.query(query)),
            Factor::Nested(from) => self.from(from),
        }
    }

    fn exprs(&mut self, list: &[Expr]) -> u64 {
        list.iter().fold(0, |sum, expr| add(sum, self.expr(expr)))
    }

    fn orders(&mut self, orders: &[Order]) -> u64 {
        orders.iter().fold(0, |sum, Order { expr, descending: _, nulls_first: _ }| add(sum, self.expr(expr)))
    }

    fn window(&mut self, window: &Window) -> u64 {
        let Window { base: _, partition_by, order_by, frame: _ } = window;
        add(self.exprs(partition_by), self.orders(order_by))
    }

    /// PostgreSQL writes a bare text as `CAST('...' AS TEXT)`, two nodes.
    fn text(&self) -> u64 {
        if self.kind == DbKind::Postgres { 2 } else { 1 }
    }

    fn expr(&mut self, expr: &Expr) -> u64 {
        let children = match expr {
            Expr::Column(_) | Expr::Number(_) | Expr::Bool(_) | Expr::Null | Expr::Typed(_, _) | Expr::Interval(_, _) => 0,
            Expr::Str { value: _, national: _ } => self.text() - 1,
            Expr::Binary(left, _, right) => add(self.expr(left), self.expr(right)),
            Expr::Unary(_, inner) | Expr::Is(inner, _) | Expr::Extract(_, inner) => self.expr(inner),
            Expr::Distinct { left, right, negated: _ } => add(self.expr(left), self.expr(right)),
            Expr::Between { expr, negated: _, low, high } => {
                let tested = self.expr(expr).saturating_mul(factor(self.kind, Copies::BetweenTested));
                add(tested, add(self.expr(low), self.expr(high)))
            }
            Expr::InList { expr, negated: _, list } => {
                let tested = self.expr(expr).saturating_mul(factor(self.kind, Copies::InTested(list)));
                add(tested, self.exprs(list))
            }
            Expr::InQuery { expr, negated: _, query } => add(self.expr(expr), self.query(query)),
            Expr::Like { expr, negated: _, insensitive: _, pattern, escape } => {
                let escape = escape.as_ref().map_or(0, |_| self.text());
                add(add(self.expr(expr), self.expr(pattern)), escape)
            }
            Expr::Quantified { left, op: _, all: _, query } => add(self.expr(left), self.query(query)),
            Expr::Exists { negated: _, query } => self.query(query).saturating_mul(factor(self.kind, Copies::Exists)),
            Expr::Subquery(query) => self.query(query),
            Expr::Case { operand, branches, otherwise } => {
                let mut sum = 0;
                if let Some(operand) = operand {
                    let times = factor(self.kind, Copies::CaseOperand(branches.len()));
                    sum = self.expr(operand).saturating_mul(times);
                }
                for (condition, result) in branches {
                    sum = add(sum, add(self.expr(condition), self.expr(result)));
                }
                if let Some(otherwise) = otherwise {
                    sum = add(sum, self.expr(otherwise));
                }
                sum
            }
            // A text cast to a bounded type is written as it is inside the cast: the same two nodes as a bare one.
            Expr::Cast { try_: _, expr, to } => match &**expr {
                Expr::Str { value: _, national: _ } if to.bounded_for_text() => 1,
                other => self.expr(other),
            },
            Expr::Convert { try_: _, to: _, expr, style: _ } => self.expr(expr),
            Expr::Function(call) => self.call(call),
            Expr::Substring { expr, from, count } => {
                from.iter().chain(count).fold(self.expr(expr), |sum, part| add(sum, self.expr(part)))
            }
            Expr::Trim { side: _, what, expr, characters } => {
                let sum = add(self.expr(expr), self.exprs(characters));
                what.iter().fold(sum, |sum, what| add(sum, self.expr(what)))
            }
            Expr::Position { needle, hay } => add(self.expr(needle), self.expr(hay)),
            Expr::Overlay { expr, what, from, count } => {
                let sum = add(add(self.expr(expr), self.expr(what)), self.expr(from));
                count.iter().fold(sum, |sum, count| add(sum, self.expr(count)))
            }
            Expr::AtTimeZone(time, zone) => add(self.expr(time), self.expr(zone)),
            Expr::Rollup(sets) | Expr::Cube(sets) | Expr::GroupingSets(sets) => {
                sets.iter().fold(0, |sum, set| add(sum, self.exprs(set)))
            }
        };
        add(1, children)
    }

    fn call(&mut self, call: &Call) -> u64 {
        let Call { name, bare: _, distinct: _, args, order_by, within_group, filter, over } = call;
        match over {
            Some(_) => self.windowed = true,
            None if matches!(*name, "min" | "max") => self.extremes = add(self.extremes, 1),
            None => {}
        }
        let mut sum = 0;
        for (at, arg) in args.iter().enumerate() {
            let weight = match arg {
                Arg::Expr(expr) | Arg::Named(_, expr) => self.expr(expr),
                Arg::Star | Arg::Part(_) => 1,
            };
            let times = match *name {
                "coalesce" if at + 1 < args.len() => factor(self.kind, Copies::CoalesceBeforeLast),
                "nullif" if at == 0 => factor(self.kind, Copies::NullifFirst),
                "choose" if at == 0 => factor(self.kind, Copies::ChooseIndex(args.len() - 1)),
                _ => 1,
            };
            sum = add(sum, weight.saturating_mul(times));
        }
        sum = add(sum, self.orders(order_by));
        sum = add(sum, self.orders(within_group));
        if let Some(filter) = filter {
            sum = add(sum, self.expr(filter));
        }
        match over.as_deref() {
            // The window of a name is weighed where it is written.
            None | Some(Over::Named(_)) => sum,
            Some(Over::Spec(window)) => add(sum, self.window(window)),
        }
    }
}

#[cfg(test)]
mod tests {
    use sqlparser::ast::Statement;
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::parser::Parser;

    use super::*;
    use dbsc_core::AllowedObjects;

    fn weight(kind: DbKind, expr: Expr) -> u64 {
        Weigher { kind, widest_star: 0, with: HashMap::new(), extremes: 0, windowed: false }.expr(&expr)
    }

    #[test]
    fn r3298_every_node_costs_at_least_one() {
        let pg = DbKind::Postgres;
        for leaf in [Expr::Column(vec!["c".into()]), Expr::Number("1".into()), Expr::Bool(true), Expr::Null] {
            assert_eq!(weight(pg, leaf.clone()), 1);
            assert_eq!(weight(pg, Expr::Unary(UnOp::Not, Box::new(leaf))), 2);
        }
        let empty = Query { with: vec![], body: Body::Values(vec![]), order_by: vec![], limit: None, offset: None, fetch: None };
        assert!(weigh(pg, &empty, 0) >= 1);
        // A list cannot make the tested value free, and a number beyond u64 does not wrap round.
        let list = Expr::InList { expr: Box::new(Expr::Bool(true)), negated: false, list: vec![] };
        assert_eq!(weight(pg, list), 2);
        let twice =
            |expr| Expr::Between { expr: Box::new(expr), negated: false, low: Box::new(Expr::Null), high: Box::new(Expr::Null) };
        assert_eq!(weight(pg, (0..80).fold(Expr::Null, |x, _| twice(x))), u64::MAX);
    }

    fn sample(file: &str) -> String {
        std::fs::read_to_string(format!("{}/../../samples/{file}", env!("CARGO_MANIFEST_DIR"))).expect("sample file")
    }

    /// The tables of a sample database, read from the script that makes it.
    fn tables_of(script: &str) -> AllowedObjects {
        let mut columns = HashMap::new();
        for part in sample(script).replace("UNLOGGED ", "").split("CREATE TABLE ").skip(1) {
            let create = format!("CREATE TABLE {}", part.split(';').next().expect("statement"));
            let statements = Parser::parse_sql(&PostgreSqlDialect {}, &create).expect("a table of the sample");
            let [Statement::CreateTable(table)] = statements.as_slice() else { panic!("{create}") };
            let names = table.columns.iter().map(|column| column.name.value.clone()).collect::<Vec<_>>();
            columns.insert(format!("public.{}", table.name), names);
        }
        let tables = columns.keys().cloned().collect();
        AllowedObjects { tables, columns: Some(columns), ..Default::default() }
    }

    /// The weight of a statement; none when the guard cannot read it or a rule refuses it before it is weighed.
    fn weight_of(kind: DbKind, sql: &str, allowed: &AllowedObjects) -> Option<u64> {
        let dialect = crate::dialect(kind);
        let statements = Parser::new(dialect).with_recursion_limit(200).try_with_sql(sql).expect(sql).parse_statements();
        let [Statement::Query(query)] = &statements.expect(sql)[..] else { panic!("{sql}") };
        let mut tree = crate::lower::Lowering::new(kind, false).query(query).ok()?;
        let (_, widest_star) = crate::rules::apply(&mut tree, kind, allowed, &GuardLimits::default()).ok()?;
        Some(weigh(kind, &tree, widest_star))
    }

    /// How far ordinary queries are from the limit. `--nocapture` prints every weight.
    #[test]
    fn r3298_ordinary_queries_are_far_below_the_limit() {
        let mut all: Vec<(u64, String)> = Vec::new();
        let mut not_weighed = Vec::new();
        let mut note = |weight: Option<u64>, name: String| match weight {
            Some(weight) => all.push((weight, name)),
            None => not_weighed.push(name),
        };
        let sets = [
            ("shop/postgres.sql", "shop/questions.md"),
            ("bigshop/postgres.sql", "bigshop/questions-easy.md"),
            ("bigshop/postgres.sql", "bigshop/questions.md"),
        ];
        for (script, questions) in sets {
            let allowed = tables_of(script);
            for (at, block) in sample(questions).split("```sql\n").skip(1).enumerate() {
                let sql = block.split("```").next().expect("block").trim();
                note(weight_of(DbKind::Postgres, sql, &allowed), format!("{questions} #{}", at + 1));
            }
        }
        let corpus: serde_json::Value = serde_json::from_str(&sample("guard-corpus/corpus.json")).expect("corpus JSON");
        for (kind, dialect, schema) in [(DbKind::Postgres, "postgres", "public"), (DbKind::SqlServer, "sqlserver", "dbo")] {
            // The workspace of the guard tests (`tests/common`), names only.
            let tables: [(&str, &[&str]); 3] = [
                ("cust_mst", &["c_id", "c_nm", "c_city", "tags"]),
                ("ord_hdr", &["o_id", "c_id", "o_dt", "ship_dt", "sts"]),
                ("ord_ln", &["o_id", "p_id", "qty", "rate", "disc_pct"]),
            ];
            let columns: HashMap<String, Vec<String>> = tables
                .iter()
                .map(|(name, columns)| (format!("{schema}.{name}"), columns.iter().map(|c| c.to_string()).collect()))
                .collect();
            let tables = columns.keys().cloned().collect();
            let allowed = AllowedObjects { tables, columns: Some(columns), case_sensitive: Some(false), ..Default::default() };
            for (at, sql) in corpus[dialect]["allow"].as_array().expect("list").iter().enumerate() {
                let sql = sql.as_str().expect("text");
                note(weight_of(kind, sql, &allowed), format!("corpus {dialect} allow #{}", at + 1));
            }
        }
        all.sort_by(|a, b| b.cmp(a));
        for (weight, name) in &all {
            println!("{weight:6}  {name}");
        }
        println!("{} statements, the largest weighs {}", all.len(), all[0].0);
        println!("refused by a rule, so never weighed: {not_weighed:?}");
        // Four reference statements of bigshop are refused by an older rule. Were more, the figures would say little.
        assert_eq!(not_weighed.len(), 4, "{not_weighed:?}");
        assert!(all[0].0 < GuardLimits::MAX_EXPANDED_NODES / 10, "{:?}", all[0]);
    }
}
