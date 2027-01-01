//! A server writes some operands more than once (IN lists, BETWEEN, and on SQL Server coalesce, nullif and
//! CASE with an operand). Small forms only, guard and printed text only; the nested forms must never be run on a server.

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

const PARTS: &str = "more than 20,000 parts";
const HELD: &str = "expressions of";
const FROM: &str = "FROM ord_hdr";

#[test]
fn r3216_in_inner_test_in_the_tested_value_is_weighed() {
    // No longer refused for what is in it. Small ones pass, deep ones are refused by the weight.
    for kind in BOTH {
        for test in [
            "(CASE WHEN o_id IN (c_id, 1) THEN 1 ELSE 0 END) IN (c_id, 2)",
            "(CASE WHEN o_id IN (1, 2) THEN 1 ELSE 0 END) IN (3, 4)",
            "(CASE WHEN o_id IN (1, 2) THEN 1 ELSE 0 END) NOT IN (c_id)",
            "(CASE WHEN o_id IN (1, 2) THEN 1 ELSE 0 END) BETWEEN 0 AND 1",
            "(CASE WHEN o_id BETWEEN 1 AND 2 THEN 1 ELSE 0 END) IN (c_id, 2)",
            "(CASE WHEN o_id NOT BETWEEN 1 AND 2 THEN 1 ELSE 0 END) NOT IN (0, 1)",
            "coalesce((SELECT max(o_id) FROM ord_hdr WHERE o_id IN (1, 2)), 0) IN (c_id, 2)",
        ] {
            passes(kind, &format!("SELECT o_id {FROM} WHERE {test}"));
        }
    }
    passes(PG, &format!("SELECT o_id {FROM} WHERE ((o_id IN (c_id, o_id)) IN (true, false)) IN (true)"));
    // Two list items that are not written values, so every level doubles. NULL has no counted size: the weight alone
    // ends it. SQL Server counts written items too.
    let free = format!("coalesce({}) IS NULL", vec!["NULL"; 60].join(","));
    let pg = (0..10).fold(free.clone(), |x, _| format!("({x}) IN (NOT true, NOT false)"));
    refused_as(PG, &format!("SELECT o_id {FROM} WHERE {pg}"), PARTS);
    let ms =
        (0..10).fold(format!("CASE WHEN {free} THEN 1 ELSE 0 END"), |x, _| format!("CASE WHEN {x} IN (1, 0) THEN 1 ELSE 0 END"));
    refused_as(MS, &format!("SELECT o_id {FROM} WHERE {ms} = 1"), PARTS);
}

#[test]
fn r3216_in_ordinary_forms_are_allowed() {
    for kind in BOTH {
        for test in [
            "sts IN ('N', 'C')",
            "o_id IN (c_id, 1, 2)",
            "o_id NOT IN (1, 2)",
            "lower(sts) IN ('n', 'c')",
            "sts IN ('N', 'C') AND o_id BETWEEN 1 AND 2",
            "o_id IN (CASE WHEN c_id IN (1, 2) THEN 1 ELSE 2 END, 3)",
            "coalesce(sts, 'N') = 'N' AND nullif(o_id, 0) > 1",
            "CASE sts WHEN 'N' THEN 1 WHEN 'C' THEN 2 WHEN 'X' THEN 3 ELSE 4 END = 1",
        ] {
            passes(kind, &format!("SELECT o_id {FROM} WHERE {test}"));
        }
        passes(kind, "SELECT o_id FROM ord_hdr WHERE (SELECT max(o_id) FROM ord_hdr) IN (SELECT o_id FROM ord_ln)");
    }
}

/// A computed tested value is copied for every list item that is not a written value.
#[test]
fn r3216_in_tested_value_counts_once_per_item_that_is_not_written() {
    let long = (0..6).fold("c_nm".to_string(), |x, _| format!("upper({x})"));
    let items = |one: &str, n: usize| vec![one; n].join(", ");
    for kind in BOTH {
        let written = items("'a'", 200);
        passes(kind, &format!("SELECT c_id FROM cust_mst WHERE {long} IN ({written})"));
        let columns = items("c_nm", 200);
        refused_as(kind, &format!("SELECT c_id FROM cust_mst WHERE {long} IN ({columns})"), HELD);
        refused_as(kind, &format!("SELECT c_id FROM cust_mst WHERE {long} NOT IN ({columns})"), HELD);
    }
}

/// Other constructs: what the guard does with them today.
#[test]
fn r3216_in_other_constructs_that_are_refused() {
    for kind in BOTH {
        for test in [
            "o_id BETWEEN SYMMETRIC 2 AND 1",
            "(o_id, c_id) IN ((1, 2))",
            "(o_id, c_id) = (1, 2)",
            "(o_id, c_id) BETWEEN (1, 2) AND (3, 4)",
            "o_id = ANY (ARRAY[c_id, 1])",
            "o_id > ALL (c_id, 1)",
            "o_id IS BETWEEN 1 AND 2",
        ] {
            assert!(guard(kind, &format!("SELECT o_id {FROM} WHERE {test}")).is_err(), "{kind:?} {test}");
        }
    }
}

/// SQL Server writes these as CASE: the operand is there once for each time it is written.
#[test]
fn r3216_in_sql_server_case_forms_count_their_copies() {
    let wrap = |f: fn(&str) -> String, n: usize| (0..n).fold("upper(c_nm)".to_string(), |x, _| f(&x));
    let forms: [fn(&str) -> String; 4] = [
        |x| format!("coalesce({x}, 'a')"),
        |x| format!("nullif({x}, 'a')"),
        |x| format!("choose(len({x}), 'a', 'b')"),
        |x| format!("CASE {x} WHEN 'a' THEN 'b' WHEN 'c' THEN 'd' END"),
    ];
    for form in forms {
        let sql = format!("SELECT c_id FROM cust_mst WHERE {} = 'a'", wrap(form, 10));
        refused_as(MS, &sql, HELD);
        // PostgreSQL evaluates the operand once; it has no CHOOSE.
        if !sql.contains("choose(") {
            passes(PG, &sql);
        }
    }
}
