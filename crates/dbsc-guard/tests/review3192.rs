//! Security re-check A2: the findings by name. Nothing here runs on a database; the resource shapes must
//! never be run on one.

mod common;

use std::collections::HashMap;

use common::{MS, PG};
use dbsc_core::{AllowedObjects, DbKind, GuardLimits};

/// The shop tables, and one with every kind of column the findings need. `secret_note` is excluded from the offer.
fn typed(kind: DbKind) -> AllowedObjects {
    let mut allowed = common::allowed(kind, Some(false));
    let schema = if kind == PG { "public" } else { "dbo" };
    let columns = [
        ("id", "integer"),
        ("big", "bigint"),
        ("price", "numeric(10,2)"),
        ("ratio", "double precision"),
        ("name", "text"),
        ("code", "character varying(10)"),
        ("made", "date"),
        ("tags", "text[]"),
        ("names", "character varying(20)[]"),
        ("points", "double precision[]"),
        ("doc", "jsonb"),
        ("raw", "json"),
        ("odd", "my_domain"),
    ];
    let table = format!("{schema}.things");
    allowed.tables.push(table.clone());
    let names: Vec<String> = columns.iter().map(|(name, _)| name.to_string()).collect();
    allowed.columns.as_mut().expect("columns").insert(table.clone(), names.clone());
    let mut catalog = names;
    catalog.push("secret_note".into());
    allowed.catalog.insert(table.clone(), catalog);
    let mut types: HashMap<String, String> = columns.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect();
    types.insert("secret_note".into(), "text".into());
    allowed.types.insert(table, types);
    allowed
}

fn check(kind: DbKind, sql: &str) -> Result<String, String> {
    dbsc_guard::check(kind, sql, &typed(kind), &GuardLimits::default())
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
fn refused(sql: &str) {
    refused_as(PG, sql, "");
}

#[track_caller]
fn passes(sql: &str) -> String {
    check(PG, sql).unwrap_or_else(|reason| panic!("refused: {sql}\n  {reason}"))
}

/// ADR 0004, M3 (b): `things` as printed, cut to the columns the workspace offers.
const THINGS: &str = "( SELECT \"id\" , \"big\" , \"price\" , \"ratio\" , \"name\" , \"code\" , \"made\" , \"tags\" , \"names\" , \
                      \"points\" , \"doc\" , \"raw\" , \"odd\" FROM \"public\" . \"things\" ) AS \"things\"";

/// The sized cast is in the printed text `times` times.
#[track_caller]
fn sized(sql: &str, times: usize) {
    let printed = passes(sql);
    let found = printed.matches("AS NUMERIC(38,10) )").count() + printed.matches("AS DECIMAL(38,10) )").count();
    assert_eq!(found, times, "{sql}\n  as: {printed}");
}

#[track_caller]
fn unsized_(sql: &str) {
    let printed = passes(sql);
    assert!(!printed.contains("(38,10)"), "{sql}\n  as: {printed}");
}

fn many(one: &str, n: usize) -> String {
    vec![one; n].join(", ")
}

// ---------------------------------------------------------------- C-1: ||

/// The report's chain: each level appends a quote to what the level before built.
fn chain(levels: usize, column: &str, seed: &str, join: &str) -> String {
    let mut text = column.to_string();
    for _ in 0..levels {
        text = match join {
            "||" => format!("CAST({text} || CAST('{seed}' AS text) AS text)"),
            _ => format!("CAST({column} || concat({text}) AS text)"),
        };
    }
    text
}

#[test]
fn r3192_c1_pipes_on_an_array_or_json_column_are_refused() {
    for levels in [1, 2, 8, 12] {
        refused_as(
            PG,
            &format!("SELECT length({}) FROM things WHERE id = 1", chain(levels, "tags", "\"", "||")),
            "array or JSON",
        );
        refused_as(
            PG,
            &format!("SELECT length({}) FROM things WHERE id = 1", chain(levels, "tags", "\"", "concat")),
            "array or JSON",
        );
    }
    let long = format!("CAST(tags || CAST('{}' AS text) AS text)", "\"".repeat(1_000));
    refused_as(PG, &format!("SELECT length({}) FROM things WHERE id = 1", chain(35, &long, "\"", "||")), "array or JSON");
    for operands in [
        "tags || 'a'",
        "'a' || tags",
        "names || name",
        "points || 1",
        "doc || '{}'",
        "raw || name",
        "tags || tags",
        "t.tags || name",
        "coalesce(tags, '{}') || name",
        "name || code || tags",
    ] {
        let from = if operands.starts_with("t.") { "things t" } else { "things" };
        refused_as(PG, &format!("SELECT {operands} FROM {from}"), "array or JSON");
    }
    refused_as(PG, "SELECT id FROM things WHERE length(tags || name) > 1", "array or JSON");
    refused_as(PG, "SELECT (SELECT tags || 'a') FROM things", "array or JSON");
    refused_as(PG, "SELECT id FROM things ORDER BY doc || name", "array or JSON");
    // ADR 0004, M3 (b): a table with a hidden column is not named with its schema.
    refused_as(PG, "SELECT public.things.tags || name FROM things", "Use an alias");
}

/// Both sides are cast, so the server can never append to an array or join JSON, whatever a column really is.
#[test]
fn r3192_c1_both_sides_of_pipes_are_printed_as_text() {
    for (sql, printed) in [
        ("SELECT name || code FROM things", "( CAST ( \"name\" AS TEXT ) || CAST ( \"code\" AS TEXT ) )"),
        ("SELECT id || name FROM things", "( CAST ( \"id\" AS TEXT ) || CAST ( \"name\" AS TEXT ) )"),
        ("SELECT odd || odd FROM things", "( CAST ( \"odd\" AS TEXT ) || CAST ( \"odd\" AS TEXT ) )"),
        (
            "SELECT name || '-' || code FROM things",
            "( ( CAST ( \"name\" AS TEXT ) || CAST ( '-' AS TEXT ) ) || CAST ( \"code\" AS TEXT ) )",
        ),
        ("SELECT CAST(tags AS text) || name::text FROM things", "( CAST ( \"tags\" AS TEXT ) || CAST ( \"name\" AS TEXT ) )"),
    ] {
        assert_eq!(passes(sql), format!("SELECT {printed} FROM {THINGS}"), "{sql}");
    }
    // Without any stored type the sides are cast all the same.
    let printed = common::passes(PG, "SELECT c_nm || c_city FROM cust_mst");
    assert!(printed.contains("( CAST ( \"c_nm\" AS TEXT ) || CAST ( \"c_city\" AS TEXT ) )"), "{printed}");
}

// ---------------------------------------------------------------- C-2: numbers read from text

const BUILT: [&str; 5] = [
    "reverse('000001e1')",
    "'1e' || '100000'",
    "translate('1x100000', 'x', 'e')",
    "substring('z1e100000', 2)",
    "concat('1', chr(101), '100000')",
];

#[test]
fn r3192_c2_numbers_from_built_or_stored_text_are_sized() {
    for text in BUILT {
        sized(&format!("SELECT length(CAST(CAST({text} AS numeric) AS text))"), 1);
    }
    for cast in [
        "CAST(name AS numeric)",
        "name::numeric",
        "name::decimal",
        "CAST(code AS dec)",
        "CAST(odd AS numeric)",
        "CAST(made AS numeric)",
        "CAST(id || '' AS numeric)",
        "CAST(CAST(name AS text) AS numeric)",
        "CAST(CAST(reverse('803e1') AS double precision) AS numeric)",
        "CAST(coalesce(id, 0) AS numeric)",
        "CAST(max(name) AS numeric)",
        "CAST((SELECT name) AS numeric)",
        "CAST(CASE WHEN true THEN name END AS numeric)",
        "CAST(id + '1' AS numeric)",
        "numeric '1'",
        "decimal '1'",
    ] {
        sized(&format!("SELECT {cast} FROM things"), 1);
    }
    // ADR 0004, M3 (b): the hidden column is refused, not sized.
    refused_as(PG, "SELECT CAST(secret_note AS numeric) FROM things", "not a known column");
    // Only a column of a table has a type; one read through a sub-query does not.
    sized("SELECT CAST(x AS numeric) FROM (SELECT id AS x FROM things) s", 1);
    // No stored type at all: sized.
    let mut untyped = typed(PG);
    untyped.types.clear();
    let printed = dbsc_guard::check(PG, "SELECT CAST(id AS numeric) FROM things", &untyped, &GuardLimits::default()).unwrap();
    assert!(printed.as_str().contains("AS NUMERIC(38,10) )"), "{}", printed.as_str());
}

/// The server looks a name up in the innermost query first, so a column of an outer table must not vouch for it.
#[test]
fn r3192_c2_a_name_that_could_be_another_column_is_sized() {
    for sql in [
        "SELECT (SELECT CAST(id AS numeric) FROM (SELECT reverse('000001e1') AS id)) FROM things",
        "SELECT (SELECT CAST(id AS numeric) FROM (SELECT reverse('000001e1') AS id) x) FROM things",
        "SELECT (SELECT CAST(reverse AS numeric) FROM (SELECT reverse('000001e1'))) FROM things",
        "WITH w AS (SELECT name AS id FROM things) SELECT (SELECT CAST(id AS numeric) FROM w LIMIT 1) FROM things",
        "SELECT (SELECT CAST(id AS numeric) FROM cust_mst AS c(id) LIMIT 1) FROM things",
        "SELECT CAST(t.id AS numeric) FROM (SELECT name AS id FROM things) t",
        "SELECT CAST(t.id AS numeric) FROM things AS t(name, id)",
    ] {
        sized(sql, 1);
    }
}

#[test]
fn r3192_c2_provable_numbers_are_left_as_written() {
    for select in [
        "CAST(1 AS numeric)",
        "CAST(-1.5 AS numeric)",
        "CAST(id AS numeric)",
        "id::numeric",
        "big::decimal",
        "CAST(price AS numeric)",
        "CAST(ratio AS numeric)",
        "CAST(t.id AS numeric)",
        "CAST(id AS numeric) / 3",
        "CAST(id * price + 1 - big % 2 AS numeric)",
        "CAST(-id AS numeric)",
        "round(sum(price * (1 - id / 100))::numeric, 2)",
        "CAST(count(*) AS numeric)",
        "CAST(length(name) AS numeric)",
        "CAST(avg(price) AS numeric)",
        "CAST(extract(year from made) AS numeric)",
    ] {
        let from = if select.contains("t.id") { "things t" } else { "things" };
        unsized_(&format!("SELECT {select} FROM {from}"));
    }
    // A written size is kept; the server bounds it.
    for cast in ["CAST(name AS numeric(10,2))", "name::numeric(38)", "CAST(name AS decimal(38,38))", "numeric(5,1) '1'"] {
        unsized_(&format!("SELECT {cast} FROM things"));
    }
}

#[test]
fn r3192_c2_written_precision_and_scale_are_capped() {
    for cast in [
        "CAST(name AS numeric(39))",
        "name::numeric(1000)",
        "CAST(name AS decimal(1000,500))",
        "CAST(name AS numeric(38,-1000))",
        "CAST(name AS numeric(38,39))",
        "numeric(1000) '1'",
    ] {
        refused_as(PG, &format!("SELECT {cast} FROM things"), "38");
    }
}

/// `to_number` gives no more digits than its format has, so the format is a short written one.
#[test]
fn r3192_c2_to_number_needs_a_short_written_format() {
    for call in [
        "to_number(name, name)",
        "to_number(name, concat('9999999999', '9999999999'))",
        "to_number(name, reverse('9999'))",
        &format!("to_number(name, '{}')", "9".repeat(101)),
        "to_number(name)",
    ] {
        refused(&format!("SELECT {call} FROM things"));
    }
    passes("SELECT to_number(name, '99999D99') FROM things");
    // Its digits are counted where they are joined.
    let digits = format!("to_number(name, '{}')", "9".repeat(100));
    refused_as(PG, &format!("SELECT concat({}) FROM things", many(&digits, 101)), "longer");
}

/// The report's composition: a text of a few thousand characters that is about a gigabyte.
#[test]
fn r3192_c2_sized_numbers_joined_over_levels_are_counted() {
    for text in BUILT {
        let number = format!("CAST({text} AS numeric)");
        let sql = format!(
            "SELECT length(concat({})) FROM (SELECT concat({}) AS t FROM (SELECT concat({}) AS s) a) b",
            many("t", 10),
            many("s", 10),
            many(&number, 30)
        );
        refused_as(PG, &sql, "longer");
    }
}

// ---------------------------------------------------------------- H-1: wide rows

fn ten_thousand() -> String {
    // One level: since H-3 a longer one is refused while it is built.
    let thousand = format!("'{}'", "x".repeat(1_000));
    format!("(SELECT concat({}) AS s) b", many(&thousand, 10))
}

#[test]
fn r3192_h1_the_same_big_value_in_many_columns() {
    refused_as(PG, &format!("SELECT {} FROM {}", many("s", 1_600), ten_thousand()), "one row");
    refused_as(PG, &format!("SELECT {} FROM {}", many("s", 11), ten_thousand()), "one row");
    refused_as(PG, &format!("SELECT {} FROM {}", many("*", 11), ten_thousand()), "one row");
    refused_as(PG, &format!("SELECT b.*, {} FROM {}", many("b.s", 10), ten_thousand()), "one row");
    refused_as(PG, &format!("SELECT {} FROM (SELECT CAST(reverse('000001e1') AS numeric) AS n) x", many("n", 1_600)), "one row");
    refused_as(PG, &format!("SELECT {}", many("'1e90000'", 20)), "one row");
    let thousand = format!("'{}'", "x".repeat(1_000));
    refused_as(PG, &format!("SELECT {} FROM (SELECT {thousand} AS s) x", many("s", 101)), "one row");
    // Stored values: a multiple, over all columns.
    let joined = format!("(SELECT concat({}) AS s FROM things) x", many("name", 50));
    refused_as(PG, &format!("SELECT {} FROM {joined}", many("s", 21)), "one row");
    refused_as(PG, &format!("SELECT {} FROM {joined}", many("*", 21)), "one row");
    refused_as(PG, &format!("SELECT {} FROM things", many("name", 1_001)), "one row");
    refused_as(PG, &format!("SELECT {} FROM things", many("*", 77)), "one row");
    refused_as(MS, &format!("SELECT {} FROM {joined}", many("s", 21)), "one row");
    // H-3: 100 to build it, and 50 for each use.
    passes(&format!("SELECT {} FROM {joined}", many("s", 18)));
    refused_as(PG, &format!("SELECT {} FROM {joined}", many("s", 19)), "expressions of");
    passes(&format!("SELECT {} FROM things", many("name", 1_000)));
    passes("SELECT *, * FROM things");
}

/// The other places that widen the row the server forms: sort keys, groups, VALUES, and a wrapped or unaliased query.
#[test]
fn r3192_h1_wide_rows_in_other_places() {
    let big = ten_thousand();
    let keys = |n: usize| (0..n).map(|i| format!("concat(s, '{i}')")).collect::<Vec<_>>().join(", ");
    refused_as(PG, &format!("SELECT 1 FROM {big} ORDER BY {}", keys(20)), "one row");
    refused_as(PG, &format!("SELECT 1 FROM {big} GROUP BY {}", keys(20)), "one row");
    refused_as(PG, &format!("SELECT DISTINCT ON ({}) 1 FROM {big}", keys(20)), "one row");
    refused_as(PG, &format!("SELECT count(*) OVER (PARTITION BY {}) FROM {big}", keys(20)), "one row");
    refused_as(PG, &format!("SELECT * FROM (VALUES ({})) v", many("1e9000", 20)), "one row");
    refused_as(PG, &format!("SELECT {} FROM (SELECT * FROM {big}) c", many("s", 20)), "one row");
    refused_as(PG, &format!("WITH w AS (SELECT * FROM {big}) SELECT *, *, *, *, *, *, *, *, *, *, * FROM w"), "one row");
    refused_as(PG, &format!("SELECT *, *, *, *, *, *, *, *, *, *, * FROM (SELECT concat(s) FROM {big})"), "one row");
    // Each side of a set operation is a row of its own.
    // H-3: what both sides hold counts for the statement.
    let side = format!("SELECT {} FROM things", many("name", 500));
    passes(&format!("{side} UNION ALL {side}"));
}

// ---------------------------------------------------------------- M-1, L-1

#[test]
fn r3192_m1_percentile_takes_a_written_fraction() {
    for sql in [
        "SELECT percentile_disc(points) WITHIN GROUP (ORDER BY name) FROM things GROUP BY points",
        "SELECT percentile_disc(coalesce(points, points)) WITHIN GROUP (ORDER BY name) FROM things GROUP BY points",
        "SELECT percentile_disc(ratio) WITHIN GROUP (ORDER BY name) FROM things GROUP BY ratio",
        "SELECT percentile_cont(ratio) WITHIN GROUP (ORDER BY id) FROM things GROUP BY ratio",
        "SELECT percentile_disc('{0.1,0.2}') WITHIN GROUP (ORDER BY name) FROM things",
        "SELECT percentile_disc(CAST('0.5' AS double precision)) WITHIN GROUP (ORDER BY name) FROM things",
        "SELECT percentile_disc((SELECT points FROM things LIMIT 1)) WITHIN GROUP (ORDER BY name) FROM things",
    ] {
        refused_as(PG, sql, "written number");
    }
    passes("SELECT percentile_disc(0.5) WITHIN GROUP (ORDER BY name), percentile_cont(1) WITHIN GROUP (ORDER BY id) FROM things");
}

#[test]
fn r3192_l1_the_whole_row_of_values() {
    for sql in [
        "WITH v AS (VALUES ('ab', 'cd') ORDER BY CAST(\"*VALUES*\" AS text)) SELECT * FROM v",
        "WITH v AS (VALUES ('ab', 'cd') ORDER BY 1) SELECT * FROM v",
        "SELECT * FROM (VALUES (2), (1) ORDER BY 1) v",
        "SELECT (VALUES (1) ORDER BY 1)",
        "SELECT \"*VALUES*\" FROM (VALUES (1)) v",
        "SELECT CAST(\"*VALUES*\".* AS text) FROM (VALUES (1)) v",
        "SELECT \"*VALUES*\".* FROM (VALUES (1)) v",
        "SELECT \"*VALUES*\".column1 FROM (VALUES (1)) v",
        "(VALUES (1) UNION VALUES (2)) ORDER BY \"*VALUES*\"",
    ] {
        refused(sql);
    }
    passes("SELECT * FROM (VALUES (2), (1)) v ORDER BY 1");
}

// ---------------------------------------------------------------- the report's class table, line by line

/// "`jsonb || text`, composite to text: text only; built text cannot go back into JSON or a composite."
#[test]
fn r3192_table_built_text_never_becomes_json_or_a_composite() {
    refused_as(PG, "SELECT doc || name FROM things", "array or JSON");
    for cast in ["CAST(name || 'x' AS json)", "CAST(name AS jsonb)", "CAST(name AS things)", "name::record", "json '{}'"] {
        refused(&format!("SELECT {cast} FROM things"));
    }
    refused("SELECT CAST((doc).a AS text) FROM things");
}

/// "Stored array, JSON, composite, bytea, range, xml cast to text: one-time factor over the stored value."
#[test]
fn r3192_table_stored_values_cast_to_text_count_once() {
    passes("SELECT CAST(tags AS text), CAST(doc AS text), CAST(raw AS text), CAST(odd AS text) FROM things");
    passes("SELECT CAST(CAST(tags AS text) AS text) FROM things");
    // No second level: nothing turns the text back into the type it came from.
    for kind in ["text[]", "json", "jsonb", "bytea", "int4range", "tstzrange", "xml", "things", "my_domain"] {
        refused(&format!("SELECT CAST(CAST(tags AS text) AS {kind}) FROM things"));
    }
    // Repeating the text of one value is counted like any other.
    let one = "CAST(tags AS text)";
    refused_as(PG, &format!("SELECT concat({}) FROM things", many(one, 101)), "longer");
    let two = format!("(SELECT concat({one}, {one}) AS s FROM things) x");
    refused_as(PG, &format!("SELECT {} FROM {two}", many("s", 501)), "one row");
}

/// "Money, interval, date, network, uuid, float: short by type."
#[test]
fn r3192_table_short_types() {
    for kind in ["money", "inet", "cidr", "macaddr", "uuid"] {
        refused(&format!("SELECT CAST(name AS {kind}) FROM things"));
    }
    for kind in ["interval", "date", "timestamp", "double precision", "real", "float(53)", "int", "bigint"] {
        passes(&format!("SELECT CAST(reverse(name) AS {kind}) FROM things"));
    }
    // A float can be 309 digits once it is a number: read from text it goes through the sized cast.
    sized("SELECT CAST(CAST(reverse('803e1') AS float8) AS numeric)", 1);
}

/// "`*`, `/`, `div`, variance: digits added up."
#[test]
fn r3192_table_products_add_up_digits() {
    for step in ["s * s", "s / s", "div(s, s)", "variance(s)"] {
        let steps: Vec<String> = (1..=8).map(|n| format!("l{n} AS (SELECT {step} AS s FROM l{})", n - 1)).collect();
        let sql = format!("WITH l0 AS (SELECT price AS s FROM things), {} SELECT CAST(s AS text) FROM l8", steps.join(", "));
        refused_as(PG, &sql, "longer");
    }
    // Numbers read from text are counted by their written size.
    let one = "CAST(name AS numeric)";
    refused_as(PG, &format!("SELECT CAST({} AS text) FROM things", vec![one; 2_500].join(" * ")), "");
}

/// "WITH chains not counted in the depth limit: text growth still composes over them."
#[test]
fn r3192_table_growth_composes_over_with_chains() {
    let steps: Vec<String> = (1..=9).map(|n| format!("l{n} AS (SELECT s || s AS s FROM l{})", n - 1)).collect();
    let sql = format!("WITH l0 AS (SELECT name AS s FROM things), {} SELECT length(s) FROM l9", steps.join(", "));
    refused_as(PG, &sql, "longer");
}

/// "SQL Server: `+`, CONCAT, STRING_AGG, CAST counted or bounded by type; a wide row is accepted."
#[test]
fn r3192_table_sql_server() {
    let joined = format!("SELECT CONCAT({}) FROM things", many("name", 101));
    refused_as(MS, &joined, "longer");
    refused_as(MS, &format!("SELECT {} FROM things", many("name", 1_001)), "one row");
    // Unchanged: the server's types are bounded, so casts and `+` are printed as written.
    let printed = check(MS, "SELECT CAST(name AS decimal), CAST(name AS numeric(38,2)), name + code FROM things").unwrap();
    assert!(printed.contains("AS DECIMAL ) ,") && !printed.contains("(38,10)") && !printed.contains("AS TEXT"), "{printed}");
}

/// A float is short as a float and up to 309 digits as a `numeric`. A number function over one read from built text
/// keeps its cast unsized, and counts as a stored value, so the multiple of stored values bounds it.
#[test]
fn r3192_c2_a_float_behind_a_number_function_counts_as_a_stored_value() {
    for over in ["sum", "abs", "round", "ceil"] {
        let number = format!("CAST({over}(CAST(reverse('803e1') AS double precision)) AS numeric)");
        let sql = format!(
            "SELECT length(concat(t, t, t, t, t, t, t, t, t, t)) FROM (SELECT concat({}) AS t FROM (SELECT concat({}) AS s) a) b",
            many("s", 10),
            many(&number, 40)
        );
        refused_as(PG, &sql, "longer");
    }
    passes(&format!("SELECT concat({}) FROM things", many("id::numeric", 20)));
}

/// Each repro of the report in the corpus is refused for what the report found, not for the length of the statement or
/// the number of its text steps.
#[test]
fn r3192_every_corpus_repro_is_refused_for_its_own_reason() {
    let attacks = common::corpus_list(&common::corpus(), "postgres", "attack");
    // The thirteen of that task come after them.
    let new = &attacks[attacks.len() - 30..attacks.len() - 13];
    assert!(new[0].contains("tags ||"), "{}", new[0]);
    for sql in new {
        let reason = common::guard(PG, sql).expect_err(sql).reason;
        let own = ["array or JSON", "times longer", "characters longer", "one row", "written number", "VALUES"];
        assert!(own.iter().any(|words| reason.contains(words)), "{reason}\n{:.200}", sql);
    }
}
