//! Security re-check A3: the findings by name. Nothing here runs on a database; the resource shapes must
//! never be run on one.

mod common;

use common::{MS, PG};
use dbsc_core::{DbKind, GuardLimits};

/// The shop workspace with one column of cust_mst, `qty`, in the catalog but not offered.
fn check(kind: DbKind, sql: &str) -> Result<String, String> {
    let mut allowed = common::allowed(kind, Some(false));
    let schema = if kind == PG { "public" } else { "dbo" };
    let table = format!("{schema}.cust_mst");
    let mut catalog = allowed.columns.as_ref().expect("columns")[&table].clone();
    catalog.push("qty".into());
    if let Some(types) = allowed.types.get_mut(&table) {
        types.insert("qty".into(), "text".into());
    }
    allowed.catalog.insert(table, catalog);
    dbsc_guard::check(kind, sql, &allowed, &GuardLimits::default())
        .map(|printed| printed.as_str().to_string())
        .map_err(|rejection| rejection.reason)
}

#[track_caller]
fn refused_as(kind: DbKind, sql: &str, words: &str) {
    match check(kind, sql) {
        Ok(printed) => panic!("allowed: {sql}\n  as: {printed}"),
        Err(reason) => assert!(reason.contains(words), "{sql}: {reason}"),
    }
}

#[track_caller]
fn passes(kind: DbKind, sql: &str) -> String {
    check(kind, sql).unwrap_or_else(|reason| panic!("refused: {sql}\n  {reason}"))
}

fn many(one: &str, n: usize) -> String {
    vec![one; n].join(", ")
}

/// A sub-query giving one written text `t` of `length * 10^levels` characters, and the column `c_id`.
fn written(length: usize, levels: usize) -> String {
    let mut query = format!("SELECT c_id, '{}' AS t FROM cust_mst", "x".repeat(length));
    for level in 0..levels {
        query = format!("SELECT c_id, concat({}) AS t FROM ({query}) s{level}", many("t", 10));
    }
    format!("({query}) a")
}

// ---------------------------------------------------------------- H-2: a star over a table with a hidden column

#[test]
fn r3196_h2_a_star_over_an_excluded_column_proves_no_number() {
    for sql in [
        "SELECT (SELECT CAST(qty AS numeric) FROM (SELECT * FROM cust_mst) d) FROM ord_ln",
        "SELECT (SELECT CAST(qty AS numeric) FROM (SELECT * FROM cust_mst WHERE cust_mst.c_id = 0) d) FROM ord_ln",
        "WITH d AS (SELECT * FROM cust_mst) SELECT (SELECT CAST(qty AS numeric) FROM d) FROM ord_ln",
    ] {
        // ADR 0004, M3 (b): cust_mst is cut to its visible columns, so `d` has no qty, the server can only take the
        // integer column of ord_ln, and the number proof is true. Server truth: `j_` in dbsc-db.
        let printed = passes(PG, sql);
        assert_eq!(printed.matches("\"qty\"").count(), 1, "{sql}\n  as: {printed}");
        assert!(printed.contains("\"seen_at\" FROM \"public\" . \"cust_mst\""), "{sql}\n  as: {printed}");
        assert!(!printed.contains("(38,10)"), "{sql}\n  as: {printed}");
    }
    // A table offered whole still proves what it did: qty is the number column of the outer table.
    let printed = passes(PG, "SELECT (SELECT CAST(qty AS numeric) FROM (SELECT * FROM ord_hdr) d) FROM ord_ln");
    assert!(!printed.contains("(38,10)"), "{printed}");
}

// ---------------------------------------------------------------- H-3: copies outside the row are added up

#[test]
fn r3196_h3_copies_in_filters_and_arguments_are_added_up() {
    let t = written(200, 2); // 20,000 written characters
    let copies = many("upper(a.t)", 6);
    for sql in [
        format!("SELECT a.c_id FROM {t} WHERE greatest({copies}) <> ''"),
        format!("SELECT a.c_id FROM {t} WHERE {}", ["upper(a.t) <> ''"; 6].join(" AND ")),
        format!("SELECT a.c_id FROM {t} GROUP BY a.c_id HAVING greatest({}) <> ''", many("max(a.t)", 6)),
        format!("SELECT a.c_id FROM {t} JOIN ord_hdr o ON o.c_id = a.c_id AND greatest({copies}) <> ''"),
        format!("SELECT length(greatest({copies})) FROM {t}"),
        format!("SELECT a.c_id FROM {t} ORDER BY greatest({copies})"),
    ] {
        refused_as(PG, &sql, "expressions of one query");
    }
    let t = written(200, 2);
    let sql = format!("SELECT a.c_id FROM {t} WHERE CONCAT_WS('', a.t, a.t, a.t, a.t, a.t, a.t) <> ''");
    assert!(check(MS, &sql).is_err(), "{sql}");
}

#[test]
fn r3196_h3_ordinary_filters_stay_allowed() {
    for kind in [PG, MS] {
        let conditions = ["o_id <> 7 AND sts <> 'C'"; 40].join(" AND ");
        passes(kind, &format!("SELECT o_id FROM ord_hdr WHERE {conditions}"));
        let list = (0..300).map(|i| format!("'item-{i}'")).collect::<Vec<_>>().join(", ");
        passes(kind, &format!("SELECT c_id FROM cust_mst WHERE c_nm IN ({list})"));
    }
}

// ---------------------------------------------------------------- M-2: written text times the rows of a series

#[test]
fn r3196_m2_written_text_times_series_rows_is_capped() {
    let t = written(200, 2); // 20,000 written characters; a longer one is refused while it is built
    let sql = format!("SELECT a.t FROM {t}, generate_series(1, 100000) AS g ORDER BY g.g");
    refused_as(PG, &sql, "rows");
    let sql = format!("SELECT '{}', g.g FROM generate_series(1, 100000) AS g", "x".repeat(101));
    refused_as(PG, &sql, "rows");
    // A calendar with short labels, and long text without a series.
    passes(PG, "SELECT 'day', g.g, CAST(g.g AS numeric) / 3 FROM generate_series(1, 100000) AS g");
    // M-2: numbers count. power() keeps 1,000 characters for its result, so fewer rows fit.
    passes(PG, "SELECT 'day', g.g, power(g.g, 2) FROM generate_series(1, 9000) AS g");
    refused_as(PG, "SELECT g.g, power(g.g, 2) FROM generate_series(1, 100000) AS g", "rows");
    passes(PG, &format!("SELECT '{}', g.g FROM generate_series(1, 366) AS g", "x".repeat(100)));
    // H-3: 40,000 characters and the steps that build them are now more than a statement may hold.
    // M-2: over the rows of a table, one row may hold 10,000 written characters.
    passes(PG, &format!("SELECT a.t FROM {}", written(90, 2)));
    refused_as(PG, &format!("SELECT a.t FROM {}", written(200, 2)), "one row");
}

// ---------------------------------------------------------------- C-3: a written text never takes a column's type

/// Every row of the report's table, and the composed form.
const C3_ATTACKS: [(&str, &str); 10] = [
    ("jb", "'[1e100000]'"),
    ("jb", "'{\"a\":1e100000}'"),
    ("dm", "'[1e100000]'"),
    ("jb", "'[1e100000,1e100000,1e100000]'"),
    ("nums", "'{1e100000}'"),
    ("rng", "'[1e100000,1e100001]'"),
    ("mrng", "'{[1e100000,1e100001]}'"),
    ("comp", "'(1e100000,1e100000)'"),
    ("comp", "'(1\"e\"100000,)'"),
    ("dm", "'1e100000'"),
];

#[test]
fn r3196_c3_a_written_text_beside_a_json_array_range_or_named_column_is_refused() {
    for (column, text) in C3_ATTACKS {
        for chosen in [
            format!("CASE WHEN c_id = 0 THEN {column} ELSE {text} END"),
            format!("CASE WHEN c_id = 0 THEN {text} ELSE {column} END"),
            format!("coalesce(NULLIF({column}, {column}), {text})"),
            format!("coalesce({column}, {text})"),
            format!("greatest({column}, {text})"),
            format!("least({text}, {column})"),
            format!("NULLIF({column}, {text})"),
            format!("lag({column}, 1, {text}) OVER (ORDER BY c_id)"),
        ] {
            let sql = format!("SELECT length(concat({chosen})) FROM cust_mst");
            assert!(check(PG, &sql).is_err(), "{sql}: {:?}", check(PG, &sql));
        }
        // Through a sub-query, a set operation and VALUES the column keeps its type.
        for sql in [
            format!("SELECT coalesce(x.v, {text}) FROM (SELECT {column} AS v FROM cust_mst) x"),
            format!("WITH x AS (SELECT max({column}) AS v FROM cust_mst) SELECT greatest(v, {text}) FROM x"),
            format!("SELECT {column} FROM cust_mst UNION ALL SELECT {text}"),
            format!("SELECT {text} UNION ALL SELECT {column} FROM cust_mst"),
        ] {
            assert!(check(PG, &sql).is_err(), "{sql}: {:?}", check(PG, &sql));
        }
    }
}

#[test]
fn r3196_c3_every_written_text_is_printed_with_a_type() {
    for (sql, printed) in [
        ("SELECT c_id FROM cust_mst WHERE c_nm = 'a'", "( \"c_nm\" = CAST ( 'a' AS TEXT ) )"),
        (
            "SELECT c_id FROM cust_mst WHERE c_nm LIKE 'a!%' ESCAPE '!'",
            "LIKE ( CAST ( 'a!%' AS TEXT ) ) ESCAPE CAST ( '!' AS TEXT )",
        ),
        ("SELECT o_id FROM ord_hdr WHERE o_dt = '2026-01-31'", "( \"o_dt\" = CAST ( '2026-01-31' AS DATE ) )"),
        ("SELECT o_id FROM ord_hdr WHERE '2026-01-31' <= o_dt", "( CAST ( '2026-01-31' AS DATE ) <= \"o_dt\" )"),
        ("SELECT c_id FROM cust_mst WHERE seen_at > '2026-01-31 10:00'", "CAST ( '2026-01-31 10:00' AS TIMESTAMP )"),
        (
            "SELECT o_id FROM ord_hdr WHERE o_dt BETWEEN '2026-01-01' AND '2026-01-31'",
            "BETWEEN ( CAST ( '2026-01-01' AS DATE ) ) AND ( CAST ( '2026-01-31' AS DATE ) )",
        ),
        ("SELECT o_id FROM ord_hdr WHERE o_dt IN ('2026-01-01')", "IN ( CAST ( '2026-01-01' AS DATE ) )"),
        ("SELECT o_id FROM ord_hdr WHERE o_id = '5'", "( \"o_id\" = CAST ( '5' AS INT ) )"),
        ("SELECT o_id FROM ord_ln WHERE qty * rate > '5'", "CAST ( '5' AS INT )"),
        ("SELECT c_id FROM cust_mst WHERE uid = 'a0000000-0000-0000-0000-000000000001'", "' AS UUID )"),
        ("SELECT c_id FROM cust_mst WHERE st = 'open'", "( CAST ( \"st\" AS TEXT ) = CAST ( 'open' AS TEXT ) )"),
        ("SELECT c_id FROM cust_mst WHERE st NOT IN ('open', 'x')", "( CAST ( \"st\" AS TEXT ) ) NOT IN"),
        (
            "SELECT c_id FROM cust_mst WHERE CASE st WHEN 'open' THEN 1 ELSE 0 END = 1",
            "CASE CAST ( \"st\" AS TEXT ) WHEN CAST ( 'open' AS TEXT )",
        ),
        ("SELECT CASE WHEN c_id = 0 THEN c_nm ELSE 'none' END FROM cust_mst", "ELSE CAST ( 'none' AS TEXT ) END"),
        ("SELECT CASE WHEN c_id = 0 THEN o_dt ELSE '2026-01-01' END FROM ord_hdr", "ELSE CAST ( '2026-01-01' AS DATE ) END"),
        ("SELECT coalesce(c_city, 'none') FROM cust_mst", "CAST ( 'none' AS TEXT )"),
        ("SELECT max(o_dt) FROM ord_hdr HAVING max(o_dt) >= '2026-01-01'", "CAST ( '2026-01-01' AS DATE )"),
        ("SELECT o_id FROM ord_hdr WHERE date_trunc('month', o_dt) = '2026-01-01'", "AS TIMESTAMP WITH TIME ZONE )"),
        ("SELECT date_bin('15 minutes', o_dt, TIMESTAMP '2000-01-01') FROM ord_hdr", "CAST ( '15 minutes' AS INTERVAL )"),
        ("WITH x AS (SELECT o_dt AS d FROM ord_hdr) SELECT d FROM x WHERE d > '2026-01-01'", "CAST ( '2026-01-01' AS DATE )"),
        ("SELECT o_dt FROM ord_hdr UNION ALL SELECT '2026-01-01'", "SELECT CAST ( '2026-01-01' AS DATE ) AS \"?column?\""),
        ("SELECT 'a'", "SELECT CAST ( 'a' AS TEXT ) AS \"?column?\""),
        ("SELECT 'a'::text AS t", "SELECT CAST ( 'a' AS TEXT ) AS \"t\""),
        (
            "SELECT date '2026-01-01', timestamp '2026-01-01', time '10:00', interval '1 day'",
            "SELECT DATE '2026-01-01' , TIMESTAMP '2026-01-01' , TIME '10:00' , INTERVAL '1 day'",
        ),
        ("SELECT numeric '1.5'", "CAST ( '1.5' AS NUMERIC(38,10) )"),
        ("SELECT timestamptz '2026-01-01'", "CAST ( '2026-01-01' AS TIMESTAMP WITH TIME ZONE )"),
        (
            "SELECT g FROM generate_series('2026-01-01', '2026-03-01', INTERVAL '1 month') g",
            "( CAST ( '2026-01-01' AS TIMESTAMP WITH TIME ZONE ) , CAST ( '2026-03-01' AS TIMESTAMP WITH TIME ZONE ) , INTERVAL '1 month' )",
        ),
        ("SELECT 2 + '2'", "( 2 + CAST ( '2' AS INT ) )"),
        ("SELECT o_id FROM ord_ln WHERE CAST(qty AS numeric(10,2)) * '1.5' > 1", "* CAST ( '1.5' AS NUMERIC(38,10) )"),
        ("SELECT varchar(3) 'abcd'", "CAST ( CAST ( 'abcd' AS TEXT ) AS VARCHAR(3) )"),
        ("SELECT int '5'", "CAST ( '5' AS INT )"),
    ] {
        let shown = passes(PG, sql);
        assert!(shown.contains(printed), "{sql}\n  as: {shown}");
    }
}

#[test]
fn r3196_c3_a_guess_never_changes_what_a_text_means() {
    // Not a plain number of the printed size: left as text, so the server refuses instead of rounding.
    for sql in [
        "SELECT o_id FROM ord_ln WHERE CAST(qty AS numeric(12,2)) > '1.000000000001'",
        "SELECT o_id FROM ord_ln WHERE CAST(qty AS numeric(12,2)) = '1e40'",
    ] {
        let printed = passes(PG, sql);
        assert!(printed.contains("AS TEXT )"), "{sql}\n  as: {printed}");
    }
    // A column that means a date in one query in view and a number in another: left as text.
    let printed = passes(PG, "SELECT (SELECT count(*) FROM ord_ln WHERE c_id = '1') FROM ord_hdr");
    assert!(printed.contains("CAST ( '1' AS INT )"), "{printed}");
}

#[test]
fn r3196_c3_named_types_compare_only_as_text_and_citext_not_at_all() {
    for sql in [
        "SELECT c_id FROM cust_mst WHERE st < 'open'",
        "SELECT c_id FROM cust_mst WHERE st BETWEEN 'a' AND 'b'",
        "SELECT c_id FROM cust_mst WHERE dm = '10'",
        "SELECT c_id FROM cust_mst WHERE dm IN ('a', '-1')",
    ] {
        assert!(check(PG, sql).is_err(), "{sql}: {:?}", check(PG, sql));
    }
    for sql in [
        "SELECT c_id FROM cust_mst WHERE ci = 'a'",
        "SELECT c_id FROM cust_mst WHERE ci IN ('a')",
        "SELECT c_id FROM cust_mst WHERE ci > 'a'",
        "SELECT c_id FROM cust_mst WHERE 'a' IS DISTINCT FROM ci",
    ] {
        refused_as(PG, sql, "lower(CAST(");
    }
    refused_as(PG, "SELECT coalesce(st, 'x') FROM cust_mst", "CAST(column AS text)");
    passes(PG, "SELECT coalesce(CAST(st AS text), 'x') FROM cust_mst");
    passes(PG, "SELECT c_id FROM cust_mst WHERE lower(CAST(ci AS text)) = 'a'");
    for sql in ["SELECT c_id FROM cust_mst WHERE tags = '{a}'", "SELECT c_id FROM cust_mst WHERE jb IN ('[1]')"] {
        refused_as(PG, sql, "array or JSON");
    }
}

#[test]
fn r3196_c3_every_corpus_repro_is_refused_for_its_own_reason() {
    let attacks = common::corpus_list(&common::corpus(), "postgres", "attack");
    let new = &attacks[attacks.len() - 13..];
    assert!(new[0].contains("THEN jb ELSE"), "{}", new[0]);
    for sql in new {
        let reason = common::guard(PG, sql).expect_err(sql).reason;
        let own = ["array or JSON", "CAST(column AS text)", "expressions of one query", "over all rows"];
        assert!(own.iter().any(|words| reason.contains(words)), "{reason}\n{:.200}", sql);
    }
}

#[test]
fn r3196_c3_a_text_with_no_type_to_take_is_refused() {
    for sql in ["SELECT NULL - 'a'", "SELECT - '2'", "SELECT + '2'"] {
        refused_as(PG, sql, "typed literal");
    }
}
