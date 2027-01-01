//! Security re-check A5: H-4, M-2 other forms and L-5 by name. Every form is at a small size and only the
//! guard and its printed text are tested. Nothing here runs on a database; the resource shapes must never be run on one.

mod common;

use common::{BOTH, MS, PG, allowed, guard, passes};
use dbsc_core::{DbKind, GuardLimits};

#[track_caller]
fn refused_as(kind: DbKind, sql: &str, words: &str) {
    match guard(kind, sql) {
        Ok(printed) => panic!("{kind:?} allowed: {sql}\n  as: {}", printed.as_str()),
        Err(rejection) => assert!(rejection.reason.contains(words), "{kind:?} {sql}: {}", rejection.reason),
    }
}

/// The printed text, with the number of fences of each kind it must hold.
#[track_caller]
fn fenced(sql: &str, offsets: usize, materialized: usize) -> String {
    let printed = passes(PG, sql);
    assert_eq!(printed.matches("OFFSET 0 ROWS").count(), offsets, "{sql}\n  as: {printed}");
    assert_eq!(printed.matches("AS MATERIALIZED (").count(), materialized, "{sql}\n  as: {printed}");
    printed
}

const SERIES: &str = "SELECT CAST(g AS integer) AS x FROM generate_series(1,1) AS g";
const PARTS: &str = "more than 20,000 parts";
const ROW: &str = "one row";
const HELD: &str = "expressions of";

// ---------------------------------------------------------------- H-4 (a), (b): copies the server makes of a column

/// Form (a): every level uses the column of the level below ten times.
fn levels(n: usize) -> String {
    let ten = ["x"; 10].join("+");
    (0..n).fold(SERIES.to_string(), |inner, i| format!("SELECT {ten} AS x FROM ({inner}) AS s{i}"))
}

#[test]
fn r3216_h4_computed_sub_queries_are_fenced() {
    // Three levels over the series: each of the three sub-queries ends in OFFSET 0.
    fenced(&levels(3), 3, 0);
    // Form (b): a chain over a written text.
    fenced(
        "SELECT greatest(x, x, x) FROM (SELECT upper(concat(CAST(g AS text), 'abc')) AS x \
         FROM generate_series(1,1) AS g) AS s",
        1,
        0,
    );
    fenced(&format!("SELECT l.y FROM ({SERIES}) AS s, LATERAL (SELECT s.x + s.x AS y) AS l"), 2, 0);
    fenced("SELECT s.x FROM cust_mst c CROSS JOIN LATERAL (SELECT c.c_id + 1 AS x) AS s", 1, 0);
    fenced("SELECT v.a + v.a FROM (VALUES (1 + 1)) AS v(a)", 1, 0);
    fenced("SELECT u.a + u.a FROM (SELECT c_id AS a FROM cust_mst UNION ALL SELECT o_id FROM ord_hdr) AS u", 1, 0);
    // A merged column of a join is computed by the server.
    fenced("SELECT s.o_id FROM (SELECT o_id FROM ord_hdr FULL JOIN ord_ln USING (o_id)) AS s", 1, 0);
    fenced("SELECT s.y FROM cust_mst c, LATERAL (SELECT c.c_id AS y) AS s", 1, 0);
    // Also inside an expression's sub-query, and inside a WITH query.
    fenced("SELECT 1 WHERE 2 IN (SELECT a FROM (SELECT c_id + 1 AS a FROM cust_mst) AS s)", 1, 0);
}

#[test]
fn r3216_h4_computed_with_queries_are_materialized() {
    fenced(&format!("WITH a AS ({SERIES}), b AS (SELECT x + x + x AS x FROM a) SELECT x + x FROM b"), 0, 2);
    fenced("WITH a AS (SELECT upper(c_nm) AS n FROM cust_mst) SELECT n || n FROM a", 0, 1);
    fenced("SELECT (WITH a AS (SELECT c_id + 1 AS n FROM cust_mst) SELECT max(n) FROM a) AS m", 0, 1);
    // A plain WITH query over a computed sub-query: the sub-query is fenced, the WITH query needs none.
    fenced("WITH a AS (SELECT s.n FROM (SELECT c_id + 1 AS n FROM cust_mst) AS s) SELECT n FROM a", 1, 0);
}

#[test]
fn r3216_h4_plain_and_already_limited_sub_queries_stay_as_written() {
    for sql in [
        "SELECT s.c_id FROM (SELECT c_id FROM cust_mst) AS s",
        "SELECT * FROM (SELECT * FROM cust_mst) AS s",
        "SELECT s.n FROM (SELECT c.c_nm AS n FROM cust_mst c WHERE c.c_id > 1) AS s",
        "WITH a AS (SELECT c_id, c_nm FROM cust_mst) SELECT c_nm FROM a",
        "SELECT c_id + 1 AS n FROM cust_mst",
    ] {
        fenced(sql, 0, 0);
    }
    fenced("SELECT s.n FROM (SELECT c_id + 1 AS n FROM cust_mst LIMIT 5) AS s", 0, 0);
    fenced("SELECT s.n FROM (SELECT c_id + 1 AS n FROM cust_mst OFFSET 0) AS s", 1, 0);
    let printed = fenced("SELECT s.n FROM ((SELECT c_id + 1 AS n FROM cust_mst OFFSET 2)) AS s", 0, 0);
    assert_eq!(printed.matches("OFFSET").count(), 1, "{printed}");
}

#[test]
fn r3216_h4_the_sub_query_of_a_table_with_hidden_columns_has_no_fence() {
    let mut hidden = allowed(PG, Some(false));
    let mut catalog = hidden.columns.as_ref().expect("columns")["public.cust_mst"].clone();
    catalog.push("c_seg".into());
    hidden.catalog.insert("public.cust_mst".into(), catalog);
    let printed = dbsc_guard::check(PG, "SELECT c_nm FROM cust_mst", &hidden, &GuardLimits::default()).expect("allowed");
    assert!(printed.as_str().contains("FROM ( SELECT"), "{}", printed.as_str());
    assert!(!printed.as_str().contains("OFFSET"), "{}", printed.as_str());
}

#[test]
fn r3216_h4_sql_server_is_printed_as_before_and_materialized_cannot_be_written() {
    for sql in [
        "SELECT s.n + s.n FROM (SELECT c_id + 1 AS n FROM cust_mst) AS s",
        "WITH a AS (SELECT c_id + 1 AS n FROM cust_mst) SELECT n + n FROM a",
    ] {
        let printed = passes(MS, sql);
        assert!(!printed.contains("OFFSET") && !printed.contains("MATERIALIZED"), "{printed}");
    }
    for kind in BOTH {
        refused_as(kind, "WITH a AS MATERIALIZED (SELECT 1 AS n) SELECT n FROM a", "");
        refused_as(kind, "WITH a AS NOT MATERIALIZED (SELECT 1 AS n) SELECT n FROM a", "");
    }
}

// ---------------------------------------------------------------- H-4 (c): BETWEEN writes its tested value twice

#[test]
fn r3216_h4_between_inside_the_tested_value_of_between_is_weighed() {
    // No longer refused for what is in it. Every level doubles, and the weight ends it.
    let form = "((CAST(g AS integer) > 0) BETWEEN false AND true) BETWEEN false AND true";
    passes(PG, &format!("SELECT 1 FROM generate_series(1,1) AS g WHERE {form}"));
    for tested in [
        "(c_id BETWEEN 1 AND 2)",
        "(c_id NOT BETWEEN 1 AND 2)",
        "(NOT (c_id BETWEEN 1 AND 2))",
        "CASE WHEN c_id BETWEEN 1 AND 2 THEN 1 ELSE 0 END",
        "coalesce(c_id BETWEEN 1 AND 2, false)",
        "(SELECT max(o_id) FROM ord_hdr WHERE o_id BETWEEN 1 AND 2)",
    ] {
        passes(PG, &format!("SELECT c_id FROM cust_mst WHERE {tested} BETWEEN 0 AND 1"));
    }
    let list = vec!["1"; 100].join(",");
    let deep = (0..9).fold(format!("c_id IN ({list})"), |x, _| format!("({x}) BETWEEN false AND true"));
    refused_as(PG, &format!("SELECT c_id FROM cust_mst WHERE {deep}"), PARTS);
    for kind in BOTH {
        passes(kind, "SELECT c_id FROM cust_mst WHERE c_id BETWEEN 1 AND 2 AND c_id BETWEEN 3 AND 4");
        passes(kind, "SELECT c_id FROM cust_mst WHERE abs(c_id) NOT BETWEEN 1 AND 2");
        // In a bound it is written once.
        passes(kind, "SELECT c_id FROM cust_mst WHERE c_id BETWEEN CASE WHEN c_id BETWEEN 1 AND 2 THEN 1 END AND 9");
    }
}

#[test]
fn r3216_h4_the_tested_value_of_between_counts_twice() {
    passes(PG, "SELECT 1 WHERE concat(1e30000) = 'a'");
    refused_as(PG, "SELECT 1 WHERE concat(1e30000) BETWEEN 'a' AND 'b'", HELD);
    refused_as(PG, "SELECT 1 WHERE (SELECT concat(1e30000)) BETWEEN 'a' AND 'b'", HELD);
}

// ---------------------------------------------------------------- M-2: rows that do not come from a series

fn written(kind: DbKind, characters: usize) -> String {
    let national = if kind == MS { "N" } else { "" };
    let text = format!("{national}'{}'", "x".repeat(600));
    format!("concat({})", vec![text; characters / 600].join(", "))
}

#[test]
fn r3216_m2_written_values_over_values_unions_joins_and_tables_are_capped() {
    let values = (0..20).map(|i| format!("({i})")).collect::<Vec<_>>().join(",");
    refused_as(PG, &format!("SELECT concat(1e40000) AS t, v.column1 FROM (VALUES {values}) AS v ORDER BY 2"), ROW);
    let union = (1..=8).map(|i| format!("(SELECT 1 AS a UNION ALL SELECT 2) AS u{i}")).collect::<Vec<_>>().join(", ");
    refused_as(PG, &format!("SELECT concat(1e40000) AS t, u1.a FROM {union} ORDER BY 2"), ROW);
    refused_as(PG, "SELECT concat(1e40000) AS t, c_id FROM cust_mst ORDER BY 2", ROW);
    for kind in BOTH {
        let big = written(kind, 10_800);
        for sql in [
            format!("SELECT {big} AS t, c_id FROM cust_mst ORDER BY 2"),
            format!("SELECT {big} AS t, v.column1 FROM (VALUES (0), (1)) AS v ORDER BY 2"),
            format!("SELECT {big} AS t, u.a FROM (SELECT 1 AS a UNION ALL SELECT 2) AS u"),
            format!("SELECT {big} AS t FROM (SELECT 1 AS a) AS x CROSS JOIN (SELECT 2 AS b) AS y"),
            format!("SELECT {big} AS t FROM (SELECT c_id FROM cust_mst) AS s"),
            format!("WITH w AS (SELECT c_id FROM cust_mst) SELECT {big} AS t FROM w"),
            format!("SELECT {big} AS t UNION ALL SELECT 'a'"),
            format!("SELECT (SELECT {big}) AS t, c_id FROM cust_mst"),
        ] {
            refused_as(kind, &sql, ROW);
        }
        // Under the cap over many rows, and over it from one row.
        passes(kind, &format!("SELECT {} AS t, c_id FROM cust_mst ORDER BY 2", written(kind, 9_000)));
        passes(kind, &format!("SELECT {big} AS t"));
        passes(kind, &format!("SELECT s.t FROM (SELECT {big} AS t) AS s"));
    }
}

// ---------------------------------------------------------------- L-5: positions, and an unknown tested value

#[test]
fn r3216_l5_types_stay_with_their_positions_after_an_unnamed_column() {
    let printed = passes(
        PG,
        "SELECT '2024-01-31 10:00' AS v, o_dt FROM ord_hdr \
         UNION ALL SELECT seen_at + INTERVAL '0 day', o_dt FROM cust_mst, ord_hdr",
    );
    assert!(printed.contains("CAST ( '2024-01-31 10:00' AS TIMESTAMP )"), "{printed}");
    // A value of no known type keeps its place: the text takes no type from the column after it.
    let printed = passes(
        PG,
        "SELECT '2024-01-31 10:00' AS v, o_dt FROM ord_hdr \
         UNION ALL SELECT CAST(seen_at AS text) || 'x', o_dt FROM cust_mst, ord_hdr",
    );
    assert!(printed.contains("CAST ( '2024-01-31 10:00' AS TEXT )"), "{printed}");
    // After a star whose columns are not all known, no position is known.
    let printed = passes(
        PG,
        "SELECT '2024-01-31 10:00' AS v, o_dt FROM ord_hdr \
         UNION ALL SELECT * FROM (SELECT seen_at + INTERVAL '0 day', o_dt FROM cust_mst, ord_hdr) AS s(a)",
    );
    assert!(printed.contains("CAST ( '2024-01-31 10:00' AS TEXT )"), "{printed}");
}

#[test]
fn r3216_l5_an_unknown_tested_value_gives_the_texts_no_type() {
    let u = "(SELECT o_dt AS v, o_dt AS d FROM ord_hdr UNION ALL SELECT seen_at, o_dt FROM cust_mst, ord_hdr) AS u";
    for test in [
        "u.v IN (u.d, '2024-01-31 10:00')",
        "u.v BETWEEN '2024-01-31 10:00' AND u.d",
        "u.v = '2024-01-31 10:00'",
        "'2024-01-31 10:00' IN (u.d, u.v)",
    ] {
        let printed = passes(PG, &format!("SELECT u.v FROM {u} WHERE {test}"));
        assert!(printed.contains("CAST ( '2024-01-31 10:00' AS TEXT )"), "{test}\n  as: {printed}");
    }
    // A known tested value, or a text beside values of one type, still gives the type.
    for test in ["o_dt IN (ship_dt, '2024-01-31')", "'2024-01-31' BETWEEN o_dt AND ship_dt"] {
        let printed = passes(PG, &format!("SELECT o_id FROM ord_hdr WHERE {test}"));
        assert!(printed.contains("CAST ( '2024-01-31' AS DATE )"), "{test}\n  as: {printed}");
    }
}
