//! ADR 0003 proof step 1: the whole guard corpus on both dialects. Nothing here runs a query on a database.

mod common;

use common::*;
use dbsc_core::{DbKind, GuardLimits};

/// Runs one list and reports every wrong verdict at once.
fn run(kind: DbKind, section: &str, list: &str, expect_allowed: bool, case_sensitive: bool) {
    let cases = corpus_list(&corpus(), section, list);
    assert!(!cases.is_empty());
    let allowed = allowed(kind, Some(case_sensitive));
    let mut wrong = Vec::new();
    for sql in &cases {
        let verdict = dbsc_guard::check(kind, sql, &allowed, &GuardLimits::default());
        match verdict {
            Ok(printed) if !expect_allowed => wrong.push(format!("ALLOWED {sql}\n   as {}", printed.as_str())),
            Err(rejection) if expect_allowed => wrong.push(format!("REFUSED {sql}\n   {}", rejection.reason)),
            _ => {}
        }
    }
    println!("{section}/{list}: {} of {} right", cases.len() - wrong.len(), cases.len());
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn postgres_attacks_are_refused() {
    run(PG, "postgres", "attack", false, false);
}

#[test]
fn postgres_report_queries_are_allowed() {
    run(PG, "postgres", "allow", true, false);
}

#[test]
fn sql_server_attacks_are_refused() {
    run(MS, "sqlserver", "attack", false, false);
}

#[test]
fn sql_server_report_queries_are_allowed() {
    run(MS, "sqlserver", "allow", true, false);
}

#[test]
fn case_sensitive_database_matches_names_exactly() {
    run(MS, "sqlserver_case_sensitive", "attack", false, true);
}

#[test]
fn case_sensitive_database_still_takes_the_exact_name() {
    run(MS, "sqlserver_case_sensitive", "allow", true, true);
}

/// ADR 0004, M3 (b): with the column of `excluded_columns` hidden, the review's forms are attacks.
#[test]
fn an_excluded_column_is_never_read() {
    let corpus = corpus();
    let section = &corpus["excluded_columns"];
    let (table, column) = section["column"].as_str().and_then(|c| c.split_once('.')).expect("table.column");
    let mut wrong = Vec::new();
    for (kind, dialect, schema) in [(PG, "postgres", "public"), (MS, "sqlserver", "dbo")] {
        let mut allowed = allowed(kind, Some(false));
        let name = format!("{schema}.{table}");
        let mut catalog = allowed.columns.as_ref().expect("columns")[&name].clone();
        catalog.push(column.into());
        allowed.catalog.insert(name, catalog);
        for (list, runs) in [("refused", false), ("cut", true)] {
            let cases = corpus_list(section, dialect, list);
            assert!(!cases.is_empty());
            for sql in &cases {
                match dbsc_guard::check(kind, sql, &allowed, &GuardLimits::default()) {
                    Ok(printed) if !runs => wrong.push(format!("{dialect} ALLOWED {sql}\n   as {}", printed.as_str())),
                    Ok(printed) if printed.as_str().to_ascii_lowercase().contains(column) => {
                        wrong.push(format!("{dialect} NAMES the column {sql}\n   as {}", printed.as_str()))
                    }
                    Err(rejection) if runs => wrong.push(format!("{dialect} REFUSED {sql}\n   {}", rejection.reason)),
                    _ => {}
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
