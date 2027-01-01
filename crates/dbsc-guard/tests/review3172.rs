//! Security re-check A: the findings by name. Nothing here runs on a database; the resource shapes must
//! never be run on one.

mod common;

use common::*;

#[track_caller]
fn whole_row(sql: &str) {
    let rejection = guard(PG, sql).expect_err(sql);
    assert!(rejection.reason.contains("is the name of a table"), "{sql}: {}", rejection.reason);
}

#[track_caller]
fn too_long(sql: &str) {
    let rejection = guard(PG, sql).expect_err(sql);
    assert!(rejection.reason.contains("longer"), "{sql}: {}", rejection.reason);
}

/// Repro A of the report: each level turns a row of ten copies into one text.
fn repro_a(levels: usize, seed: &str) -> String {
    let columns = (0..10).map(|i| format!("s AS a{i}")).collect::<Vec<_>>().join(", ");
    let steps: Vec<String> = (1..=levels)
        .map(|n| {
            let before = n - 1;
            format!("w{n} AS (SELECT {columns} FROM l{before}), l{n} AS (SELECT CAST(d AS text) AS s FROM w{n} AS d)")
        })
        .collect();
    format!("WITH l0 AS (SELECT '{seed}' AS s), {} SELECT length(s) FROM l{levels}", steps.join(", "))
}

/// Repro B: one column of quotes, which each level doubles.
fn repro_b(levels: usize) -> String {
    let seed = "\"".repeat(10);
    let steps: Vec<String> =
        (1..=levels).map(|n| format!("l{n} AS (SELECT CAST(d AS text) AS s FROM l{} AS d)", n - 1)).collect();
    format!("WITH l0 AS (SELECT '{seed}' AS s), {} SELECT length(s) FROM l{levels}", steps.join(", "))
}

// ---------------------------------------------------------------- C1: whole-row references

#[test]
fn r3172_c1_repro_a_width() {
    for levels in [1, 3, 7] {
        whole_row(&repro_a(levels, "abcdefghij"));
    }
}

#[test]
fn r3172_c1_repro_b_quotes_double() {
    for levels in [2, 14, 40] {
        whole_row(&repro_b(levels));
    }
}

#[test]
fn r3172_c1_stars_widen_the_row() {
    let stars = vec!["*"; 30].join(", ");
    whole_row(&format!(
        "WITH l0 AS (SELECT 'abcdefghij' AS s), w AS (SELECT {stars} FROM l0), l1 AS (SELECT CAST(d AS text) AS s FROM w AS d) SELECT length(s) FROM l1"
    ));
}

#[test]
fn r3172_c1_whole_row_in_every_position() {
    let from = "FROM cust_mst d";
    for select in [
        "d",
        "d AS x",
        "CAST(d AS text)",
        "d::text",
        "concat(d)",
        "concat_ws(',', d, d)",
        "COALESCE(d, d)",
        "upper(CAST(d AS text))",
        "nullif(d, d)",
        "greatest(d, d)",
        "length(concat(d))",
        "count(d)",
        "count(DISTINCT d)",
        "max(d)",
        "min(d)",
        "CASE WHEN true THEN d END",
        "CASE d WHEN d THEN 1 END",
        "substring(CAST(d AS text), 1, 5)",
        "trim(CAST(d AS text))",
        "replace(CAST(d AS text), 'a', 'bb')",
        "format(d, 'x')",
        "to_char(1, CAST(d AS text))",
        "mode() WITHIN GROUP (ORDER BY d)",
        "count(*) FILTER (WHERE d IS NULL)",
        "count(*) OVER (PARTITION BY d)",
        "rank() OVER (ORDER BY d)",
        "lag(d) OVER (ORDER BY c_id)",
        "(SELECT d)",
        "(SELECT CAST(d AS text))",
        "c_id = 1 AND d IS NOT NULL",
        "d = d",
        "d IN (d)",
        "d BETWEEN d AND d",
        "CAST(d AS text) LIKE 'a%'",
    ] {
        let sql = format!("SELECT {select} {from}");
        // format is not a PostgreSQL function here; it is refused as such.
        if select.starts_with("format") {
            refused(PG, &sql);
        } else {
            whole_row(&sql);
        }
    }
    for rest in [
        "WHERE d IS NOT NULL",
        "WHERE CAST(d AS text) = 'x'",
        "ORDER BY d",
        "ORDER BY CAST(d AS text)",
        "GROUP BY d",
        "GROUP BY c_id, d",
        "GROUP BY ROLLUP (d)",
        "GROUP BY c_id HAVING count(d) > 0",
        "WINDOW w AS (ORDER BY d)",
        "LIMIT length(CAST(d AS text))",
    ] {
        whole_row(&format!("SELECT c_id {from} {rest}"));
    }
    whole_row("SELECT DISTINCT ON (d) c_id FROM cust_mst d");
    // A table without an alias is a source under its own name; so is a sub-query, a WITH query and VALUES.
    whole_row("SELECT CAST(cust_mst AS text) FROM cust_mst");
    whole_row("SELECT CAST(cust_mst AS text) FROM public.cust_mst");
    whole_row("SELECT concat(x) FROM (SELECT c_id FROM cust_mst) x");
    whole_row("WITH x AS (SELECT c_id FROM cust_mst) SELECT concat(x) FROM x");
    whole_row("SELECT concat(v) FROM (VALUES (1), (2)) AS v(n)");
    // Inner query, correlated, join condition and lateral reach the same row.
    whole_row("SELECT (SELECT concat(d) FROM ord_hdr LIMIT 1) FROM cust_mst d");
    whole_row("SELECT c_id FROM cust_mst d WHERE EXISTS (SELECT 1 FROM ord_hdr WHERE CAST(d AS text) = 'x')");
    whole_row("SELECT o.o_id FROM cust_mst d JOIN ord_hdr o ON concat(d) = o.sts");
    whole_row("SELECT * FROM cust_mst d, LATERAL (SELECT concat(d) AS x) l");
    whole_row("SELECT n FROM cust_mst d, generate_series(1, length(concat(d))) n");
    // A column of another source, out of the server's sight here, does not make the name a column.
    whole_row("SELECT y.s FROM (SELECT 1 AS d) x, (SELECT CAST(d AS text) AS s FROM cust_mst d) y");
    whole_row("SELECT o.o_id FROM cust_mst d JOIN ord_hdr o ON concat(d) = '', (SELECT 1 AS d) z");
    // Stricter than the server: a column named like a table in view must be written as table.column.
    whole_row("SELECT sts FROM (SELECT sts FROM ord_hdr) sts");
}

#[test]
fn r3172_c1_scalar_names_still_pass() {
    for sql in [
        "SELECT g FROM generate_series(1, 3) g",
        "SELECT CAST(g AS text) FROM generate_series(1, 3) AS g(n)",
        "SELECT n, t.n FROM generate_series(1, 3) AS t(n)",
        "SELECT generate_series FROM generate_series(1, 3)",
        "SELECT c_id, c_nm FROM cust_mst d ORDER BY c_nm",
        "SELECT sts.sts FROM (SELECT sts FROM ord_hdr) sts",
        "SELECT d.* FROM cust_mst d",
        "SELECT count(*) AS n FROM cust_mst d ORDER BY n",
    ] {
        passes(PG, sql);
    }
    // SQL Server has no whole-row reference.
    passes(MS, "SELECT status FROM (SELECT sts AS status FROM ord_hdr) status");
}

/// Other ways to a value that is not a plain scalar: refused, so nothing of them has to be sized.
#[test]
fn r3172_c1_no_other_row_array_or_document_value() {
    for select in [
        "ROW(c_id, c_nm)",
        "CAST(ROW(c_id, c_nm) AS text)",
        "row(d.*)",
        "(c_id, c_nm)",
        "concat((c_id, c_nm))",
        "concat(d.*)",
        "count(d.*)",
        "CAST(d.* AS text)",
        "(d).c_nm",
        "(d).*",
        "(d.c_nm).x",
        "public.cust_mst.*::text",
        "ARRAY[c_nm, c_city]",
        "CAST(ARRAY[c_nm] AS text)",
        "ARRAY(SELECT c_nm FROM cust_mst)",
        "c_nm[1]",
        "c_nm[1:2]",
        "(ARRAY[c_nm])[1]",
        "CAST(c_nm AS text[])",
        "c_nm::json",
        "c_nm::jsonb",
        "c_nm::xml",
        "c_nm::record",
        "c_nm::cust_mst",
        "CAST(c_nm AS public.cust_mst)",
        "json '{}'",
        "c_nm -> 'a'",
        "c_nm ->> 'a'",
        "c_nm #>> '{a}'",
        "c_nm @> c_city",
        "to_json(c_nm)",
        "to_jsonb(d.c_id)",
        "row_to_json(d)",
        "json_build_object('a', c_nm)",
        "json_build_array(c_nm)",
        "jsonb_agg(c_nm)",
        "json_agg(c_nm)",
        "JSON_OBJECT('a': c_nm)",
        "JSON_ARRAY(c_nm)",
        "JSON_SERIALIZE(c_nm)",
        "XMLELEMENT(NAME x, c_nm)",
        "XMLFOREST(c_nm)",
        "XMLCONCAT(c_nm, c_nm)",
        "XMLSERIALIZE(CONTENT c_nm AS text)",
        "XMLPARSE(CONTENT c_nm)",
        "xmlagg(c_nm)",
        "hstore(d)",
        "record_out(d)",
        "textin(record_out(d))",
    ] {
        refused(PG, &format!("SELECT {select} FROM cust_mst d"));
    }
    refused(PG, "SELECT u.x FROM cust_mst d, unnest(ARRAY[1]) AS u(x)");
    refused(PG, "SELECT 1 FROM cust_mst d JOIN ord_hdr o USING (c_id) AS j WHERE concat(j) = ''");
}

// ---------------------------------------------------------------- H1: a qualified star, part by part

#[test]
fn r3172_h1_alias_with_a_point() {
    for call in ["to_json", "to_jsonb", "row_to_json", "pg_typeof", "pg_column_size", "quote_literal", "quote_nullable"] {
        let sql = format!(
            "SELECT d.{call} FROM (SELECT public.cust_mst.* FROM public.cust_mst, (SELECT 1 AS {call}) AS \"public.cust_mst\") AS d LIMIT 1"
        );
        let rejection = guard(PG, &sql).expect_err(&sql);
        assert!(rejection.reason.contains("is not a known column"), "{sql}: {}", rejection.reason);
    }
    // Two parts never mean a sub-query, a WITH query or a table under an alias.
    refused(PG, "SELECT d.x FROM (SELECT public.cust_mst.* FROM (SELECT 1 AS x) AS \"public.cust_mst\") d");
    refused(PG, "SELECT d.c_id FROM (SELECT public.c.* FROM cust_mst c) d");
}

#[test]
fn r3172_h1_qualified_stars_that_name_a_source_still_pass() {
    passes(PG, "SELECT d.c_nm FROM (SELECT public.cust_mst.* FROM public.cust_mst) d");
    passes(PG, "SELECT d.c_nm FROM (SELECT public.cust_mst.* FROM cust_mst) d");
    passes(PG, "SELECT d.c_nm FROM (SELECT cust_mst.* FROM cust_mst) d");
    passes(PG, "SELECT d.x FROM (SELECT \"a.b\".* FROM (SELECT 1 AS x) \"a.b\") d");
}

// ---------------------------------------------------------------- N2-A: computed numbers

#[test]
fn r3172_n2a_exponents_are_small_written_numbers() {
    for select in [
        "length(CAST(power(CAST(10 AS numeric), 10000) AS text))",
        "power(10, 13)",
        "power(10, -10000)",
        "power(2, c_id)",
        "power(c_id, c_id)",
        "power(2, 3 * 4)",
        "power(2, CAST(3 AS int))",
        "exp(10000)",
        "exp(c_id)",
        "CAST(10 AS numeric) ^ 10000",
        "2 ^ c_id",
    ] {
        refused(PG, &format!("SELECT {select} FROM cust_mst"));
    }
    for select in ["POWER(10, 10000)", "POWER(c_id, c_id)", "EXP(c_id)"] {
        refused(MS, &format!("SELECT {select} FROM cust_mst"));
    }
    for select in ["power(c_id, 2)", "power(c_id, 0.5)", "power(c_id, -2)", "power(1.01, 12)", "exp(1)", "c_id ^ 2"] {
        passes(PG, &format!("SELECT {select} FROM cust_mst"));
    }
    passes(MS, "SELECT POWER(c_id, 2), EXP(1) FROM cust_mst");
}

#[test]
fn r3172_n2a_computed_numbers_joined_with_text_are_counted() {
    let many = |one: &str, n: usize| vec![one; n].join(", ");
    for one in ["power(c_id, 2)", "exp(1)", "c_id ^ 2"] {
        too_long(&format!("SELECT concat({}) FROM cust_mst", many(one, 101)));
        passes(PG, &format!("SELECT concat({}) FROM cust_mst", many(one, 5)));
    }
    // Built in an inner query and joined outside it.
    let columns = many("s", 100);
    too_long(&format!("SELECT concat({columns}) FROM (SELECT power(10, 2) AS s FROM cust_mst) x"));
}

#[test]
fn r3172_n2a_products_and_powers_over_levels() {
    // A WITH chain that squares doubles the digits at each step.
    let squares = |levels: usize, first: &str, step: &str| {
        let steps: Vec<String> = (1..=levels).map(|n| format!("l{n} AS (SELECT {step} AS s FROM l{})", n - 1)).collect();
        format!("WITH l0 AS (SELECT {first} AS s FROM cust_mst), {} SELECT CAST(s AS text) FROM l{levels}", steps.join(", "))
    };
    too_long(&squares(20, "c_id", "s * s"));
    too_long(&squares(7, "c_id", "s * s"));
    too_long(&squares(2, "c_id", "power(s, 12)"));
    too_long(&squares(20, "c_id", "(SELECT s * s)"));
    too_long("SELECT CAST(power(power(c_id, 12), 12) AS text) FROM cust_mst");
    too_long("SELECT CAST(1e60000 * 1e60000 AS text)");
    passes(PG, &squares(6, "c_id", "s * s"));
    // Side by side is not one over the other.
    let sums = vec!["(SELECT sum(qty * rate) FROM ord_ln)"; 20].join(", ");
    passes(PG, &format!("SELECT {sums}"));
    let from = (0..8).map(|i| format!("(SELECT sum(qty * rate) AS v FROM ord_ln) t{i}")).collect::<Vec<_>>().join(", ");
    passes(PG, &format!("SELECT t0.v FROM {from}"));
    let ctes = (0..12).map(|i| format!("c{i} AS (SELECT sum(qty * rate) AS v FROM ord_ln)")).collect::<Vec<_>>().join(", ");
    passes(PG, &format!("WITH {ctes} SELECT c0.v FROM c0"));
}

#[test]
fn r3172_n2a_other_long_numbers() {
    for select in [
        "factorial(1000)",
        "lcm(c_id, 2)",
        "numeric_mul(c_id, c_id)",
        "round(1.5, 100000)",
        "round(CAST(c_id AS numeric), c_id)",
        "trunc(1.5, -100000)",
        "length('1e100000' || '')",
        "length(CAST(CAST('1e100000' AS numeric) AS text))",
        "length(CAST(numeric '1e100000' AS text))",
        "length(CAST(coalesce(c_id, ' -1.5E+100000 ') AS text))",
    ] {
        refused(PG, &format!("SELECT {select} FROM cust_mst"));
    }
    for select in ["round(CAST(c_id AS numeric), 2)", "trunc(CAST(c_id AS numeric), -3)", "round(c_id)", "variance(c_id)"] {
        passes(PG, &format!("SELECT {select} FROM cust_mst"));
    }
    passes(PG, "SELECT c_id FROM cust_mst WHERE c_nm = '1e5'");
}

/// PostgreSQL gives an ORDER BY written after a bracketed SELECT to that SELECT, so it sees the sources inside.
#[test]
fn r3172_c1_order_by_after_a_bracketed_query() {
    for sql in [
        "(SELECT c_id FROM cust_mst d LIMIT 1) ORDER BY length(concat(d))",
        "(SELECT c_id FROM cust_mst d LIMIT 1) ORDER BY d",
        "((SELECT c_id FROM cust_mst d LIMIT 1) OFFSET 0) ORDER BY CAST(d AS text)",
        "SELECT x.c_id FROM ((SELECT c_id FROM cust_mst d LIMIT 1) ORDER BY concat(d)) x",
    ] {
        refused(PG, sql);
    }
    passes(PG, "(SELECT c_id FROM cust_mst ORDER BY 1 LIMIT 2) UNION ALL SELECT c_id FROM ord_hdr ORDER BY c_id");
    passes(PG, "SELECT c_id FROM cust_mst d ORDER BY c_id");
}
