//! The rule text of the prompt (PLAN.md 11.3, step 1) must never teach a form the guard refuses: every form it tells
//! the model to write passes the guard of its dialect, and every form it forbids is refused. No database is used.

use std::collections::HashMap;

use dbsc_core::{AllowedObjects, DbKind, GuardLimits, TargetDatabase};
use dbsc_db::{PostgresDatabase, SqlServerDatabase};

fn allowed(schema: &str) -> AllowedObjects {
    let name = format!("{schema}.ord_hdr");
    let columns = ["o_id", "o_dt", "c_nm", "amt_txt"];
    let types = ["integer", "date", "text", "text"];
    AllowedObjects {
        tables: vec![name.clone()],
        columns: Some(HashMap::from([(name.clone(), columns.map(String::from).to_vec())])),
        catalog: HashMap::from([(name.clone(), columns.map(String::from).to_vec())]),
        types: HashMap::from([(name, columns.into_iter().zip(types).map(|(c, t)| (c.into(), t.into())).collect())]),
        case_sensitive: Some(false),
    }
}

fn check(database: &dyn TargetDatabase, schema: &str, taught: &[&str], refused: &[&str]) {
    let allowed = allowed(schema);
    for sql in taught {
        if let Err(rejection) = database.guard(sql, &allowed) {
            panic!("the prompt teaches what the guard refuses: {sql}: {}", rejection.reason);
        }
    }
    for sql in refused {
        assert!(database.guard(sql, &allowed).is_err(), "the prompt forbids what the guard allows: {sql}");
    }
}

#[test]
fn postgres_rules_teach_only_what_the_guard_allows() {
    let taught = [
        "SELECT o_id FROM ord_hdr WHERE o_dt >= DATE '2024-01-31'",
        "SELECT o_id FROM ord_hdr WHERE o_dt < DATE '2024-01-31' + INTERVAL '1 day'",
        "SELECT date_trunc('month', o_dt) AS month, COUNT(*) AS orders FROM ord_hdr GROUP BY 1",
        "SELECT c_nm FROM ord_hdr WHERE c_nm ILIKE '%pune%' LIMIT 10",
        "SELECT CAST(amt_txt AS numeric(12,2)) AS amount FROM ord_hdr",
        "SELECT amt_txt::numeric(12,2) AS amount FROM ord_hdr",
    ];
    let refused = [
        "SELECT string_agg(c_nm, ', ') FROM ord_hdr",
        "SELECT array_agg(c_nm) FROM ord_hdr",
        "SELECT ARRAY[1, 2]",
        "SELECT c_nm::jsonb ->> 'a' FROM ord_hdr",
    ];
    check(&PostgresDatabase::new(GuardLimits::default()), "public", &taught, &refused);
}

#[test]
fn sql_server_rules_teach_only_what_the_guard_allows() {
    let taught = [
        "SELECT TOP (10) [o_id], [c_nm] FROM [dbo].[ord_hdr]",
        "SELECT o_id FROM ord_hdr WHERE o_dt >= DATEFROMPARTS(2024, 1, 31)",
        "SELECT o_id FROM ord_hdr WHERE o_dt < DATEADD(day, 1, '2024-01-31')",
        "SELECT o_id FROM ord_hdr WHERE c_nm = N'पुणे'",
        "SELECT CAST(amt_txt AS decimal(12,2)) AS amount FROM ord_hdr",
    ];
    let refused = ["SELECT o_id FROM ord_hdr LIMIT 10"];
    check(&SqlServerDatabase::new(GuardLimits::default()), "dbo", &taught, &refused);
}

#[test]
fn the_forms_checked_above_are_the_ones_in_the_dialect_rules() {
    let postgres = DbKind::Postgres.prompt_rules();
    for form in ["DATE '2024-01-31'", "+ INTERVAL '1 day'", "date_trunc", "ILIKE", "LIMIT", "numeric(12,2)"] {
        assert!(postgres.contains(form), "{form}");
    }
    let server = DbKind::SqlServer.prompt_rules();
    for form in ["[brackets]", "TOP (n)", "DATEFROMPARTS", "DATEADD", "'2024-01-31'", "N'...'", "decimal(12,2)"] {
        assert!(server.contains(form), "{form}");
    }
}
