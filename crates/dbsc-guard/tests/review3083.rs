//! Fix round A, step 1 (PLAN.md 10.10, ADR 0004): the repros of security review 3083 that the guard closes, by
//! name. Nothing here runs on a database; the resource shapes must never be run on one.

mod common;

use common::*;
use dbsc_core::{DbKind, GuardLimits};

/// Refused, and because of the size of what it could build.
#[track_caller]
fn too_long(kind: DbKind, sql: &str) {
    let rejection = guard(kind, sql).expect_err(sql);
    assert!(rejection.reason.contains("longer"), "{kind:?} {sql}: {}", rejection.reason);
}

#[track_caller]
fn not_allowed(kind: DbKind, sql: &str, function: &str) {
    let rejection = guard(kind, sql).expect_err(sql);
    assert_eq!(rejection.reason, format!("Function {function} is not allowed."), "{sql}");
}

fn written(n: usize) -> String {
    format!("'{}'", "x".repeat(n))
}

fn empties(n: usize) -> String {
    vec!["''"; n].join(", ")
}

/// `levels` queries around `inner`, each building `select` from the column `s` of the one inside it.
fn levels(select: &str, inner: &str, levels: usize) -> String {
    (0..levels).fold(inner.to_string(), |sql, n| format!("SELECT {select} AS s FROM ({sql}) t{n}"))
}

// ---------------------------------------------------------------- C1

#[test]
fn r3083_c1_array_to_string_nested() {
    for n in [10, 1_000] {
        let (a, b, c) = (written(n), written(n), written(n));
        let sql = format!(
            "SELECT length(array_to_string(string_to_array(array_to_string(string_to_array({a}, NULL), {b}), NULL), {c}))"
        );
        not_allowed(PG, &sql, "array_to_string");
    }
    not_allowed(PG, "SELECT array_to_string(c_nm, ',') FROM cust_mst", "array_to_string");
}

#[test]
fn r3083_c1_string_to_array_is_refused() {
    for n in [10, 1_000] {
        not_allowed(PG, &format!("SELECT cardinality(string_to_array({}, NULL))", written(n)), "string_to_array");
    }
    not_allowed(PG, "SELECT string_to_array(c_nm, ' ') FROM cust_mst", "string_to_array");
}

#[test]
fn r3083_c1_concat_ws_written_separator() {
    let separator = written(1_000);
    for kind in BOTH {
        // 101 separators of 1,000 characters.
        too_long(kind, &format!("SELECT concat_ws({separator}, {})", empties(102)));
        // H-3: the separators are held where written and again in the result.
        passes(kind, &format!("SELECT concat_ws({separator}, {})", empties(50)));
        // A separator that is a stored value is counted between every pair as well.
        too_long(kind, &format!("SELECT concat_ws(c_nm, {}) FROM cust_mst", empties(102)));
        passes(kind, "SELECT concat_ws(', ', c_nm, c_city) FROM cust_mst");
    }
}

#[test]
fn r3083_c1_concat_ws_900_empty_arguments() {
    let empty = empties(900);
    for (kind, length) in [(PG, "length"), (MS, "LEN")] {
        too_long(kind, &format!("SELECT {length}(concat_ws(concat_ws({}, {empty}), {empty}))", written(1_000)));
    }
}

#[test]
fn r3083_c1_replace_needs_written_find_and_with() {
    for kind in BOTH {
        for arguments in ["c_nm, c_city, 'x'", "c_nm, 'a', c_city", "c_nm, 'a', concat('b', 'c')", "c_nm, 'a', NULL"] {
            let rejection = guard(kind, &format!("SELECT replace({arguments}) FROM cust_mst")).expect_err(arguments);
            assert!(rejection.reason.contains("written text"), "{arguments}: {}", rejection.reason);
        }
        passes(kind, "SELECT replace(c_nm, 'Ltd', 'Limited') FROM cust_mst");
        // 34 times 34 is past the limit, 10 times 10 is at it.
        too_long(kind, &format!("SELECT replace(replace(c_nm, 'a', {0}), 'a', {0}) FROM cust_mst", written(34)));
        passes(kind, &format!("SELECT replace(replace(c_nm, 'a', {0}), 'a', {0}) FROM cust_mst", written(10)));
    }
    passes(MS, "SELECT REPLACE(c_nm, N'é', N'e') FROM cust_mst");
    // SQL Server: a collation can match less than what is written ('ss' finds the one character U+00DF, measured in
    // server_truth), so each match counts as one character: 6 times 6 times 6, not 3 times 3 times 3.
    let three = "replace(replace(replace(c_nm, 'ss', 'abcdef'), 'ss', 'abcdef'), 'ss', 'abcdef')";
    too_long(MS, &format!("SELECT {three} FROM cust_mst"));
    passes(PG, &format!("SELECT {three} FROM cust_mst"));
}

#[test]
fn r3083_c1_array_agg_cross_join() {
    not_allowed(PG, "SELECT array_agg(CAST(a.c_nm AS char(1000))) FROM cust_mst a, cust_mst b, cust_mst c", "array_agg");
    not_allowed(PG, "SELECT array_agg(c_nm) FROM cust_mst", "array_agg");
}

#[test]
fn r3083_c1_string_agg_four_way_join() {
    not_allowed(PG, "SELECT string_agg(a.c_nm, ',') FROM cust_mst a, cust_mst b, cust_mst c, cust_mst d", "string_agg");
    not_allowed(PG, "SELECT string_agg(c_nm, ',') FROM cust_mst", "string_agg");
}

#[test]
fn r3083_c1_string_agg_is_printed_with_nvarchar_4000() {
    assert_eq!(
        passes(MS, "SELECT STRING_AGG(c_nm, ', ') FROM cust_mst"),
        "SELECT STRING_AGG ( CAST ( [c_nm] AS NVARCHAR(4000) ) , ', ' ) FROM [dbo] . [cust_mst]"
    );
    let printed = passes(MS, "SELECT STRING_AGG(CAST(c_nm AS nvarchar(60)), N', ') WITHIN GROUP (ORDER BY c_nm) FROM cust_mst");
    assert!(printed.contains("STRING_AGG ( CAST ( CAST ( [c_nm] AS NVARCHAR(60) ) AS NVARCHAR(4000) ) , N', ' )"), "{printed}");
    let joined = passes(MS, "SELECT STRING_AGG(a.c_nm, ',') FROM cust_mst a, cust_mst b, cust_mst c, cust_mst d");
    assert!(joined.contains("CAST ( [a] . [c_nm] AS NVARCHAR(4000) )"), "{joined}");
    refused(MS, "SELECT STRING_AGG(c_nm) FROM cust_mst");
    refused(MS, "SELECT STRING_AGG(c_nm, ',', ',') FROM cust_mst");
}

#[test]
fn r3083_c1_growth_and_written_size_compose_across_levels() {
    for kind in BOTH {
        // 2 to the 6th is 64 times a stored value, 2 to the 7th is 128.
        passes(kind, &levels("concat(s, s)", "SELECT c_nm AS s FROM cust_mst", 6));
        too_long(kind, &levels("concat(s, s)", "SELECT c_nm AS s FROM cust_mst", 7));
        // Written characters alone: 2,000 doubled 6 times is 128,000 while the growth is only 64.
        let base = format!("SELECT concat({0}, {0}) AS s", written(1_000));
        // H-3: every level's copies are held, and added up over the statement.
        passes(kind, &levels("concat(s, s)", &base, 3));
        too_long(kind, &levels("concat(s, s)", &base, 4));
        // All calls of one statement together: 1,000 times a stored value at most.
        let call = |n: usize| format!("concat({})", vec!["c_nm"; n].join(", "));
        // H-3: the columns and what each call gives are both held, 1,000 times a stored value in all.
        passes(kind, &format!("SELECT {} FROM cust_mst", vec![call(90); 5].join(", ")));
        too_long(kind, &format!("SELECT {} FROM cust_mst", vec![call(90); 6].join(", ")));
        too_long(kind, &format!("SELECT {} FROM cust_mst", vec![call(90); 12].join(", ")));
    }
    // A sized char pads to its length, so it counts as written characters.
    let padded = vec!["CAST('' AS char(1000))"; 101].join(", ");
    too_long(PG, &format!("SELECT concat({padded})"));
    // A number written with an exponent is as long as its value.
    too_long(PG, "SELECT concat(1e60000, 1e60000)");
}

#[test]
fn r3083_c1_format_must_be_written() {
    for (kind, function) in [(PG, "to_char"), (MS, "FORMAT")] {
        for format in ["c_nm", "concat('YY', 'YY')", "NULL", &written(101)] {
            let sql = format!("SELECT {function}(o_dt, {format}) FROM ord_hdr, cust_mst");
            let rejection = guard(kind, &sql).expect_err(&sql);
            assert!(rejection.reason.contains("format"), "{sql}: {}", rejection.reason);
        }
        passes(kind, &format!("SELECT {function}(o_dt, 'yyyy-MM') FROM ord_hdr"));
        passes(kind, &format!("SELECT {function}(o_dt, {}) FROM ord_hdr", written(100)));
        // 100 characters count as 1,000, so 102 of them pass the limit of 100,000.
        let one = format!("{function}(o_dt, {})", written(100));
        let many = format!("concat({})", vec![one; 51].join(", "));
        let limits = GuardLimits { max_sql_length: 100_000, ..GuardLimits::default() };
        let sql = format!("SELECT concat({many}, {many}) FROM ord_hdr");
        let rejection = dbsc_guard::check(kind, &sql, &allowed(kind, Some(false)), &limits).expect_err(&sql);
        assert!(rejection.reason.contains("longer"), "{}", rejection.reason);
    }
}

/// The whole allow-list by size class, so that an addition or a move shows in review.
#[test]
fn r3083_c1_function_list_by_class() {
    let common_scalar = "count sum avg row_number rank dense_rank ntile percent_rank cume_dist abs round ceiling floor \
                         power sqrt exp log log10 sign year month day";
    let common_not_longer = "min max percentile_cont percentile_disc lag lead first_value last_value lower upper trim \
                             ltrim rtrim substring left right reverse coalesce nullif greatest least";
    let postgres_scalar = "stddev stddev_pop stddev_samp variance var_pop var_samp bool_and bool_or every bit_and bit_or \
                           corr covar_pop covar_samp regr_avgx regr_avgy regr_count regr_intercept regr_r2 regr_slope \
                           regr_sxx regr_sxy regr_syy now current_date current_time current_timestamp localtime \
                           localtimestamp clock_timestamp statement_timestamp transaction_timestamp date_trunc date_part \
                           date_bin extract age isfinite justify_days justify_hours justify_interval to_date \
                           to_timestamp make_date make_time make_timestamp make_timestamptz make_interval timezone \
                           length char_length character_length octet_length position strpos starts_with ascii chr \
                           array_length cardinality ceil ln mod trunc div cbrt pi degrees radians sin cos tan \
                           asin acos atan atan2 gcd width_bucket num_nulls num_nonnulls";
    let server_scalar = "count_big stdev stdevp var varp approx_count_distinct checksum_agg getdate getutcdate \
                         sysdatetime sysutcdatetime sysdatetimeoffset current_timestamp dateadd datediff datediff_big \
                         datepart datename datetrunc date_bucket datefromparts datetimefromparts datetime2fromparts \
                         datetimeoffsetfromparts smalldatetimefromparts timefromparts switchoffset todatetimeoffset \
                         eomonth isdate len datalength charindex patindex ascii unicode char nchar square pi degrees \
                         radians sin cos tan asin acos atan atn2 cot isnumeric";
    for (kind, classes) in [
        (
            PG,
            vec![
                ("Scalar", format!("{common_scalar} {postgres_scalar}")),
                ("NotLonger", format!("{common_not_longer} mode nth_value substr split_part initcap btrim translate")),
                ("Joined", "concat concat_ws overlay".to_string()),
                ("Replaced", "replace".to_string()),
                ("Formatted", "to_char to_number".to_string()),
                ("Rows", "generate_series".to_string()),
            ],
        ),
        (
            MS,
            vec![
                ("Scalar", format!("{common_scalar} {server_scalar}")),
                (
                    "NotLonger",
                    format!("{common_not_longer} approx_percentile_cont approx_percentile_disc translate isnull choose iif"),
                ),
                ("Joined", "concat concat_ws stuff".to_string()),
                ("Replaced", "replace".to_string()),
                ("Formatted", "format".to_string()),
                ("Sized", "str".to_string()),
                ("Collected", "string_agg".to_string()),
                ("Rows", "generate_series".to_string()),
            ],
        ),
    ] {
        let mut expected: Vec<(&str, &str)> =
            classes.iter().flat_map(|(class, names)| names.split_whitespace().map(move |name| (name, *class))).collect();
        let listed = dbsc_guard::function_classes(kind);
        let mut listed: Vec<(&str, &str)> = listed.iter().map(|(name, class)| (*name, class.as_str())).collect();
        expected.sort_unstable();
        listed.sort_unstable();
        assert_eq!(listed, expected, "{kind:?}");
    }
}

// ---------------------------------------------------------------- H1

#[test]
fn r3083_h1_rename_after_natural_join() {
    refused(PG, "SELECT d.to_json FROM (SELECT * FROM (SELECT 1 AS to_json) a NATURAL JOIN (SELECT 1 AS to_json) b) AS d(z)");
    // The same through a WITH query and through brackets around the join.
    refused(
        PG,
        "WITH d(z) AS (SELECT * FROM ((SELECT 1 AS to_json) a NATURAL JOIN (SELECT 1 AS to_json) b)) SELECT d.to_json FROM d",
    );
    passes(PG, "SELECT d.z FROM (SELECT * FROM (SELECT 1 AS to_json) a NATURAL JOIN (SELECT 1 AS to_json) b) AS d(z)");
    // Rename lists over plain sources give every position, as before.
    passes(PG, "SELECT d.z, d.c_nm FROM (SELECT * FROM cust_mst) AS d(z)");
    passes(PG, "SELECT d.z, d.n FROM (SELECT c_id, 1 AS n FROM cust_mst) AS d(z)");
}

#[test]
fn r3083_h1_rename_after_using() {
    for name in ["pg_column_size", "pg_typeof", "quote_literal"] {
        refused(
            PG,
            &format!(
                "SELECT d.{name} FROM (SELECT * FROM (SELECT 1 AS {name}) a JOIN (SELECT 1 AS {name}) b USING ({name})) AS d(z)"
            ),
        );
    }
    refused(
        PG,
        "SELECT d.pg_typeof, d.quote_literal FROM (SELECT * FROM (SELECT 1 AS pg_typeof, 2 AS quote_literal) a \
         JOIN (SELECT 1 AS pg_typeof, 2 AS quote_literal) b USING (pg_typeof, quote_literal)) AS d(y, z)",
    );
    passes(PG, "SELECT d.z FROM (SELECT * FROM ord_hdr JOIN ord_ln USING (o_id)) AS d(z)");
}

#[test]
fn r3083_h1_quoted_star_of_other_case() {
    refused(
        PG,
        "SELECT q.* FROM (SELECT 1 AS other) AS \"d\", LATERAL (SELECT x.pg_typeof FROM \
         (SELECT \"d\".* FROM (SELECT 1 AS pg_typeof) AS \"D\") AS x) AS q",
    );
    passes(PG, "SELECT x.pg_typeof FROM (SELECT \"D\".* FROM (SELECT 1 AS pg_typeof) AS \"D\") AS x");
    passes(PG, "SELECT x.pg_typeof FROM (SELECT D.* FROM (SELECT 1 AS pg_typeof) AS d) AS x");
}

// ---------------------------------------------------------------- M3 (a)

#[test]
fn r3083_m3_system_schema_listed_is_refused() {
    let tables = [
        ("pg_catalog", "pg_settings"),
        ("pg_catalog", "pg_stat_activity"),
        ("information_schema", "tables"),
        ("sys", "objects"),
        ("INFORMATION_SCHEMA", "TABLES"),
        ("pg_toast", "x"),
    ];
    for kind in BOTH {
        for (schema, table) in tables {
            let mut listed = allowed(kind, Some(false));
            listed.tables.push(format!("{schema}.{table}"));
            let sql = match kind {
                PG => format!("SELECT * FROM \"{schema}\".\"{table}\""),
                _ => format!("SELECT * FROM {schema}.{table}"),
            };
            let verdict = dbsc_guard::check(kind, &sql, &listed, &GuardLimits::default());
            let rejection = verdict.expect_err(&sql);
            assert!(!rejection.fixable, "{sql}: {}", rejection.reason);
        }
    }
}

/// ADR 0004: what a statement reads travels with the printed text, with the catalog's columns (also the ones the
/// workspace hides), so that a run can compare them with the database.
#[test]
fn safe_sql_carries_the_tables_it_reads() {
    let mut allowed = common::allowed(DbKind::Postgres, None);
    let full = vec!["c_id".to_string(), "hidden".to_string()];
    allowed.catalog.insert("public.cust_mst".into(), full.clone());
    let read = |sql: &str| {
        let safe = dbsc_guard::check(DbKind::Postgres, sql, &allowed, &GuardLimits::default()).expect(sql);
        safe.tables()
            .iter()
            .map(|t| (format!("{}.{}", t.schema, t.name), t.columns.iter().map(|(n, _)| n.clone()).collect()))
            .collect::<Vec<(String, Vec<String>)>>()
    };

    assert_eq!(read("SELECT 1"), []);
    let used_twice = "WITH w AS (SELECT c_id FROM cust_mst) SELECT a.c_id FROM w a, (SELECT * FROM public.cust_mst) b";
    assert_eq!(read(used_twice), [("public.cust_mst".to_string(), full.clone())]);
    let in_a_filter = read("SELECT o_id FROM ord_hdr WHERE EXISTS (SELECT 1 FROM cust_mst)");
    let mut names: Vec<_> = in_a_filter.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["public.cust_mst", "public.ord_hdr"]);
    // Without a catalog entry the columns the guard was given are the ones to compare.
    let orders = in_a_filter.iter().find(|(name, _)| name == "public.ord_hdr").unwrap();
    assert_eq!(Some(&orders.1), allowed.columns.as_ref().unwrap().get("public.ord_hdr"));
}
