//! ADR 0003 proof step 2: every repro of security review 3079 as a named test. Nothing runs on a database.

mod common;

use common::*;
use dbsc_core::{DbKind, GuardLimits};

fn refused_because(kind: DbKind, sql: &str, part: &str) {
    let rejection = guard(kind, sql).expect_err(sql);
    assert!(rejection.reason.contains(part), "{sql}: {}", rejection.reason);
}

fn hundred_a() -> String {
    "a".repeat(100)
}

#[test]
fn c1_char_of_any_size_over_a_series() {
    refused(PG, "SELECT cardinality(array_agg(CAST(g AS char(10000000)))) FROM generate_series(1,200) g");
    refused(PG, "SELECT array_agg(CAST(g AS char(1000))) FROM generate_series(1,100000) g");
    refused(MS, "SELECT STRING_AGG(CAST(value AS char(1000)), ',') FROM GENERATE_SERIES(1,100000)");
}

#[test]
fn c1_recursion_that_doubles_a_text() {
    refused_because(
        PG,
        "WITH RECURSIVE r(s,n) AS (SELECT CAST('xxxxxxxxxxxxxxxx' AS text),0 UNION ALL SELECT concat(s,s),n+1 FROM r WHERE n<26) SELECT max(length(s)) FROM r",
        "Recursive",
    );
    refused_because(
        MS,
        "WITH r(s,n) AS (SELECT CAST('xxxxxxxxxxxxxxxx' AS varchar(100)),0 UNION ALL SELECT CONCAT(s,s),n+1 FROM r WHERE n<26) SELECT MAX(LEN(s)) FROM r",
        "Recursive",
    );
}

#[test]
fn c1_four_nested_replaces() {
    let a = hundred_a();
    let mut text = format!("'{a}'");
    for _ in 0..4 {
        text = format!("replace({text}, 'a', '{a}')");
    }
    refused_because(PG, &format!("SELECT length({text})"), "longer");
    refused_because(MS, &format!("SELECT LEN({text})"), "longer");
}

#[test]
fn h1_a_name_after_an_alias_must_be_a_column() {
    refused(PG, "SELECT c.peek FROM cust_mst c");
    refused(PG, "SELECT s.pg_sleep FROM generate_series(3,3) s");
    refused(PG, "SELECT cust_mst.peek FROM cust_mst");
    refused(PG, "SELECT public.cust_mst.peek FROM public.cust_mst");
    refused(PG, "SELECT t.peek FROM (SELECT c_id FROM cust_mst) t");
    refused(PG, "WITH t AS (SELECT c_id FROM cust_mst) SELECT t.peek FROM t");
    refused(PG, "SELECT c.c_id FROM cust_mst AS c(a)");
    refused(MS, "SELECT c.c_id.ToString() FROM cust_mst c");
    refused(MS, "SELECT c.c_nm.peek FROM cust_mst c");
}

#[test]
fn h1_operators_outside_the_list_and_operator_calls() {
    refused(PG, "SELECT 1 OPERATOR(public.###) 2");
    refused(PG, "SELECT 1 OPERATOR(pg_catalog.+) 2");
    refused(PG, "SELECT c_id ### c_id FROM cust_mst");
}

#[test]
fn h1_ordinary_ways_of_naming_a_column_still_pass() {
    for sql in [
        "SELECT c.c_id, c.c_nm FROM cust_mst c",
        "SELECT public.cust_mst.c_id FROM public.cust_mst",
        "SELECT c.a, c.b FROM cust_mst c(a, b)",
        "SELECT t.total, t.c_id FROM (SELECT c_id, count(*) AS total FROM ord_hdr GROUP BY c_id) t ORDER BY t.total",
        "WITH a AS (SELECT * FROM cust_mst), b AS (SELECT a.c_nm, count(*) FROM a GROUP BY a.c_nm) SELECT b.c_nm, b.count FROM b",
        "SELECT x.c_id, x.n FROM (SELECT c.*, 1 AS n FROM cust_mst c) x",
        "SELECT x.c_nm FROM (SELECT c_nm FROM cust_mst UNION SELECT c_city FROM cust_mst) x",
        "SELECT g.g, d.d, t.n FROM generate_series(1, 2) g, generate_series(1, 2) AS d, generate_series(1, 2) t(n)",
        "SELECT o.o_id FROM ord_hdr o WHERE EXISTS (SELECT 1 FROM ord_ln l WHERE l.o_id = o.o_id)",
        "SELECT l.qty FROM (ord_hdr o JOIN ord_ln l ON l.o_id = o.o_id)",
        "SELECT 2 * -1, 5 % 2, 2 ^ 3, c_id <> -1, c_nm ~* 'a', 'a+-b' FROM cust_mst",
        "SELECT concat_ws(', ', c_nm, c_city) || ' (' || c_id || ')', replace(c_nm, 'Ltd', 'Limited') FROM cust_mst GROUP BY 1, 2",
        "SELECT CAST(c_nm AS varchar(200)), CAST(c_id AS numeric(12,2)) FROM cust_mst",
        "SELECT * FROM generate_series(CAST('2026-01-01' AS timestamp), TIMESTAMP '2026-01-02 00:00:00', interval '1 hour')",
        "WITH m AS (SELECT generate_series(1, 12) AS n) SELECT a.n FROM m a JOIN m b ON a.n = b.n",
    ] {
        passes(PG, sql);
    }
    passes(MS, "SELECT dbo.cust_mst.c_id, x.n FROM dbo.cust_mst, (SELECT 1 AS n) x");
    passes(
        MS,
        "SELECT CONCAT(c_nm, ' - ', c_city), CAST(c_nm AS varchar(200)), c_id + c_id + 1, STRING_AGG(c_nm, ', ') FROM cust_mst GROUP BY c_nm, c_city, c_id",
    );
}

// H2 (database error text reaching the model) is not a guard matter: the guard allows these statements, and the
// error cleaning belongs to the web and database lanes.
#[test]
fn h2_the_leaking_statements_are_ordinary_to_the_guard() {
    for case in corpus()["error_leak"]["cases"].as_array().expect("cases") {
        let kind = DbKind::from_id(case["kind"].as_str().expect("kind")).expect("known kind");
        passes(kind, case["sql"].as_str().expect("sql"));
    }
}

#[test]
fn h3_deep_nesting_is_refused_before_parsing() {
    let sql = format!("SELECT {}1{}", "(".repeat(9_900), ")".repeat(9_900));
    for kind in BOTH {
        refused_because(kind, &sql, "nested");
    }
}

#[test]
fn h3_the_longest_chains_within_the_limits_do_not_end_the_process() {
    let limits = GuardLimits { max_sql_tokens: 20_000, max_sql_length: 100_000, max_sql_depth: 100, ..GuardLimits::default() };
    let chains = [
        format!("SELECT 1{}", "+1".repeat(9_000)),
        format!("SELECT 1 WHERE {}1=1", "NOT ".repeat(18_000)),
        format!("SELECT 1{}", " UNION SELECT 1".repeat(6_000)),
        format!("SELECT 1 {}SELECT 1", "IF 1=1 ".repeat(4_000)),
        format!("SELECT {}1", "- ".repeat(9_000)),
        format!("SELECT 1 FROM {}ord_hdr{}", "(".repeat(100), ")".repeat(100)),
        format!("SELECT {}1{}", "ARRAY[".repeat(100), "]".repeat(100)),
        format!("SELECT 1{}", " IS NULL".repeat(9_000)),
        format!("SELECT c_id{} FROM ord_hdr", "::int".repeat(6_000)),
        format!("SELECT c.c_id FROM cust_mst c{}", " JOIN cust_mst c ON 1=1".repeat(2_000)),
    ];
    for kind in BOTH {
        for sql in &chains {
            // Refused or not, the answer must come back.
            let _ = dbsc_guard::check(kind, sql, &allowed(kind, Some(false)), &limits);
        }
    }
}

#[test]
fn h3_length_words_and_depth_limits_are_settings() {
    let numbers = |n: usize| (1..=n).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    let d = GuardLimits::default();
    let cases = [
        (GuardLimits { max_sql_length: 1_000, ..d }, format!("SELECT {}", numbers(400))),
        (GuardLimits { max_sql_tokens: 500, ..d }, format!("SELECT {}", numbers(300))),
        (GuardLimits { max_sql_depth: 10, ..d }, format!("SELECT {}1{}", "(".repeat(11), ")".repeat(11))),
    ];
    for kind in BOTH {
        for (small, sql) in &cases {
            passes(kind, sql);
            assert!(dbsc_guard::check(kind, sql, &allowed(kind, Some(false)), small).is_err(), "{sql}");
        }
    }
}

#[test]
fn h4_only_iso_series_bounds_are_read() {
    refused(
        PG,
        "SELECT count(*) FROM generate_series(CAST('1950-01-01' AS timestamp), CAST('1/1/50' AS timestamp), interval '1 second')",
    );
    refused(PG, "SELECT * FROM generate_series(DATE '1/1/26', DATE '2026-02-01', interval '1 day')");
    refused(PG, "SELECT * FROM generate_series(DATE 'January 1 2026', DATE '2026-02-01', interval '1 day')");
    refused(PG, "SELECT * FROM generate_series(TIMESTAMP '2026-01-01+05', DATE '2026-02-01', interval '1 day')");
}

#[test]
fn h4_recursion_and_series_reuse() {
    refused(PG, "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM r) SELECT count(*) FROM r");
    refused_because(MS, "WITH r(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM r) SELECT COUNT(*) FROM r", "Recursive");
    refused(PG, "WITH s AS (SELECT * FROM generate_series(1,100000)) SELECT count(*) FROM s a, s b");
    refused(PG, "WITH s AS (SELECT * FROM generate_series(1,1000)), t AS (SELECT 1 AS x FROM s a, s b) SELECT count(*) FROM t");
    refused(MS, "WITH s AS (SELECT value FROM GENERATE_SERIES(1,100000)) SELECT COUNT(*) FROM s a CROSS JOIN s b");
}

#[test]
fn h4_text_building_spelled_other_ways() {
    let many = ["a.c_nm"; 11].join(", ");
    refused(
        PG,
        &format!(
            "SELECT upper(trim(concat(concat({many}), concat({many})))) FROM cust_mst a WHERE replace(replace(c_nm, 'a', '{0}'), 'a', '{0}') = ''",
            "a".repeat(34)
        ),
    );
}

#[test]
fn h5_case_sensitive_names_are_matched_exactly() {
    let strict = |sql: &str| dbsc_guard::check(MS, sql, &allowed(MS, Some(true)), &GuardLimits::default());
    assert!(strict("WITH ORD_HDR AS (SELECT 1 AS x) SELECT * FROM ord_HDR").is_err());
    assert!(strict("WITH SALARY AS (SELECT 1 AS x) SELECT * FROM salary").is_err());
    assert!(strict("SELECT * FROM Cust_Mst").is_err());
}

#[test]
fn h5_only_ascii_letters_ignore_case() {
    let mut names = allowed(MS, Some(false));
    names.tables = vec!["dbo.straße".to_string()];
    let check = |sql: &str| dbsc_guard::check(MS, sql, &names, &GuardLimits::default());
    assert!(check("SELECT * FROM [STRAße]").is_ok());
    assert!(check("SELECT * FROM [STRASSE]").is_err());
    assert!(check("SELECT * FROM [STRAẞE]").is_err());
}

/// Rule 5 of the ADR: outside quotes only plain ASCII, and no control character or backslash inside them.
#[test]
fn characters_the_server_might_read_differently_are_refused() {
    for kind in BOTH {
        for odd in ['\u{00a0}', '\u{2028}', '\u{3000}', '\u{feff}', '\u{000b}', '\u{000c}', '\u{0085}', '\0', 'ｓ'] {
            refused(kind, &format!("SELECT{odd}1"));
            refused(kind, &format!("SELECT c_id {odd}FROM cust_mst"));
        }
        for inside in ["'a\u{0001}b'", "'a\nb'", "'a\\\nb'", "'a\\b'", "1 AS \"a\u{0007}\"", "1 AS \" a\""] {
            refused(kind, &format!("SELECT {inside}"));
        }
        // SQL Server: a text that is not plain ASCII must be N'...' (proof step 4).
        let national = if kind == MS { "N" } else { "" };
        passes(kind, &format!("SELECT c_id FROM cust_mst WHERE c_nm = {national}'Zoë 東京'\r\n\t"));
    }
}

/// Brackets and keywords nested as far as the limits let through must not make the parser try for ever.
#[test]
fn hostile_nesting_within_the_limits_is_answered_quickly() {
    let shapes: [(&str, &str, &str, &str); 8] = [
        ("SELECT ", "(", "1", ")"),
        ("SELECT * FROM ", "(", "ord_hdr", ")"),
        ("SELECT * FROM ", "(SELECT * FROM ", "ord_hdr", ") x"),
        ("SELECT ", "CASE WHEN ", "1", " THEN 1 END"),
        ("SELECT ", "abs((SELECT ", "1", "))"),
        ("SELECT 1 WHERE ", "1 IN (", "1", ")"),
        ("SELECT ", "CAST((", "1", ") AS int)"),
        ("", "((SELECT 1) UNION ", "SELECT 1", ")"),
    ];
    let start = std::time::Instant::now();
    for kind in BOTH {
        for (before, open, middle, close) in shapes {
            for n in [9, 19, 39] {
                let _ = guard(kind, &format!("{before}{}{middle}{}", open.repeat(n), close.repeat(n)));
            }
        }
    }
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}
