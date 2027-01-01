//! ADR 0003 proof step 3: `parse(print(tree)) == tree`, for every accepted statement and for generated trees.
//! Nothing here runs on a database.

use std::collections::HashMap;

use dbsc_core::{AllowedObjects, DbKind, GuardLimits, on_deep_stack};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, Tokenizer};

use crate::lower::{Lowering, plain_call};
use crate::tree::*;
use crate::{Reading, analyze, dialect, print};

const PG: DbKind = DbKind::Postgres;
const MS: DbKind = DbKind::SqlServer;

fn allowed(kind: DbKind, case_sensitive: bool) -> AllowedObjects {
    let schema = if kind == PG { "public" } else { "dbo" };
    let tables: [(&str, &[&str]); 3] = [
        ("cust_mst", &["c_id", "c_nm", "c_city"]),
        ("ord_hdr", &["o_id", "c_id", "o_dt", "ship_dt", "sts"]),
        ("ord_ln", &["o_id", "p_id", "qty", "rate", "disc_pct"]),
    ];
    let columns: HashMap<String, Vec<String>> = tables
        .iter()
        .map(|(table, columns)| (format!("{schema}.{table}"), columns.iter().map(|c| c.to_string()).collect()))
        .collect();
    let tables = tables.iter().map(|(table, _)| format!("{schema}.{table}")).collect();
    AllowedObjects { tables, columns: Some(columns), case_sensitive: Some(case_sensitive), ..Default::default() }
}

/// Security re-check A3, C-3: in the printed PostgreSQL text every string literal is the operand of a cast to one of a
/// short list of bounded types, or follows DATE, TIMESTAMP, TIME or INTERVAL. So the server never types one itself.
fn literals_are_typed(printed: &str) -> usize {
    const CASTS: [&str; 11] = [
        "TEXT",
        "BOOLEAN",
        "INT",
        "BIGINT",
        "NUMERIC ( 38 , 10 )",
        "DATE",
        "TIME",
        "TIMESTAMP",
        "TIMESTAMP WITH TIME ZONE",
        "INTERVAL",
        "UUID",
    ];
    let tokens: Vec<Token> = Tokenizer::new(dialect(PG), printed)
        .tokenize()
        .unwrap_or_else(|error| panic!("{error}\n{printed}"))
        .into_iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let words: Vec<String> = tokens.iter().map(ToString::to_string).collect();
    let mut literals = 0;
    for (at, token) in tokens.iter().enumerate() {
        match token {
            Token::SingleQuotedString(_) => {}
            Token::Word(_) | Token::Number(..) => continue,
            other => {
                assert!(!other.to_string().ends_with('\''), "another kind of literal {other}\n{printed}");
                continue;
            }
        }
        literals += 1;
        let before = |back: usize| at.checked_sub(back).map_or("", |i| words[i].as_str());
        if ["DATE", "TIMESTAMP", "TIME", "INTERVAL"].contains(&before(1)) {
            continue;
        }
        assert_eq!((before(2), before(1)), ("CAST", "("), "a bare literal {token}\n{printed}");
        assert_eq!(words.get(at + 1).map(String::as_str), Some("AS"), "{token}\n{printed}");
        let rest = &words[at + 2..];
        let fits = CASTS.iter().any(|to| {
            let length = to.split(' ').count();
            rest.len() > length && rest[..length].join(" ") == *to && rest[length] == ")"
        });
        assert!(fits, "{token} is cast to a type that is not on the list\n{printed}");
    }
    literals
}

/// `None` when the statement is refused. Otherwise the printed text is read again and must give the same tree.
fn round_trip(kind: DbKind, sql: &str, case_sensitive: bool) -> Option<String> {
    let allowed = allowed(kind, case_sensitive);
    let limits = GuardLimits::default();
    on_deep_stack(|| {
        let (tree, tables) = analyze(kind, sql, &allowed, &limits, Reading::Input).ok()?;
        let printed = print::print(kind, &tree);
        let (again, read_again) = analyze(kind, &printed, &allowed, &limits, Reading::Printed)
            .unwrap_or_else(|refusal| panic!("{kind:?}\n{sql}\nprinted as\n{printed}\nrefused: {}", refusal.reason));
        assert_eq!(tree, again, "{kind:?}\n{sql}\nprinted as\n{printed}");
        assert_eq!(tables, read_again, "{kind:?}\n{sql}\nprinted as\n{printed}");
        assert_eq!(printed, print::print(kind, &again));
        if kind == PG {
            literals_are_typed(&printed);
        }
        Some(printed)
    })
    .expect("no panic")
}

/// ADR 0004, M3 (b): the sub-query written for a table with a hidden column reads back as the same tree. It is read
/// with everything offered, as the server reads it, and its written texts are still typed.
#[test]
fn a_cut_table_reads_back_the_same() {
    for kind in [PG, MS] {
        let schema = if kind == PG { "public" } else { "dbo" };
        let whole = allowed(kind, false);
        let mut cut = whole.clone();
        let table = format!("{schema}.cust_mst");
        let mut catalog = cut.columns.as_ref().expect("columns")[&table].clone();
        catalog.push("c_seg".into());
        cut.catalog.insert(table, catalog);
        for sql in [
            "SELECT * FROM cust_mst WHERE c_nm = 'a' OR c_city IN ('b', 'c')",
            "WITH w AS (SELECT c.* FROM cust_mst c) SELECT w.c_id, 'x' FROM w, (ord_hdr o JOIN cust_mst m ON m.c_id = o.c_id)",
            "SELECT c_id FROM cust_mst UNION SELECT (SELECT max(c_nm) FROM cust_mst x WHERE x.c_city = 'd') FROM ord_hdr",
        ] {
            let limits = GuardLimits::default();
            on_deep_stack(|| {
                let (tree, _) = analyze(kind, sql, &cut, &limits, Reading::Input).unwrap_or_else(|e| panic!("{}", e.reason));
                let printed = print::print(kind, &tree);
                let (again, _) = analyze(kind, &printed, &whole, &limits, Reading::Printed)
                    .unwrap_or_else(|refusal| panic!("{kind:?}\n{sql}\nprinted as\n{printed}\nrefused: {}", refusal.reason));
                assert_eq!(printed, print::print(kind, &again), "{sql}");
                assert_eq!(tree, again, "{kind:?}\n{sql}\nprinted as\n{printed}");
                if kind == PG {
                    literals_are_typed(&printed);
                }
            })
            .expect("no panic");
        }
    }
}

#[test]
fn every_must_allow_statement_of_the_corpus_reads_back_the_same() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../samples/guard-corpus/corpus.json");
    let corpus: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).expect("corpus")).expect("JSON");
    let mut count = 0;
    for (section, kind, case_sensitive) in
        [("postgres", PG, false), ("sqlserver", MS, false), ("sqlserver_case_sensitive", MS, true)]
    {
        for sql in corpus[section]["allow"].as_array().expect("list") {
            let sql = sql.as_str().expect("text");
            assert!(round_trip(kind, sql, case_sensitive).is_some(), "{sql}");
            count += 1;
        }
    }
    assert_eq!(count, 81);
}

#[test]
fn every_supported_postgres_construct_reads_back_the_same() {
    for sql in [
        "SELECT ORD_HDR.o_id FROM Public.Ord_Hdr;",
        "SELECT c.c_city, round(sum(l.qty * l.rate * (1 - l.disc_pct / 100))::numeric, 2) AS sales FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id LEFT JOIN cust_mst c ON c.c_id = o.c_id WHERE o.sts <> 'C' AND o.o_dt >= date_trunc('month', current_date) - interval '1 month' GROUP BY c.c_city ORDER BY 2 DESC NULLS LAST",
        "SELECT c.a, c.b FROM cust_mst c(a, b)",
        "SELECT public.cust_mst.c_id, cust_mst.*, * FROM public.cust_mst",
        "SELECT x.c_nm FROM (SELECT c_nm FROM cust_mst UNION SELECT c_city FROM cust_mst) x",
        "SELECT g.g, d.d, t.n FROM generate_series(1, 2) g, generate_series(1, 2) AS d, generate_series(1, 2) t(n)",
        "SELECT l.qty FROM (ord_hdr o JOIN ord_ln l ON l.o_id = o.o_id)",
        "SELECT 2 * -1, 5 % 2, 2 ^ 3, c_id <> -1, c_nm ~* 'a', c_nm !~ 'b', 'a+-b', +c_id, NOT true FROM cust_mst",
        "SELECT * FROM cust_mst c, LATERAL (SELECT c.c_id AS x) l",
        "SELECT * FROM cust_mst c CROSS JOIN LATERAL (SELECT o_id FROM ord_hdr o WHERE o.c_id = c.c_id) l",
        "SELECT * FROM ord_hdr NATURAL JOIN ord_ln",
        "SELECT * FROM ord_hdr JOIN ord_ln USING (o_id)",
        "SELECT * FROM ord_hdr o RIGHT JOIN ord_ln l ON l.o_id = o.o_id FULL JOIN cust_mst c ON true",
        "SELECT DISTINCT ON (c_id) c_id, o_id FROM ord_hdr ORDER BY c_id, o_dt DESC NULLS FIRST LIMIT 10 OFFSET 2",
        "SELECT ALL c_id FROM ord_hdr OFFSET 2 ROWS FETCH FIRST 5 ROWS WITH TIES",
        "SELECT DISTINCT c_id FROM ord_hdr",
        "(SELECT c_id FROM cust_mst ORDER BY 1 LIMIT 2) UNION ALL (SELECT c_id FROM ord_hdr) EXCEPT SELECT 1 INTERSECT SELECT 2",
        "SELECT 1 UNION SELECT 2 UNION SELECT 3",
        "SELECT 1 UNION (SELECT 2 UNION ALL SELECT 3)",
        "SELECT sts, count(*) FILTER (WHERE o_id > 1), sum(o_id) OVER w FROM ord_hdr GROUP BY sts, o_id HAVING count(*) > 1 WINDOW w AS (PARTITION BY sts ORDER BY o_id ROWS BETWEEN 1 PRECEDING AND UNBOUNDED FOLLOWING)",
        "SELECT sum(o_id) OVER (w RANGE CURRENT ROW), max(o_id) OVER (ORDER BY o_id GROUPS UNBOUNDED PRECEDING) FROM ord_hdr WINDOW w AS (ORDER BY o_id)",
        "SELECT sts, count(*) FROM ord_hdr GROUP BY ROLLUP (sts, o_id), CUBE ((sts, c_id), o_id)",
        "SELECT sts, count(*) FROM ord_hdr GROUP BY GROUPING SETS ((sts, c_id), (sts), ())",
        "SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY o_id), mode() WITHIN GROUP (ORDER BY sts), count(ALL o_id) FROM ord_hdr",
        "SELECT make_interval(hours => 48), make_interval(days => c_id) FROM ord_hdr",
        "SELECT substring(c_nm from 1 for 2), substring(c_nm, 2), substring(c_nm for 3), position('a' in c_nm), overlay(c_nm placing 'x' from 1 for 2), extract(epoch from now()), ceil(c_id), floor(c_id) FROM cust_mst",
        "SELECT trim(c_nm), trim(both ' ' from c_nm), trim(leading from c_nm), trim(trailing 'x' from c_nm), trim('x' from c_nm), trim(c_nm, 'x') FROM cust_mst",
        "SELECT CAST(c_id AS int2), c_id::int8, c_id::float8, c_id::float(10), c_id::numeric(10), c_nm::varchar, c_nm::char(3), c_nm::text, sts::boolean, o_dt::timestamp(3), o_dt::timestamptz, o_dt::timestamp with time zone, o_dt::time, c_id::real, c_id::double precision, '1'::interval, o_dt::date, c_id::decimal(10,2) FROM cust_mst, ord_hdr",
        "SELECT DATE '2026-01-01', TIMESTAMP '2026-01-01 10:00', INTERVAL '1' DAY, INTERVAL '2 weeks', TRUE, FALSE, NULL, 1.5e-3, .5, 5.",
        "SELECT o_dt AT TIME ZONE 'UTC', (o_dt + INTERVAL '1 day') AT TIME ZONE 'UTC' FROM ord_hdr",
        "SELECT 1 FROM ord_hdr WHERE o_id IN (1, 2) AND c_id NOT IN (SELECT c_id FROM cust_mst) AND o_id NOT BETWEEN 1 AND 2 AND sts IS NOT TRUE AND sts IS DISTINCT FROM 'a' AND sts IS NOT DISTINCT FROM 'b' AND sts NOT ILIKE 'a!%' ESCAPE '!' AND sts LIKE 'x' AND NOT EXISTS (SELECT 1) AND EXISTS (SELECT 1) AND NOT (NOT EXISTS (SELECT 1)) AND o_id = ANY (SELECT 1) AND o_id >= ALL (SELECT 2) OR ship_dt IS NULL",
        "SELECT CASE sts WHEN 'N' THEN 1 ELSE 2 END, CASE WHEN (SELECT 1) IS NULL THEN 'x' END, (SELECT max(o_id) FROM ord_hdr), ((SELECT 1)), coalesce((SELECT 1), 2), nullif(1, 2), greatest(1, 2), least(1, 2) FROM ord_hdr",
        "SELECT current_date, current_time, current_time(3), current_timestamp, localtime, localtimestamp",
        "SELECT left(c_nm, 1), right(c_nm, 1), lower(c_nm), upper(c_nm), replace(c_nm, 'a', 'b'), concat(c_nm, c_city), \"c_nm\" AS \"Na\"\"me\" FROM \"cust_mst\"",
        "WITH x (a) AS (SELECT c_id FROM cust_mst), y AS (SELECT a FROM x) SELECT y.a, x.a FROM y JOIN x ON x.a = y.a",
        "WITH x AS (SELECT c_id FROM cust_mst) SELECT * FROM (WITH x AS (SELECT c_id FROM x) SELECT * FROM x) q, x AS z",
        "SELECT * FROM (VALUES (1, 'a'), (2, 'b')) AS v(n, s)",
        "SELECT * FROM generate_series(DATE '2026-01-01', current_date, INTERVAL '1 month') AS g",
        "SELECT generate_series(1, 3)",
    ] {
        assert!(round_trip(PG, sql, false).is_some(), "{sql}");
    }
}

#[test]
fn every_supported_sql_server_construct_reads_back_the_same() {
    for sql in [
        "SELECT TOP 5 c.c_city, CAST(SUM(l.qty * l.rate * (1 - l.disc_pct / 100.0)) AS decimal(12,2)) AS sales FROM dbo.ord_ln l INNER JOIN ord_hdr o ON o.o_id = l.o_id LEFT JOIN CUST_MST c ON c.c_id = o.c_id WHERE o.sts <> 'C' AND o.o_dt >= DATEADD(month, DATEDIFF(month, 0, GETDATE()) - 1, 0) GROUP BY c.c_city ORDER BY sales DESC",
        "SELECT DISTINCT TOP (5) PERCENT WITH TIES c_id FROM ord_hdr ORDER BY c_id ASC",
        "SELECT c_id FROM ord_hdr ORDER BY c_id OFFSET 1 ROWS FETCH NEXT 2 ROWS ONLY",
        "SELECT [c_id] AS [a]]b], 'x' AS 'y z', total = o_id, \"sts\" FROM [dbo].[ord_hdr] AS [o]",
        "SELECT c.c_id, x.n FROM cust_mst c CROSS APPLY (SELECT COUNT(*) AS n FROM ord_hdr o WHERE o.c_id = c.c_id) x OUTER APPLY GENERATE_SERIES(1, 3) g",
        "SELECT CONVERT(varchar(10), o_dt, 120), TRY_CONVERT(int, sts), CONVERT(date, o_dt), TRY_CAST(sts AS int), IIF(sts = 'C', 1, 0), CHOOSE(1, 'a', 'b') FROM ord_hdr",
        "SELECT DATEADD(month, -1, o_dt), DATEDIFF(dd, o_dt, ship_dt), DATEDIFF_BIG(ss, o_dt, ship_dt), DATEPART(quarter, o_dt), DATENAME(month, o_dt), DATETRUNC(week, o_dt), DATE_BUCKET(week, 1, o_dt), EOMONTH(o_dt) FROM ord_hdr",
        "SELECT CAST(o_id AS tinyint), CAST(o_id AS smallint), CAST(o_id AS bigint), CAST(o_id AS numeric), CAST(o_id AS float(53)), CAST(o_id AS real), CAST(o_id AS money), CAST(o_id AS smallmoney), CAST(o_id AS bit), CAST(sts AS nvarchar(20)), CAST(sts AS nchar(3)), CAST(sts AS char), CAST(sts AS uniqueidentifier), CAST(o_dt AS datetime), CAST(o_dt AS datetime2(3)), CAST(o_dt AS smalldatetime), CAST(o_dt AS datetimeoffset), CAST(o_dt AS time(3)), CAST(o_dt AS date) FROM ord_hdr",
        "SELECT N'Zoë''s', 'a''b', ~1, 1 & 2, 1 | 2, 1 ^ 2, 1 % 2, -1, +1, 1.5e3",
        "SELECT SUM(qty) OVER (PARTITION BY p_id ORDER BY o_id ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW), ROW_NUMBER() OVER (ORDER BY o_id), LAG(qty, 1, 0) OVER (ORDER BY o_id) FROM ord_ln",
        "SELECT STRING_AGG(c_nm, ', ') WITHIN GROUP (ORDER BY c_nm DESC), PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY c_id) OVER (PARTITION BY c_city) FROM cust_mst GROUP BY c_city, c_id",
        "SELECT o_dt AT TIME ZONE 'India Standard Time', CURRENT_TIMESTAMP, SYSDATETIMEOFFSET() FROM ord_hdr",
        "SELECT c_nm, COUNT_BIG(*), SUM(DISTINCT c_id), COUNT(ALL c_id) FROM cust_mst GROUP BY ROLLUP(c_nm), CUBE(c_city, c_id)",
        "SELECT SUBSTRING(c_nm, 1, 2), TRIM(c_nm), TRIM(LEADING 'x' FROM c_nm), TRIM('x' FROM c_nm), LEFT(c_nm, 1), RIGHT(c_nm, 1), CEILING(c_id), FLOOR(c_id), LEN(c_nm), CHARINDEX('a', c_nm), STUFF(c_nm, 1, 1, 'z'), STR(c_id, 10), CHAR(65), NCHAR(65), COALESCE(c_nm, ''), NULLIF(c_nm, ''), ISNULL(c_nm, ''), [dbo].[cust_mst].c_id FROM dbo.cust_mst",
        "SELECT g.value FROM GENERATE_SERIES(1, 12) AS g",
        "SELECT * FROM (VALUES (1), (2)) AS v(n)",
        "WITH Mine(a) AS (SELECT c_id FROM cust_mst) SELECT mine.a, z.a FROM MINE JOIN Mine z ON z.a = mine.a",
        "SELECT 1 FROM ord_hdr o WHERE EXISTS (SELECT 1 FROM ord_ln l WHERE l.o_id = o.o_id) AND o_id > ALL (SELECT 0) AND sts NOT LIKE 'a[%]' AND o_id BETWEEN 1 AND 2 AND ship_dt IS NOT NULL AND sts IS DISTINCT FROM 'x'",
        "(SELECT TOP 1 c_id FROM cust_mst) UNION ALL SELECT c_id FROM ord_hdr ORDER BY c_id",
    ] {
        assert!(round_trip(MS, sql, false).is_some(), "{sql}");
    }
}

/// A small deterministic generator of trees, to reach combinations nobody would write by hand.
struct Trees {
    kind: DbKind,
    seed: u64,
}

impl Trees {
    fn pick(&mut self, n: u64) -> u64 {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.seed >> 33) % n
    }

    fn flag(&mut self) -> bool {
        self.pick(2) == 0
    }

    fn name(&mut self) -> Name {
        ["a", "b c", "Select", "x\"y", "x]y", "ü", "c_id", "__c1", "order", "[", "\"", "from", "-- no", "/*"]
            [self.pick(14) as usize]
            .to_string()
    }

    fn text(&mut self) -> String {
        ["", "x", "a'b", "''", "Zoë", "--", "/*", "*/", ";", "\"", "]", "$x$", "{}", "%_", "a  b", "東京"][self.pick(16) as usize]
            .to_string()
    }

    /// A written text with the type the rules gave it, or one a user wrote.
    fn cast_text(&mut self) -> Expr {
        let types = [
            SqlType::Boolean,
            SqlType::Int,
            SqlType::BigInt,
            SqlType::Numeric(Exact::Scale(38, 10)),
            SqlType::Date,
            SqlType::Time(None),
            SqlType::Timestamp(None),
            SqlType::TimestampTz(None),
            SqlType::Interval,
            SqlType::Uuid,
            SqlType::Varchar(Length::Sized(3)),
            SqlType::TimestampTz(Some(3)),
        ];
        let to = types[self.pick(12) as usize];
        let value = Expr::Str { value: self.text(), national: false };
        Expr::Cast { try_: false, expr: Box::new(value), to }
    }

    fn leaf(&mut self) -> Expr {
        let postgres = self.kind == PG;
        match self.pick(8) {
            0 => Expr::Column(vec![self.name()]),
            1 => Expr::Column(vec![self.name(), self.name()]),
            2 => Expr::Column(vec![self.name(), self.name(), self.name()]),
            3 => Expr::Number(["0", "1", "1.5", "2e10", ".5"][self.pick(5) as usize].to_string()),
            // SQL Server text that is not ASCII is only accepted as N'...'.
            4 => {
                let value = self.text();
                let national = !postgres && (self.flag() || !value.is_ascii());
                Expr::Str { value, national }
            }
            5 => Expr::Null,
            6 if postgres => Expr::Bool(self.flag()),
            7 if postgres => match self.pick(4) {
                0 => Expr::Typed(SqlType::Date, self.text()),
                1 => Expr::Typed(SqlType::Timestamp(None), self.text()),
                2 => self.cast_text(),
                _ => Expr::Interval(self.text(), if self.flag() { None } else { Some("day") }),
            },
            _ => Expr::Number("7".to_string()),
        }
    }

    fn boxed(&mut self, depth: u32) -> Box<Expr> {
        Box::new(self.expr(depth))
    }

    fn some(&mut self, depth: u32) -> Option<Box<Expr>> {
        self.flag().then(|| self.boxed(depth))
    }

    fn exprs(&mut self, depth: u32) -> Vec<Expr> {
        (0..1 + self.pick(3)).map(|_| self.expr(depth)).collect()
    }

    fn expr(&mut self, depth: u32) -> Expr {
        if depth == 0 {
            return self.leaf();
        }
        let d = depth - 1;
        let postgres = self.kind == PG;
        match self.pick(24) {
            0 => {
                let common = [
                    BinOp::Add,
                    BinOp::Sub,
                    BinOp::Mul,
                    BinOp::Div,
                    BinOp::Mod,
                    BinOp::Gt,
                    BinOp::Lt,
                    BinOp::GtEq,
                    BinOp::LtEq,
                    BinOp::Eq,
                    BinOp::NotEq,
                    BinOp::And,
                    BinOp::Or,
                ];
                let own = if postgres {
                    [BinOp::Concat, BinOp::Power, BinOp::Match, BinOp::IMatch, BinOp::NotMatch, BinOp::NotIMatch]
                } else {
                    [BinOp::BitAnd, BinOp::BitOr, BinOp::BitXor, BinOp::Add, BinOp::And, BinOp::Or]
                };
                let op = if self.flag() { common[self.pick(13) as usize] } else { own[self.pick(6) as usize] };
                Expr::Binary(self.boxed(d), op, self.boxed(d))
            }
            1 => {
                let op = match self.pick(3) {
                    0 => UnOp::Not,
                    1 => UnOp::Minus,
                    _ if postgres => UnOp::Plus,
                    _ => UnOp::BitNot,
                };
                Expr::Unary(op, self.boxed(d))
            }
            2 => {
                let kinds = [IsKind::Null, IsKind::NotNull, IsKind::True, IsKind::NotTrue, IsKind::False, IsKind::NotFalse];
                let kind = kinds[self.pick(if postgres { 6 } else { 2 }) as usize];
                Expr::Is(self.boxed(d), kind)
            }
            3 => Expr::Distinct { left: self.boxed(d), right: self.boxed(d), negated: self.flag() },
            4 => Expr::Between { expr: self.boxed(d), negated: self.flag(), low: self.boxed(d), high: self.boxed(d) },
            5 => {
                let mut list = self.exprs(d);
                if matches!(list.as_slice(), [Expr::Subquery(_)]) {
                    list.push(Expr::Null);
                }
                Expr::InList { expr: self.boxed(d), negated: self.flag(), list }
            }
            6 => Expr::InQuery { expr: self.boxed(d), negated: self.flag(), query: Box::new(self.query(d)) },
            7 => Expr::Like {
                expr: self.boxed(d),
                negated: self.flag(),
                insensitive: postgres && self.flag(),
                pattern: self.boxed(d),
                escape: self.flag().then(|| "!".to_string()),
            },
            8 => Expr::Quantified { left: self.boxed(d), op: BinOp::GtEq, all: self.flag(), query: Box::new(self.query(d)) },
            9 => Expr::Exists { negated: self.flag(), query: Box::new(self.query(d)) },
            10 => Expr::Subquery(Box::new(self.query(d))),
            11 => Expr::Case { operand: self.some(d), branches: vec![(self.expr(d), self.expr(d))], otherwise: self.some(d) },
            12 => Expr::Cast { try_: !postgres && self.flag(), expr: self.boxed(d), to: SqlType::Decimal(Exact::Scale(10, 2)) },
            13 if !postgres => Expr::Convert {
                try_: self.flag(),
                to: SqlType::NVarchar(Length::Sized(10)),
                expr: self.boxed(d),
                style: self.flag().then(|| "120".to_string()),
            },
            13 => Expr::Extract("month", self.boxed(d)),
            14 => {
                let mut call = plain_call("coalesce", self.exprs(d).into_iter().map(Arg::Expr).collect());
                if self.flag() {
                    call = plain_call("sum", vec![Arg::Expr(self.expr(d))]);
                    call.distinct = self.flag().then_some(true);
                    call.over = self.flag().then(|| Box::new(Over::Spec(self.window(d))));
                }
                Expr::Function(Box::new(call))
            }
            15 => Expr::Substring { expr: self.boxed(d), from: Some(self.boxed(d)), count: Some(self.boxed(d)) },
            16 => {
                let side = [None, Some(TrimSide::Both), Some(TrimSide::Leading), Some(TrimSide::Trailing)];
                let side = side[self.pick(4) as usize];
                Expr::Trim { side, what: self.some(d), expr: self.boxed(d), characters: Vec::new() }
            }
            17 if postgres => Expr::Position { needle: self.boxed(d), hay: self.boxed(d) },
            18 if postgres => {
                Expr::Overlay { expr: self.boxed(d), what: self.boxed(d), from: self.boxed(d), count: self.some(d) }
            }
            19 => Expr::AtTimeZone(self.boxed(d), self.boxed(d)),
            20 => {
                let mut call = plain_call("count", vec![Arg::Star]);
                if postgres && self.flag() {
                    call.filter = Some(self.boxed(d));
                }
                Expr::Function(Box::new(call))
            }
            21 if !postgres => Expr::Function(Box::new(plain_call(
                "datediff",
                vec![Arg::Part("dd"), Arg::Expr(self.expr(d)), Arg::Expr(self.expr(d))],
            ))),
            21 => Expr::Function(Box::new(plain_call("make_interval", vec![Arg::Named(self.name(), self.expr(d))]))),
            _ => self.leaf(),
        }
    }

    fn orders(&mut self, depth: u32) -> Vec<Order> {
        vec![Order {
            expr: self.expr(depth),
            descending: [None, Some(true), Some(false)][self.pick(3) as usize],
            nulls_first: (self.kind == PG && self.flag()).then(|| self.flag()),
        }]
    }

    fn window(&mut self, depth: u32) -> Window {
        Window {
            base: None,
            partition_by: if self.flag() { self.exprs(depth) } else { Vec::new() },
            order_by: if self.flag() { self.orders(depth) } else { Vec::new() },
            frame: self.flag().then(|| Frame {
                units: FrameUnits::Rows,
                start: Bound::Preceding(None),
                end: self.flag().then_some(Bound::Following(Some(2))),
            }),
        }
    }

    fn alias(&mut self) -> Option<Alias> {
        self.flag().then(|| Alias { name: self.name(), columns: if self.flag() { vec![self.name()] } else { Vec::new() } })
    }

    fn factor(&mut self, depth: u32) -> Factor {
        let choice = if depth == 0 { 0 } else { self.pick(3) };
        match choice {
            1 => Factor::Derived {
                lateral: self.kind == PG && self.flag(),
                query: Box::new(self.query(depth - 1)),
                alias: self.alias(),
            },
            2 => Factor::Series {
                lateral: self.kind == PG && self.flag(),
                args: vec![self.expr(depth - 1), self.expr(depth - 1)],
                alias: self.alias(),
            },
            _ => Factor::Table { name: vec![self.name(), self.name()], alias: self.alias() },
        }
    }

    fn from(&mut self, depth: u32) -> From {
        let first = self.factor(depth);
        let joins = (0..self.pick(3))
            .map(|_| {
                let mut kinds = vec![JoinKind::Inner, JoinKind::Left, JoinKind::Right, JoinKind::Full, JoinKind::Cross];
                if self.kind == MS {
                    kinds.extend([JoinKind::CrossApply, JoinKind::OuterApply]);
                }
                let kind = kinds[self.pick(kinds.len() as u64) as usize];
                let on = match kind {
                    JoinKind::Cross | JoinKind::CrossApply | JoinKind::OuterApply => On::None,
                    _ => On::Expr(self.expr(depth.saturating_sub(1))),
                };
                Join { kind, factor: self.factor(depth), on }
            })
            .collect();
        From { first, joins }
    }

    fn select(&mut self, depth: u32) -> Select {
        let postgres = self.kind == PG;
        let d = depth.saturating_sub(1);
        let distinct = match self.pick(4) {
            0 => Distinct::Yes,
            1 => Distinct::All,
            2 if postgres => Distinct::On(self.exprs(d)),
            _ => Distinct::No,
        };
        let top = (!postgres && self.flag()).then(|| Top {
            quantity: Box::new(Expr::Number("5".to_string())),
            percent: self.flag(),
            ties: self.flag(),
        });
        let mut items = vec![Item::Expr { expr: self.expr(d), alias: self.flag().then(|| self.name()) }];
        match self.pick(4) {
            0 => items.push(Item::Star),
            1 => items.push(Item::QualifiedStar(vec![self.name()])),
            _ => {}
        }
        let from = if depth > 0 && self.flag() { vec![self.from(d)] } else { Vec::new() };
        let filter = self.flag().then(|| self.expr(d));
        let group_by = match self.pick(6) {
            0 => self.exprs(d),
            1 => vec![Expr::Rollup(vec![vec![self.leaf()], vec![self.leaf()]])],
            2 => vec![Expr::Cube(vec![vec![self.leaf()]])],
            3 if postgres => vec![Expr::GroupingSets(vec![vec![self.expr(d), self.leaf()], vec![self.leaf()], vec![]])],
            _ => Vec::new(),
        };
        let having = self.flag().then(|| self.expr(d));
        let windows = if !from.is_empty() && self.pick(5) == 0 { vec![(self.name(), self.window(d))] } else { Vec::new() };
        Select { distinct, top, items, from, filter, group_by, having, windows }
    }

    fn body(&mut self, depth: u32) -> Body {
        match if depth == 0 { 0 } else { self.pick(8) } {
            1 => {
                let op = [SetOp::Union, SetOp::Except, SetOp::Intersect][self.pick(3) as usize];
                let quantifier = if op == SetOp::Union && self.flag() { Quantifier::All } else { Quantifier::None };
                let (left, right) = (Box::new(self.body(depth - 1)), Box::new(self.body(depth - 1)));
                Body::Set { op, quantifier, left, right }
            }
            _ => Body::Select(Box::new(self.select(depth))),
        }
    }

    fn query(&mut self, depth: u32) -> Query {
        let d = depth.saturating_sub(1);
        let with = if depth > 1 && self.pick(4) == 0 {
            vec![Cte {
                name: self.name(),
                columns: if self.flag() { vec![self.name()] } else { Vec::new() },
                materialized: self.kind == PG && self.flag(),
                query: self.query(d),
            }]
        } else {
            Vec::new()
        };
        let body = self.body(depth);
        let order_by = if self.pick(3) == 0 { self.orders(d) } else { Vec::new() };
        let number = |text: &str| Box::new(Expr::Number(text.to_string()));
        let limit = (self.kind == PG && self.pick(4) == 0).then(|| number("10"));
        let offset = (self.pick(4) == 0).then(|| number("2"));
        let fetch = (limit.is_none() && offset.is_some() && self.flag()).then(|| Fetch {
            ties: false,
            percent: false,
            quantity: number("3"),
        });
        Query { with, body, order_by, limit, offset, fetch }
    }
}

#[test]
fn generated_trees_read_back_the_same() {
    let mut literals = 0;
    for kind in [PG, MS] {
        for seed in 0..6_000 {
            on_deep_stack(|| {
                let mut trees = Trees { kind, seed: seed * 7 + 1 };
                let tree = trees.query(3);
                let printed = print::print(kind, &tree);
                let statements = Parser::new(dialect(kind))
                    .with_recursion_limit(4_000)
                    .try_with_sql(&printed)
                    .and_then(|mut parser| parser.parse_statements())
                    .unwrap_or_else(|error| panic!("seed {seed} {kind:?}: {error}\n{printed}"));
                let [sqlparser::ast::Statement::Query(query)] = statements.as_slice() else {
                    panic!("seed {seed} {kind:?}: not one query\n{printed}")
                };
                let again = Lowering::new(kind, true)
                    .query(query)
                    .unwrap_or_else(|refusal| panic!("seed {seed} {kind:?}: {}\n{printed}", refusal.reason));
                assert!(tree == again, "seed {seed} {kind:?}\n{printed}\n{tree:#?}\n{again:#?}");
                if kind == PG { literals_are_typed(&printed) } else { 0 }
            })
            .map(|typed| literals += typed)
            .unwrap_or_else(|_| panic!("seed {seed} {kind:?} failed"));
        }
    }
    // The generator does write texts, in many places.
    assert!(literals > 1_000, "{literals}");
}

/// ADR 0004, M4: the wrapper of a run adds no written text, so every one it carries is still the operand of a cast.
#[test]
fn the_wrapper_keeps_every_written_text_typed() {
    let sql = "SELECT c_nm, 'x' AS w FROM cust_mst WHERE c_city = 'a'";
    let inner = crate::check(PG, sql, &allowed(PG, false), &GuardLimits::default()).expect("allowed");
    let wrapped = crate::cut_large_cells(&inner, &[("c_nm", crate::Cut::Text), ("w", crate::Cut::Bytes)]);
    assert_eq!(literals_are_typed(wrapped.as_str()), literals_are_typed(inner.as_str()));
}

/// H-4: the fenced forms read back as the same tree, the fences included.
#[test]
fn r3216_the_fenced_forms_read_back_the_same() {
    for sql in [
        "SELECT x + x AS x FROM (SELECT x + x AS x FROM (SELECT CAST(g AS integer) AS x FROM generate_series(1,1) AS g) AS s0) AS s1",
        "SELECT l.y FROM (SELECT c_id + 1 AS x FROM cust_mst) AS s, LATERAL (SELECT s.x + s.x AS y) AS l",
        "WITH a AS (SELECT upper(c_nm) AS n FROM cust_mst), b AS (SELECT c_id FROM cust_mst) SELECT n || n FROM a, b",
        "SELECT v.a + v.a FROM (VALUES (1 + 1)) AS v(a)",
        "SELECT u.a FROM (SELECT c_id AS a FROM cust_mst UNION ALL SELECT o_id FROM ord_hdr ORDER BY 1) AS u",
        "SELECT s.n FROM ((SELECT c_id + 1 AS n FROM cust_mst OFFSET 2)) AS s",
        "SELECT s.n FROM (SELECT c_id + 1 AS n FROM cust_mst ORDER BY c_id) AS s",
        "SELECT s.n FROM (WITH w AS (SELECT c_id + 1 AS n FROM cust_mst) SELECT n FROM w) AS s",
        "SELECT s.n FROM (SELECT DISTINCT upper(c_nm) AS n FROM cust_mst WHERE c_city = 'x' GROUP BY c_nm) AS s",
    ] {
        let printed = round_trip(PG, sql, false).unwrap_or_else(|| panic!("refused: {sql}"));
        assert!(printed.contains("OFFSET") || printed.contains("MATERIALIZED"), "{sql}\n  as: {printed}");
    }
}
