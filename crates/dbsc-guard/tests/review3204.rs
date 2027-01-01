//! Combined security re-check: H-3, M-2 and L-5 by name. Nothing here runs on a database; the resource
//! shapes must never be run on one.

mod common;

use common::{BOTH, MS, PG, guard, passes};
use dbsc_core::DbKind;

#[track_caller]
fn refused_as(kind: DbKind, sql: &str, words: &str) {
    match guard(kind, sql) {
        Ok(printed) => panic!("{kind:?} allowed: {sql}\n  as: {}", printed.as_str()),
        Err(rejection) => assert!(rejection.reason.contains(words), "{kind:?} {sql}: {}", rejection.reason),
    }
}

fn many(one: &str, n: usize) -> String {
    vec![one; n].join(", ")
}

/// 316 found letters, each replaced by 316 characters: 99,856 from about 660 written ones.
fn big() -> String {
    big_in(PG)
}

fn big_in(kind: DbKind) -> String {
    let national = if kind == MS { "N" } else { "" };
    format!("replace('{}','a',{national}'{}')", "a".repeat(316), "\u{4e2d}".repeat(316))
}

const HELD: &str = "expressions of";
const ROWS: &str = "rows";

// ---------------------------------------------------------------- H-3 (a): calls nested over a written text

#[test]
fn r3204_h3_every_call_around_a_written_text_is_counted() {
    for kind in BOTH {
        let chain = format!("{}{}{}", "upper(".repeat(35), big_in(kind), ")".repeat(35));
        let sql = format!("SELECT 1 WHERE greatest({}) <> ''", many(&chain, 22));
        assert!(sql.chars().count() <= 20_000, "{}", sql.len());
        refused_as(kind, &sql, HELD);
        // Two calls over it hold it twice already.
        refused_as(kind, &format!("SELECT 1 WHERE upper(upper({})) <> ''", big_in(kind)), HELD);
    }
}

#[test]
fn r3204_h3_every_value_made_on_the_way_is_counted() {
    for sql in [
        format!("SELECT 1 WHERE CAST(CAST({} AS varchar(1000)) AS varchar(1000)) <> ''", big()),
        format!("SELECT 1 WHERE concat(concat({}, ''), '') <> ''", big()),
        format!("SELECT 1 WHERE substring(substring({}, 1), 1) <> ''", big()),
        format!("SELECT 1 WHERE trim(trim({})) <> ''", big()),
        "SELECT 1 WHERE -(-(-1e40000)) > 0".to_string(),
        "SELECT 1 WHERE 1e40000 + 1 + 1 > 0".to_string(),
    ] {
        refused_as(PG, &sql, HELD);
    }
    refused_as(PG, &format!("SELECT 1 WHERE {} || '' || '' <> ''", big()), HELD);
    refused_as(MS, &format!("SELECT 1 WHERE {} + '' + '' <> ''", big_in(MS)), HELD);
    refused_as(PG, &format!("SELECT 1 WHERE overlay({} placing '' from 1) <> ''", big()), HELD);
}

// ---------------------------------------------------------------- H-3 (b): every use of a sub-query's value

#[test]
fn r3204_h3_every_use_of_a_sub_query_value_is_counted() {
    let copies = many("(SELECT t FROM w)", 500);
    for kind in BOTH {
        let with = format!("WITH w AS (SELECT {} AS t)", big_in(kind));
        refused_as(kind, &format!("{with} SELECT CASE WHEN greatest({copies}) <> '' THEN 1 END"), HELD);
        refused_as(
            kind,
            &format!("{with} SELECT 1 WHERE CASE WHEN 1 = 1 THEN (SELECT t FROM w) ELSE (SELECT t FROM w) END <> ''"),
            HELD,
        );
        refused_as(kind, &format!("{with} SELECT 1 WHERE '' IN (SELECT t FROM w) OR '' IN (SELECT t FROM w)"), HELD);
    }
    let with = format!("WITH w AS (SELECT {} AS t)", big());
    refused_as(PG, &format!("{with} SELECT 1 WHERE '' = ANY (SELECT t FROM w) OR '' = ALL (SELECT t FROM w)"), HELD);
    // One use is one use.
    for kind in BOTH {
        passes(kind, &format!("WITH w AS (SELECT upper('{}') AS t) SELECT (SELECT t FROM w)", "x".repeat(1000)));
    }
}

#[test]
fn r3204_h3_the_sum_is_over_the_whole_statement_not_one_level() {
    let one = "(SELECT 1 WHERE 1e30000 > 0)";
    // Each level holds 30,000 characters; four of them are 120,000.
    refused_as(PG, &format!("SELECT {one}, {one}, {one}, {one}"), HELD);
    refused_as(PG, "SELECT 1e40000 UNION ALL SELECT 1e40000 UNION ALL SELECT 1e40000", HELD);
    passes(PG, &format!("SELECT {one}"));
}

#[test]
fn r3204_h3_ordinary_reports_stay_allowed() {
    for kind in BOTH {
        let conditions = ["o_id <> 7 AND sts <> 'C'"; 40].join(" AND ");
        passes(kind, &format!("SELECT o_id FROM ord_hdr WHERE {conditions}"));
        let list = (0..300).map(|i| format!("'item-{i}'")).collect::<Vec<_>>().join(", ");
        passes(kind, &format!("SELECT c_id FROM cust_mst WHERE c_nm IN ({list})"));
        passes(
            kind,
            "SELECT upper(c.c_nm), coalesce(c.c_city, 'not known'), count(*), sum(l.qty * l.rate) \
             FROM cust_mst c JOIN ord_hdr o ON o.c_id = c.c_id JOIN ord_ln l ON l.o_id = o.o_id \
             WHERE o.sts IN ('A', 'B') GROUP BY c.c_nm, c.c_city ORDER BY 4 DESC",
        );
        passes(kind, "SELECT concat(c_nm, ', ', c_city, ' (', c_id, ')') FROM cust_mst");
    }
    passes(PG, "SELECT c_nm || ', ' || c_city || ' - ' || c_id FROM cust_mst");
}

// ---------------------------------------------------------------- M-2: written numbers are row width too

#[test]
fn r3204_m2_written_numbers_times_series_rows_are_capped() {
    for number in ["1e99900", "1e5000"] {
        for sql in [
            format!("SELECT concat({number}) AS t, g FROM generate_series(1,100000) AS g ORDER BY g"),
            format!("SELECT CAST({number} AS text) AS t, g FROM generate_series(1,100000) AS g ORDER BY g"),
            format!("SELECT concat({number}) AS t, g FROM generate_series(1,100000) AS g ORDER BY 1, 2"),
            format!("SELECT DISTINCT concat({number}, g) FROM generate_series(1,100000) AS g"),
            format!("SELECT {number} AS t, g FROM generate_series(1,100000) AS g ORDER BY g"),
            format!("SELECT a.t, g.g FROM (SELECT {number} AS t) a, generate_series(1,100000) AS g ORDER BY 1"),
        ] {
            let words = if number == "1e5000" { ROWS } else { "" };
            refused_as(PG, &sql, words);
        }
    }
}

#[test]
fn r3204_m2_rows_of_every_query_level_are_added_up() {
    let t = "x".repeat(60);
    // 60 characters are fine, and are not fine twice.
    passes(PG, &format!("SELECT '{t}' AS t, g.g FROM generate_series(1,100000) AS g ORDER BY g.g"));
    refused_as(
        PG,
        &format!("SELECT a.t FROM (SELECT '{t}' AS t, g.g FROM generate_series(1,100000) AS g ORDER BY 1) a ORDER BY 1"),
        ROWS,
    );
}

// ---------------------------------------------------------------- L-5: two types make no type

#[test]
fn r3204_l5_a_text_takes_no_type_from_branches_of_different_types() {
    let text = "'2024-01-31 10:00'";
    for source in [
        "SELECT o_dt AS v FROM ord_hdr UNION ALL SELECT seen_at FROM cust_mst",
        "SELECT seen_at AS v FROM cust_mst UNION ALL SELECT o_dt FROM ord_hdr",
        "SELECT o_dt AS v FROM ord_hdr UNION SELECT c_id + c_city FROM cust_mst",
        "(SELECT o_dt AS v FROM ord_hdr UNION ALL SELECT NULL FROM ord_hdr) UNION ALL SELECT seen_at FROM cust_mst",
        "SELECT CASE WHEN c_id = 1 THEN DATE '2024-01-01' ELSE seen_at END AS v FROM cust_mst",
        "SELECT coalesce(DATE '2024-01-01', seen_at) AS v FROM cust_mst",
        "SELECT greatest(seen_at, DATE '2024-01-01') AS v FROM cust_mst",
        "SELECT least(seen_at, DATE '2024-01-01') AS v FROM cust_mst",
        "SELECT lag(DATE '2024-01-01', 1, seen_at) OVER (ORDER BY c_id) AS v FROM cust_mst",
        "SELECT x AS v FROM (VALUES (DATE '2024-01-01'), (TIMESTAMP '2024-01-01 10:00')) y(x)",
    ] {
        let sql = format!("SELECT u.v FROM ({source}) u WHERE u.v = {text}");
        let printed = passes(PG, &sql);
        assert!(printed.contains(&format!("= CAST ( {text} AS TEXT )")), "{sql}\n  as: {printed}");
    }
    // A number and a wider number are two types as well.
    let printed = passes(PG, "SELECT u.v FROM (SELECT qty AS v FROM ord_ln UNION SELECT 2.5) u WHERE u.v = '2'");
    assert!(printed.contains("= CAST ( '2' AS TEXT )"), "{printed}");
}

#[test]
fn r3204_l5_one_type_and_a_written_text_or_null_still_give_the_type() {
    for source in [
        "SELECT o_dt AS v FROM ord_hdr UNION SELECT ship_dt FROM ord_hdr",
        "SELECT o_dt AS v FROM ord_hdr UNION SELECT NULL",
        "SELECT '2024-01-01' AS v UNION SELECT o_dt FROM ord_hdr",
        "SELECT CASE WHEN c_id = 1 THEN DATE '2024-01-01' END AS v FROM cust_mst",
        "SELECT coalesce('2024-01-01', DATE '2024-01-02') AS v",
        "SELECT x AS v FROM (VALUES (DATE '2024-01-01'), (NULL), ('2024-01-02')) y(x)",
    ] {
        let sql = format!("SELECT u.v FROM ({source}) u WHERE u.v = '2024-01-31'");
        let printed = passes(PG, &sql);
        assert!(printed.contains("= CAST ( '2024-01-31' AS DATE )"), "{sql}\n  as: {printed}");
    }
}

/// L-6: the cast the SQL Server executor asks for, on a result column of type xml, passes the guard; a `max` one
/// does not, so it is not what is asked for.
#[test]
fn r3204_l6_the_cast_asked_for_an_xml_column_is_allowed() {
    passes(MS, "SELECT CAST(c_nm AS nvarchar(1000)) AS c_nm FROM cust_mst");
    refused_as(MS, "SELECT CAST(c_nm AS nvarchar(max)) AS c_nm FROM cust_mst", "data type");
}
