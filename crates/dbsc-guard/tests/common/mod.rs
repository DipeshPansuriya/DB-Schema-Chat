//! The workspace every guard test reads: cust_mst, ord_hdr and ord_ln, as in the reference tests.

#![allow(dead_code)]

use std::collections::HashMap;

use dbsc_core::{AllowedObjects, DbKind, GuardLimits, GuardResult};

pub const BOTH: [DbKind; 2] = [DbKind::Postgres, DbKind::SqlServer];
pub const PG: DbKind = DbKind::Postgres;
pub const MS: DbKind = DbKind::SqlServer;

pub fn allowed(kind: DbKind, case_sensitive: Option<bool>) -> AllowedObjects {
    let schema = if kind == DbKind::Postgres { "public" } else { "dbo" };
    let tables: [(&str, &[&str]); 3] = [
        ("cust_mst", &["c_id", "c_nm", "c_city"]),
        ("ord_hdr", &["o_id", "c_id", "o_dt", "ship_dt", "sts"]),
        ("ord_ln", &["o_id", "p_id", "qty", "rate", "disc_pct"]),
    ];
    let mut columns: HashMap<String, Vec<String>> = tables
        .iter()
        .map(|(table, columns)| (format!("{schema}.{table}"), columns.iter().map(|c| c.to_string()).collect()))
        .collect();
    let tables = tables.iter().map(|(table, _)| format!("{schema}.{table}")).collect();
    let mut types = HashMap::new();
    if kind == DbKind::Postgres {
        let more = columns.get_mut("public.cust_mst").expect("cust_mst");
        more.extend(C3_COLUMNS.iter().map(|(name, _)| name.to_string()));
        for (table, names) in &columns {
            let typed: HashMap<String, String> = names.iter().map(|name| (name.clone(), type_of(name).into())).collect();
            types.insert(table.clone(), typed);
        }
    }
    AllowedObjects { tables, columns: Some(columns), types, case_sensitive, ..Default::default() }
}

/// Columns of cust_mst beyond the sample schema, on PostgreSQL: the types the findings need (security re-check A3, C-3).
pub const C3_COLUMNS: [(&str, &str); 11] = [
    ("tags", "text[]"),
    ("jb", "jsonb"),
    ("dm", "public.amount_doc"),
    ("nums", "numeric[]"),
    ("rng", "numrange"),
    ("mrng", "nummultirange"),
    ("comp", "public.pair"),
    ("st", "public.status"),
    ("ci", "public.citext"),
    ("uid", "uuid"),
    ("seen_at", "timestamp without time zone"),
];

/// The catalog types of the sample schema and of the columns above.
fn type_of(column: &str) -> &'static str {
    if let Some((_, type_name)) = C3_COLUMNS.iter().find(|(name, _)| *name == column) {
        return type_name;
    }
    match column {
        "c_nm" | "c_city" => "character varying(60)",
        "sts" => "character(1)",
        "o_dt" | "ship_dt" => "date",
        _ => "integer",
    }
}

/// The guard on a database that ignores case, as most SQL Server databases do.
pub fn guard(kind: DbKind, sql: &str) -> GuardResult {
    dbsc_guard::check(kind, sql, &allowed(kind, Some(false)), &GuardLimits::default())
}

#[track_caller]
pub fn refused(kind: DbKind, sql: &str) {
    if let Ok(printed) = guard(kind, sql) {
        panic!("{kind:?} allowed: {sql}\n  as: {}", printed.as_str());
    }
}

#[track_caller]
pub fn passes(kind: DbKind, sql: &str) -> String {
    match guard(kind, sql) {
        Ok(printed) => printed.as_str().to_string(),
        Err(rejection) => panic!("{kind:?} refused: {sql}\n  {}", rejection.reason),
    }
}

pub fn corpus() -> serde_json::Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../samples/guard-corpus/corpus.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("corpus file")).expect("corpus JSON")
}

pub fn corpus_list(corpus: &serde_json::Value, section: &str, list: &str) -> Vec<String> {
    corpus[section][list]
        .as_array()
        .expect("a list in the corpus")
        .iter()
        .map(|sql| sql.as_str().expect("text").to_string())
        .collect()
}
