//! Re-check 3298 (R-1, R-2, R-3, R-9) and ADR 0004 sections 15 and 16: one weight over the printed tree replaces the
//! refusal of an IN list or BETWEEN inside a tested value. Guard and printed text only: none of these forms is ever
//! run on a server.

mod common;

use common::{BOTH, MS, PG, corpus, corpus_list, guard, passes};
use dbsc_core::DbKind;

const PARTS: &str = "more than 20,000 parts";

#[track_caller]
fn heavy(kind: DbKind, sql: &str) {
    match guard(kind, sql) {
        Ok(_) => panic!("{kind:?} allowed: {:.200}", sql),
        Err(rejection) => {
            assert!(rejection.reason.contains(PARTS), "{kind:?} {:.200}: {}", sql, rejection.reason);
            assert!(rejection.fixable, "{kind:?}: the model may try again");
        }
    }
}

fn list(item: &str, n: usize) -> String {
    vec![item; n].join(",")
}

/// `n` levels of EXISTS around `innermost`, each under `WHERE`, the deepest naming itself `t{n}`.
fn exists(n: usize, innermost: &str) -> String {
    let mut sql = format!("SELECT 1 FROM ord_hdr AS t{n} WHERE {innermost}");
    for level in (0..n).rev() {
        sql = format!("SELECT 1 FROM ord_hdr AS t{level} WHERE t{level}.c_id = 0 OR EXISTS ({sql})");
    }
    sql
}

#[test]
fn r3298_corpus() {
    let corpus = corpus();
    let section = &corpus["review3298"];
    for (kind, dialect) in [(PG, "postgres"), (MS, "sqlserver")] {
        for sql in corpus_list(section, dialect, "allow") {
            passes(kind, &sql);
        }
        for sql in corpus_list(section, dialect, "refused") {
            heavy(kind, &sql);
        }
    }
}

#[test]
fn r3298_r1_an_in_list_that_copies_a_large_value_is_refused() {
    let x = format!("CAST(coalesce({}) AS integer)", list("true", 900));
    heavy(PG, &format!("SELECT c_id FROM cust_mst WHERE {x} IN ({})", list("c_id", 990)));
    heavy(PG, &format!("SELECT c_id FROM cust_mst WHERE {x} NOT IN ({})", list("c_id", 990)));
    // SQL Server: a copy for every item, written ones too.
    let x = format!("coalesce({})", list("1", 100));
    heavy(MS, &format!("SELECT c_id FROM cust_mst WHERE {x} IN ({})", list("1", 500)));
}

#[test]
fn r3298_r1_the_same_list_inside_nine_exists_is_refused() {
    let x = format!("CAST(coalesce({}) AS integer)", list("true", 800));
    let inner = format!("{x} IN ({})", list("o_id", 800));
    heavy(PG, &exists(9, &inner));
}

#[test]
fn r3298_r1_a_scalar_sub_query_is_weighed_per_item() {
    // NULL has no counted size, so only the weight sees these copies.
    let filter = format!("coalesce({}) IS NULL", list("NULL", 100));
    for kind in BOTH {
        let tested = format!("(SELECT max(o_id) FROM ord_hdr WHERE {filter})");
        passes(kind, &format!("SELECT c_id FROM cust_mst WHERE {tested} IN (c_id,c_id,c_id)"));
        heavy(kind, &format!("SELECT c_id FROM cust_mst WHERE {tested} IN ({})", list("c_id", 200)));
    }
}

#[test]
fn r3298_r2_exists_weighs_twice() {
    for kind in BOTH {
        passes(kind, &exists(3, "t3.c_id > 0"));
        passes(kind, &exists(9, "t9.c_id > 0"));
        let long = ["t9.c_id > 0"; 10].join(" AND ");
        heavy(kind, &exists(9, &long));
        // The same filter is light where nothing is planned twice.
        passes(kind, &format!("SELECT 1 FROM ord_hdr AS t9 WHERE {long}"));
    }
}

#[test]
fn r3298_r3_ordinary_analytic_forms_are_allowed() {
    for kind in BOTH {
        for sql in [
            "SELECT c_id FROM ord_hdr GROUP BY c_id HAVING sum(CASE WHEN sts IN ('N','C') THEN 1 ELSE 0 END) BETWEEN 1 AND 10",
            "SELECT c.c_nm FROM cust_mst c WHERE (SELECT count(*) FROM ord_hdr o WHERE o.c_id = c.c_id \
             AND o.o_dt BETWEEN '2026-01-01' AND '2026-01-31') BETWEEN 1 AND 5",
            "SELECT o_id FROM ord_ln WHERE CASE WHEN qty BETWEEN 0 AND 10 THEN 'low' WHEN qty BETWEEN 11 AND 50 \
             THEN 'mid' ELSE 'high' END IN ('low','mid')",
        ] {
            passes(kind, sql);
        }
    }
}

#[test]
fn r3298_between_over_between_is_bounded_by_weight() {
    let tower = |kind: DbKind, levels: usize| {
        let innermost = format!("c_id IN ({})", list("1", 100));
        let x = match kind {
            DbKind::Postgres => (0..levels).fold(innermost, |x, _| format!("({x}) BETWEEN false AND true")),
            DbKind::SqlServer => (0..levels).fold(format!("CASE WHEN {innermost} THEN 1 ELSE 0 END"), |x, _| {
                format!("CASE WHEN {x} BETWEEN 0 AND 1 THEN 1 ELSE 0 END")
            }),
        };
        let test = if kind == PG { x } else { format!("{x} = 1") };
        format!("SELECT c_id FROM cust_mst WHERE {test}")
    };
    for kind in BOTH {
        passes(kind, &tower(kind, 3));
        heavy(kind, &tower(kind, 9));
    }
}

#[test]
fn r3298_r9_nested_coalesce_is_weighed() {
    let nest = |levels: usize| {
        let x = (0..levels).fold("NULL".to_string(), |x, _| format!("coalesce({x}, NULL)"));
        format!("SELECT c_id FROM cust_mst WHERE {x} IS NULL")
    };
    passes(MS, &nest(5));
    heavy(MS, &nest(15));
    // PostgreSQL computes each operand once.
    passes(PG, &nest(15));
    // NULLIF copies its first operand, CHOOSE its index once per value, CASE its operand once per branch.
    let nullif = (0..15).fold("NULL".to_string(), |x, _| format!("nullif({x}, NULL)"));
    heavy(MS, &format!("SELECT c_id FROM cust_mst WHERE {nullif} IS NULL"));
    let index = format!("coalesce({})", list("1", 100));
    heavy(MS, &format!("SELECT choose({index}, {}) FROM cust_mst", list("1", 200)));
    let branches = "WHEN 1 THEN 2 ".repeat(200);
    heavy(MS, &format!("SELECT CASE {index} {branches}END FROM cust_mst"));
    passes(PG, &format!("SELECT CASE {index} {branches}END FROM cust_mst"));
}

#[test]
fn r3298_min_and_max_weigh_the_filter() {
    let filter = format!("o_id IN ({})", list("1", 600));
    let calls = list("max(o_id)", 40);
    heavy(PG, &format!("SELECT {calls} FROM ord_hdr WHERE {filter}"));
    heavy(PG, &format!("SELECT count(*) FROM ord_hdr WHERE {filter} ORDER BY {}", list("min(o_id)", 40)));
    // No sub-plan per call with GROUP BY or a window, for other calls, or on SQL Server.
    passes(PG, &format!("SELECT {calls} FROM ord_hdr WHERE {filter} GROUP BY c_id"));
    passes(PG, &format!("SELECT {calls}, count(*) OVER () FROM ord_hdr WHERE {filter}"));
    passes(PG, &format!("SELECT {} FROM ord_hdr WHERE {filter}", list("sum(o_id)", 40)));
    passes(MS, &format!("SELECT {calls} FROM ord_hdr WHERE {filter}"));
}

/// K-1 (security reading 3342): PostgreSQL can copy the tested value for written values too, when they are not of one
/// type category with it, so a list weighs by its number of items on both servers.
#[test]
fn r3342_k1_a_long_value_before_a_long_written_list_is_refused() {
    let x = format!("coalesce({}, TIME '01:00')", list("NULL", 899));
    let values = list("INTERVAL '1 hour'", 700);
    for not in ["", "NOT "] {
        heavy(PG, &format!("SELECT c_id FROM cust_mst WHERE {x} {not}IN ({values})"));
    }
}

#[test]
fn r3342_k1_lists_over_a_plain_column_are_allowed() {
    let numbers = |n: u32| (1..=n).map(|at| at.to_string()).collect::<Vec<_>>().join(",");
    for kind in BOTH {
        passes(kind, &format!("SELECT c_id FROM cust_mst WHERE c_id IN ({})", numbers(50)));
        passes(kind, "SELECT o_id FROM ord_hdr WHERE sts IN ('a','b','c')");
        passes(kind, &format!("SELECT c_id FROM cust_mst WHERE c_id IN ({})", numbers(500)));
    }
}

#[test]
fn r3298_a_with_query_weighs_at_every_use() {
    let filter = format!("o_id IN ({})", list("1", 1_000));
    let sql = |uses: usize| {
        format!("WITH w AS (SELECT o_id FROM ord_hdr WHERE {filter}) {}", vec!["SELECT o_id FROM w"; uses].join(" UNION ALL "))
    };
    for kind in BOTH {
        passes(kind, &sql(1));
        heavy(kind, &sql(25));
    }
}

#[test]
fn r3298_a_set_operation_under_in_is_fenced() {
    let union = "SELECT o_id FROM ord_ln UNION ALL SELECT o_id FROM ord_hdr";
    for test in [
        format!("o_id IN ({union})"),
        format!("o_id NOT IN ({union})"),
        format!("o_id = ANY ({union})"),
        format!("o_id > ALL ({union})"),
        "o_id IN (SELECT o_id FROM ord_ln EXCEPT SELECT o_id FROM ord_hdr)".to_string(),
        "o_id IN (SELECT o_id FROM ord_ln INTERSECT SELECT o_id FROM ord_hdr ORDER BY 1)".to_string(),
    ] {
        let sql = format!("SELECT o_id FROM ord_hdr WHERE {test}");
        let printed = passes(PG, &sql);
        assert!(printed.contains("OFFSET 0 ROWS"), "{printed}");
        assert_eq!(passes(PG, &printed).matches("OFFSET 0 ROWS").count(), 1, "read back: {printed}");
    }
    let plain = passes(PG, "SELECT o_id FROM ord_hdr WHERE o_id IN (SELECT o_id FROM ord_ln)");
    assert!(!plain.contains("OFFSET"), "{plain}");
    let bounded = passes(PG, &format!("SELECT o_id FROM ord_hdr WHERE o_id IN ({union} LIMIT 5)"));
    assert!(!bounded.contains("OFFSET"), "{bounded}");
    let sql_server = passes(MS, &format!("SELECT o_id FROM ord_hdr WHERE o_id IN ({union})"));
    assert!(!sql_server.contains("OFFSET"), "{sql_server}");
}

#[test]
fn r3298_r4_the_computed_sub_query_keeps_its_fence() {
    // Accepted behaviour (ADR 0004 section 17): the outer filter does not apply inside, so the server can divide by zero.
    let inner = "SELECT qty / disc_pct AS r, disc_pct FROM ord_ln";
    let from = passes(PG, &format!("SELECT s.r FROM ({inner}) AS s WHERE s.disc_pct <> 0"));
    assert!(from.contains("OFFSET 0 ROWS"), "{from}");
    let with = passes(PG, &format!("WITH s AS ({inner}) SELECT s.r FROM s WHERE s.disc_pct <> 0"));
    assert!(with.contains("AS MATERIALIZED"), "{with}");
}

#[test]
fn r3298_r5_a_text_beside_two_types_stays_text() {
    let text = "CAST ( '2024-01-31 10:00' AS TEXT )";
    for filter in [
        "o_dt IN (now(), '2024-01-31 10:00')",
        "o_dt NOT IN (now(), '2024-01-31 10:00')",
        "o_dt IN ('2024-01-31 10:00', now())",
        // The tested value has no column either.
        "current_date IN (now(), '2024-01-31 10:00')",
        // A value of no known type.
        "o_dt IN ((SELECT max(ship_dt) FROM ord_hdr), '2024-01-31 10:00')",
    ] {
        let printed = passes(PG, &format!("SELECT o_id FROM ord_hdr WHERE {filter}"));
        assert!(printed.contains(text), "{filter}: {printed}");
    }
}

#[test]
fn r3298_r5_a_list_of_one_type_still_types_its_texts() {
    for (filter, typed) in [
        ("o_dt IN ('2024-01-31', '2024-02-01')", "CAST ( '2024-01-31' AS DATE )"),
        ("o_dt IN (ship_dt, NULL, '2024-01-31')", "CAST ( '2024-01-31' AS DATE )"),
        ("c_id IN (2, '1')", "CAST ( '1' AS INT"),
        ("c_id IN (NULL, '1')", "CAST ( '1' AS INT"),
        ("'1' IN (c_id, o_id)", "CAST ( '1' AS INT"),
        // BETWEEN and = take the type of the tested value, as before.
        ("o_dt BETWEEN now() AND '2024-01-31'", "CAST ( '2024-01-31' AS DATE )"),
        ("o_dt = '2024-01-31'", "CAST ( '2024-01-31' AS DATE )"),
    ] {
        let printed = passes(PG, &format!("SELECT o_id FROM ord_hdr WHERE {filter}"));
        assert!(printed.contains(typed), "{filter}: {printed}");
    }
}

#[test]
fn r3298_r7_a_null_limit_does_not_switch_the_fence_off() {
    for bound in ["LIMIT NULL", "OFFSET NULL", "LIMIT NULL OFFSET NULL"] {
        let inner = format!("SELECT c_id + 1 AS n FROM cust_mst {bound}");
        let from = passes(PG, &format!("SELECT s.n + s.n FROM ({inner}) AS s"));
        assert!(from.contains("OFFSET 0 ROWS"), "{bound}: {from}");
        assert_eq!(passes(PG, &from), from, "read back");
        let with = passes(PG, &format!("WITH s AS ({inner}) SELECT s.n + s.n FROM s"));
        assert!(with.contains("AS MATERIALIZED"), "{bound}: {with}");
        let union = format!("SELECT o_id FROM ord_ln UNION ALL SELECT o_id FROM ord_hdr {bound}");
        let under_in = passes(PG, &format!("SELECT o_id FROM ord_hdr WHERE o_id IN ({union})"));
        assert!(under_in.contains("OFFSET 0 ROWS"), "{bound}: {under_in}");
    }
    // A number is still a bound.
    let bounded = passes(PG, "SELECT s.n FROM (SELECT c_id + 1 AS n FROM cust_mst LIMIT 5) AS s");
    assert!(!bounded.contains("OFFSET"), "{bounded}");
}
