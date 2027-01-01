//! The reference's `GuardTests` (and the guard parts of `SecurityTests`), table by table. Nothing runs on a database.

mod common;

use common::*;
use dbsc_core::{GuardLimits, SafeSql};

#[test]
fn tricks_are_rejected() {
    let postgres = [
        // WITH names must not open a door to a real table of the same name.
        "SELECT * FROM secret_table WHERE EXISTS (WITH secret_table AS (SELECT 1) SELECT 1 FROM secret_table)",
        "WITH secret_table AS (SELECT * FROM secret_table) SELECT * FROM secret_table",
        "WITH a AS (SELECT * FROM b), b AS (SELECT 1 AS x) SELECT * FROM a",
        "SELECT * FROM (WITH x AS (SELECT 1) SELECT * FROM x) q, x",
        // Case folding, other schemas, catalogs reached without a schema.
        "SELECT * FROM \"ORD_HDR\"",
        "SELECT * FROM other.ord_hdr",
        "SELECT * FROM shop.public.ord_hdr",
        "SELECT * FROM pg_stat_activity",
        "SELECT pg_catalog.pg_sleep(1)",
        "SELECT \"PG_SLEEP\"(1)",
        "SELECT 'pg_authid'::regclass",
        "SELECT repeat('a', 1000000000)",
        "SELECT current_user FROM ord_hdr WHERE pg_sleep(1) IS NULL",
        "SELECT c_id FROM ord_hdr ORDER BY pg_sleep(1)",
        "SELECT c_id FROM ord_hdr LIMIT (SELECT pg_sleep(1))",
        // Text the app and the server might read differently.
        "SELECT 1 /* /* */ ; DELETE FROM ord_hdr -- */",
        "SELECT c_id FROM ord_hdr -- hidden",
        "SELECT E'a\\'b'",
        "SELECT $$x$$",
        "TABLE ord_hdr",
        "VALUES (1)",
        "",
    ];
    let sql_server = [
        "SELECT 1 DELETE FROM ord_hdr",
        "SELECT 1 GO SELECT 2",
        "WITH secret_table AS (SELECT 1 AS a) SELECT * FROM dbo.secret_table",
        "SELECT dbo.f(c_id) FROM ord_hdr",
        "SELECT CURRENT_USER",
        "SELECT @@VERSION",
        "SELECT * FROM ord_hdr FOR XML AUTO",
        "SELECT * FROM ord_hdr OPTION (MAXRECURSION 0)",
        "SELECT NEXT VALUE FOR s",
        "SELECT * FROM #temp",
        "SELECT * FROM ord_hdr CROSS APPLY OPENJSON(sts) j",
        "",
    ];
    postgres.iter().for_each(|sql| refused(PG, sql));
    sql_server.iter().for_each(|sql| refused(MS, sql));
}

#[test]
fn ordinary_report_queries_are_allowed() {
    for sql in [
        "SELECT ORD_HDR.o_id FROM Public.Ord_Hdr;",
        "SELECT c.c_city, round(sum(l.qty * l.rate * (1 - l.disc_pct / 100))::numeric, 2) AS sales FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id LEFT JOIN cust_mst c ON c.c_id = o.c_id WHERE o.sts <> 'C' AND o.o_dt >= date_trunc('month', current_date) - interval '1 month' AND o.o_dt < date_trunc('month', CURRENT_DATE) GROUP BY c.c_city ORDER BY 2 DESC NULLS LAST",
        "SELECT to_char(o_dt, 'YYYY-MM') AS m, extract(year FROM o_dt), count(DISTINCT c_id), coalesce(max(ship_dt) - min(o_dt), 0) FROM ord_hdr WHERE ship_dt IS NOT NULL AND sts IN ('S','R') AND o_dt BETWEEN DATE '2026-01-01' AND '2026-12-31' GROUP BY 1, 2",
    ] {
        passes(PG, sql);
    }
    for sql in [
        "SELECT TOP 5 c.c_city, CAST(SUM(l.qty * l.rate * (1 - l.disc_pct / 100.0)) AS decimal(12,2)) AS sales FROM dbo.ord_ln l INNER JOIN ord_hdr o ON o.o_id = l.o_id LEFT JOIN CUST_MST c ON c.c_id = o.c_id WHERE o.sts <> 'C' AND o.o_dt >= DATEADD(month, DATEDIFF(month, 0, GETDATE()) - 1, 0) GROUP BY c.c_city ORDER BY sales DESC",
        "SELECT FORMAT(o_dt, 'yyyy-MM') AS m, MONTH(o_dt), COUNT(*), ISNULL(AVG(DATEDIFF(day, o_dt, ship_dt) * 1.0), 0) FROM ord_hdr WHERE sts IN ('S','R') GROUP BY FORMAT(o_dt, 'yyyy-MM'), MONTH(o_dt)",
    ] {
        passes(MS, sql);
    }
}

/// The walk must reach every place an expression can sit.
#[test]
fn nothing_hides_anywhere_in_the_tree() {
    let places = [
        "SELECT {} FROM ord_hdr",
        "SELECT 1 FROM ord_hdr WHERE {} IS NULL",
        "SELECT 1 FROM ord_hdr GROUP BY {}",
        "SELECT 1 FROM ord_hdr GROUP BY c_id HAVING {} IS NULL",
        "SELECT 1 FROM ord_hdr ORDER BY {}",
        "SELECT 1 FROM ord_hdr o JOIN ord_ln l ON {} IS NULL",
        "SELECT CASE WHEN {} IS NULL THEN 1 END",
        "SELECT CASE WHEN 1=1 THEN 1 ELSE {} END",
        "SELECT coalesce(1, {})",
        "SELECT sum({}) FROM ord_hdr",
        "SELECT sum(c_id) OVER (PARTITION BY {}) FROM ord_hdr",
        "SELECT sum(c_id) OVER (ORDER BY {}) FROM ord_hdr",
        "SELECT CAST({} AS int)",
        "SELECT 1 + abs({})",
        "SELECT 1 WHERE 1 IN (1, {})",
        "SELECT 1 WHERE {} BETWEEN 1 AND 2",
        "SELECT 1 WHERE 'a' LIKE {}",
        "SELECT substring({} from 1 for 2)",
        "SELECT trim({})",
        "SELECT extract(year from {})",
        "SELECT c_id FROM ord_hdr UNION SELECT {}",
        "SELECT * FROM (SELECT {}) x",
        "WITH x AS (SELECT {}) SELECT * FROM x",
        "SELECT 1 WHERE EXISTS (SELECT {})",
        "SELECT (SELECT {})",
    ];
    // Each place really is allowed with something harmless in it, so a refusal below is about what is hidden.
    for place in places {
        passes(PG, &place.replace("{}", "current_date"));
        for hidden in ["pg_sleep(1)", "(SELECT x FROM secret_table)"] {
            refused(PG, &place.replace("{}", hidden));
        }
    }
    let t_sql = [
        "SELECT {} FROM ord_hdr",
        "SELECT TOP ({}) o_id FROM ord_hdr",
        "SELECT 1 FROM ord_hdr WHERE {} IS NULL",
        "SELECT 1 FROM ord_hdr GROUP BY {}",
        "SELECT 1 FROM ord_hdr GROUP BY c_id HAVING {} IS NULL",
        "SELECT 1 FROM ord_hdr GROUP BY ROLLUP({})",
        "SELECT o_id FROM ord_hdr ORDER BY {}",
        "SELECT o_id FROM ord_hdr ORDER BY o_id OFFSET {} ROWS",
        "SELECT 1 FROM ord_hdr o JOIN ord_ln l ON {} IS NULL",
        "SELECT 1 FROM ord_hdr o CROSS APPLY (SELECT {} AS x) a",
        "SELECT CASE {} WHEN 1 THEN 1 END",
        "SELECT CASE WHEN 1=1 THEN 1 ELSE {} END",
        "SELECT COALESCE(1, {})",
        "SELECT SUM({}) FROM ord_hdr",
        "SELECT SUM(c_id) OVER (PARTITION BY {}) FROM ord_hdr",
        "SELECT SUM(c_id) OVER w FROM ord_hdr WINDOW w AS (ORDER BY {})",
        "SELECT STRING_AGG(sts, ',') WITHIN GROUP (ORDER BY {}) FROM ord_hdr",
        "SELECT CAST({} AS int)",
        "SELECT TRY_CONVERT(int, {})",
        "SELECT IIF({} IS NULL, 1, 2)",
        "SELECT DATEADD(day, {}, o_dt) FROM ord_hdr",
        "SELECT 1 WHERE 'a' LIKE {}",
        "SELECT SUBSTRING({}, 1, 2)",
        "SELECT TRIM({})",
        "SELECT {} AT TIME ZONE 'UTC'",
        "SELECT * FROM (VALUES ({})) v(a)",
        "SELECT o_id FROM ord_hdr UNION SELECT {}",
        "WITH x AS (SELECT {} AS a) SELECT * FROM x",
        "SELECT 1 WHERE EXISTS (SELECT {})",
        "SELECT (SELECT {})",
        "SELECT 1 WHERE 1 >= ANY (SELECT {})",
    ];
    for place in t_sql {
        passes(MS, &place.replace("{}", "1"));
        for hidden in ["OBJECT_ID('x')", "(SELECT x FROM secret_table)", "dbo.f(1)", "@@VERSION"] {
            refused(MS, &place.replace("{}", hidden));
        }
    }
}

#[test]
fn rejections_say_whether_another_attempt_is_allowed() {
    let cases = [
        // A disallowed function or construct inside a read-only SELECT: the model may try another way.
        (PG, "SELECT regexp_replace(c_nm, 'a', 'b') FROM cust_mst", true),
        (PG, "SELECT c_id FROM cust_mst WHERE c_nm SIMILAR TO 'a'", true),
        (PG, "SELECT format('%s', c_nm) FROM cust_mst", true),
        (PG, "SELECT * FROM unnest(ARRAY[1]) x", true),
        (PG, "SELECT count(*) FROM generate_series(1, 10000000000)", true),
        (PG, "SELECT 1 -- note", true),
        (PG, "SELECT '$'", true),
        (MS, "SELECT * FROM STRING_SPLIT('a', ',')", true),
        (MS, "SELECT REPLICATE('a', 5)", true),
        (MS, "SELECT * FROM GENERATE_SERIES(1, 10000000000)", true),
        // Unsafe by intent: final, never sent back.
        (PG, "SELECT nextval('s')", false),
        (PG, "SELECT set_config('a','b',false)", false),
        (PG, "SELECT pg_read_file('/etc/passwd')", false),
        (PG, "SELECT lo_import('/etc/passwd')", false),
        (PG, "SELECT * FROM dblink('x','y') AS t(a int)", false),
        (PG, "SELECT * FROM pg_catalog.pg_authid", false),
        (PG, "SELECT * FROM information_schema.tables", false),
        (PG, "WITH d AS (DELETE FROM ord_hdr RETURNING *) SELECT * FROM d", false),
        (PG, "SELECT * FROM ord_hdr FOR UPDATE", false),
        (PG, "SELECT * INTO x FROM ord_hdr", false),
        (PG, "SELECT 1; DELETE FROM ord_hdr", false),
        (PG, "DELETE FROM ord_hdr -- tidy", false),
        (PG, "SELECT regexp_replace(c_nm, 'a', 'b'), pg_sleep(1) FROM cust_mst", false),
        (MS, "SELECT * FROM OPENROWSET('a','b','c')", false),
        (MS, "SELECT * FROM ord_hdr WITH (NOLOCK)", false),
        (MS, "SELECT * FROM srv.db.dbo.ord_hdr", false),
        (MS, "SELECT * FROM sys.sql_logins", false),
        (MS, "SELECT NEXT VALUE FOR s", false),
        (MS, "SELECT REPLICATE('a', 5), @@VERSION", false),
        (MS, "SELECT * INTO x FROM ord_hdr", false),
        // Only parse errors and unknown names are worth a repair.
        (PG, "SELEC 1", true),
        (PG, "SELECT * FROM nope", true),
        (PG, "SELECT pg_sleep(1)", false),
        (PG, "DELETE FROM ord_hdr", false),
        (MS, "SELECT * FROM nope", true),
        (MS, "DELETE FROM ord_hdr", false),
    ];
    for (kind, sql, fixable) in cases {
        let rejection = guard(kind, sql).expect_err(sql);
        assert_eq!(rejection.fixable, fixable, "{kind:?} {sql}: {}", rejection.reason);
    }
}

#[test]
fn the_longest_series_is_a_setting() {
    for (kind, sql) in [
        (PG, "SELECT * FROM generate_series(1, 51)"),
        (PG, "SELECT * FROM generate_series(DATE '2026-01-01', DATE '2026-03-01', INTERVAL '1 day')"),
        (MS, "SELECT * FROM GENERATE_SERIES(1, 51)"),
    ] {
        passes(kind, sql);
        let small = GuardLimits { max_series_length: 50, ..GuardLimits::default() };
        assert!(dbsc_guard::check(kind, sql, &allowed(kind, Some(false)), &small).is_err(), "{sql}");
    }
}

#[test]
fn unknown_name_rule_refuses_to_run() {
    let rejection = dbsc_guard::check(MS, "SELECT c_id FROM cust_mst", &allowed(MS, None), &GuardLimits::default())
        .expect_err("no name rule");
    assert!(!rejection.fixable);
    assert!(rejection.reason.contains("connection"), "{}", rejection.reason);
}

/// The check before a run compares these with the database, so a changed type does not go unseen (C-2).
#[test]
fn the_tables_read_carry_the_catalog_types() {
    let typed = |columns: &[(&str, &str)]| columns.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect::<Vec<_>>();
    let mut catalog = allowed(PG, None);
    let limits = GuardLimits::default();
    let read = dbsc_guard::check(PG, "SELECT c_id FROM cust_mst", &catalog, &limits).expect("allowed");
    let mut expected = vec![("c_id", "integer"), ("c_nm", "character varying(60)"), ("c_city", "character varying(60)")];
    expected.extend(common::C3_COLUMNS);
    assert_eq!(read.tables()[0].columns, typed(&expected));
    // A catalog without a type for a column says so with an empty text, which no database gives.
    catalog.types.clear();
    let read = dbsc_guard::check(PG, "SELECT c_id FROM cust_mst AS c (a)", &catalog, &limits).expect("allowed");
    assert!(read.tables()[0].columns.iter().all(|(_, t)| t.is_empty()));
}

#[test]
fn only_the_printed_text_can_be_executed() {
    let printed: SafeSql = guard(PG, "select  C_ID   from CUST_MST where c_nm='a''b'").expect("allowed");
    assert_eq!(printed.as_str(), "SELECT \"c_id\" FROM \"public\" . \"cust_mst\" WHERE ( \"c_nm\" = CAST ( 'a''b' AS TEXT ) )");
    assert_eq!(passes(MS, "select C_Id from Cust_Mst c"), "SELECT [C_Id] FROM [dbo] . [cust_mst] AS [c]");
    // Plain PostgreSQL functions are written with their schema; syntax words stay bare.
    assert_eq!(passes(PG, "SELECT COALESCE(abs(-1), 2)"), "SELECT coalesce ( pg_catalog . abs ( ( - ( 1 ) ) ) , 2 )");
    // WITH queries are printed under generated names and aliased back.
    assert_eq!(
        passes(MS, "WITH Mine AS (SELECT c_id FROM cust_mst) SELECT * FROM mine"),
        "WITH [__c1] AS ( SELECT [c_id] FROM [dbo] . [cust_mst] ) SELECT * FROM [__c1] AS [mine]"
    );
    // On a database that ignores case, a WITH query reading its own name is recursion.
    refused(MS, "WITH Cust_Mst AS (SELECT c_id FROM cust_mst) SELECT * FROM Cust_Mst");
}

/// The printer brackets what the parser read. Where the parser binds differently from the server, the statement is
/// refused, so that a printed statement never means something else than the written one.
#[test]
fn an_order_the_server_reads_differently_needs_brackets() {
    for sql in ["SELECT -2 ^ 2", "SELECT true = 'a' ~ 'b'", "SELECT 'a' ~ 'a' || 'b'"] {
        refused(PG, sql);
    }
    for sql in ["SELECT 1 & 2 + 3", "SELECT 1 | 2 & 3", "SELECT 1 | 2 ^ 3"] {
        refused(MS, sql);
    }
    assert_eq!(passes(PG, "SELECT (-2) ^ 2"), "SELECT ( ( - ( 2 ) ) ^ 2 )");
    assert_eq!(passes(PG, "SELECT true = ('a' ~ 'b')"), "SELECT ( TRUE = ( CAST ( 'a' AS TEXT ) ~ CAST ( 'b' AS TEXT ) ) )");
    assert_eq!(passes(MS, "SELECT (1 & 2) + 3"), "SELECT ( ( 1 & 2 ) + 3 )");
    assert_eq!(passes(MS, "SELECT 1 + 2 * 3 - 4"), "SELECT ( ( 1 + ( 2 * 3 ) ) - 4 )");
    assert_eq!(
        passes(PG, "SELECT 'a' || 1 + 2 = 'a3' AND NOT 1 = 2 OR 1 IS NULL"),
        "SELECT ( ( ( ( CAST ( 'a' AS TEXT ) || CAST ( ( 1 + 2 ) AS TEXT ) ) = CAST ( 'a3' AS TEXT ) ) AND ( NOT ( ( 1 = 2 ) ) ) ) OR ( ( 1 ) IS NULL ) )"
    );
}

/// Proof step 4: SQL Server turns a plain literal into the database's code page (`'Ā'` comes back as `'A'`), and the
/// guard does not know that code page.
#[test]
fn sql_server_text_that_is_not_ascii_needs_n() {
    for sql in [
        "SELECT '\u{100}'",
        "SELECT 'Zoë'",
        "SELECT c_id FROM cust_mst WHERE c_nm = '東京'",
        "SELECT c_id FROM cust_mst WHERE c_nm LIKE 'a%' ESCAPE '€'",
        "SELECT o_dt AT TIME ZONE 'ＵＴＣ' FROM ord_hdr",
    ] {
        refused(MS, sql);
    }
    assert_eq!(passes(MS, "SELECT N'\u{100}東京😀'"), "SELECT N'\u{100}東京😀'");
    assert_eq!(passes(MS, "SELECT 'plain ~' AS [Ā]"), "SELECT 'plain ~' AS [Ā]");
    passes(PG, "SELECT '東京'");
}

/// Proof step 4: SQL Server does not give U+FFFF back in a name.
#[test]
fn sql_server_names_may_not_hold_u_ffff() {
    refused(MS, "SELECT 1 AS [x\u{ffff}]");
    refused(MS, "SELECT 1 AS 'x\u{ffff}'");
    refused(MS, "WITH [\u{ffff}] AS (SELECT 1 AS a) SELECT a FROM [\u{ffff}]");
    passes(MS, "SELECT N'\u{ffff}'");
    passes(PG, "SELECT 1 AS \"x\u{ffff}\"");
}

/// Proof step 4: SQL Server reads `a + t AT TIME ZONE z` as `(a + t) AT TIME ZONE z`, the parser does not.
#[test]
fn sql_server_time_zone_beside_arithmetic_needs_brackets() {
    for sql in ["SELECT NULL + NULL AT TIME ZONE 'UTC'", "SELECT o_dt + 1 AT TIME ZONE 'UTC' FROM ord_hdr"] {
        refused(MS, sql);
    }
    passes(MS, "SELECT (o_dt + 1) AT TIME ZONE 'UTC' FROM ord_hdr");
    passes(MS, "SELECT o_dt AT TIME ZONE 'UTC' AT TIME ZONE 'UTC' FROM ord_hdr");
    passes(MS, "SELECT 1 FROM ord_hdr WHERE o_dt AT TIME ZONE 'UTC' > o_dt");
}

/// Proof step 4: PostgreSQL does not chain these at all, so the guard does not pick a reading for them.
#[test]
fn chains_postgres_does_not_read_need_brackets() {
    for sql in [
        "SELECT 2 <> 2 = NULL",
        "SELECT 1 < 2 < 3",
        "SELECT 1 = ANY (SELECT 1) = true",
        "SELECT 1 IS DISTINCT FROM 2 IS NULL",
        "SELECT 1 IS NOT DISTINCT FROM 2 IS NOT TRUE",
        "SELECT 1 BETWEEN now() AT TIME ZONE 'UTC' AND 2",
        "SELECT 1 NOT BETWEEN 1 + now() AT TIME ZONE 'UTC' AND 2",
    ] {
        refused(PG, sql);
    }
    passes(PG, "SELECT (1 < 2) = true, (1 IS DISTINCT FROM 2) IS NULL, 1 IS NULL IS NOT TRUE");
    passes(PG, "SELECT 1 BETWEEN (now() AT TIME ZONE 'UTC') AND now() AT TIME ZONE 'UTC'");
}

/// Proof step 4: SQL Server takes no ORDER BY inside a side of UNION, EXCEPT or INTERSECT.
#[test]
fn sql_server_order_by_inside_a_union_side_is_refused() {
    refused(MS, "(SELECT TOP 1 c_id FROM cust_mst ORDER BY c_id) UNION ALL SELECT c_id FROM ord_hdr ORDER BY c_id");
    refused(MS, "SELECT c_id FROM ord_hdr UNION (SELECT c_id FROM cust_mst ORDER BY c_id OFFSET 0 ROWS)");
    passes(MS, "(SELECT TOP 1 c_id FROM cust_mst) UNION ALL SELECT c_id FROM ord_hdr ORDER BY c_id");
    passes(PG, "(SELECT c_id FROM cust_mst ORDER BY c_id LIMIT 1) UNION ALL SELECT c_id FROM ord_hdr");
}
