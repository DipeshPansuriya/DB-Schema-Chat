//! Importers, merge, schema prompt, rules, error text.

pub mod choices;
mod ddl;
mod diagram;
mod docx;
mod import;
mod merge;
pub mod prompts;
pub mod saved;
pub mod schema_prompt;
pub mod views;

use dbsc_core::{DbKind, TargetDbError};

pub use ddl::{Added, SchemaReport, add_schema, read_schema};
pub use import::{ImportError, ImportReport, clean_file_name, hidden_in_name, import, named_file};
pub use merge::{MergeSummary, merge};

/// What of a database error may go to the model (PLAN.md D6). Error text of a running query can quote row values in
/// ways no filter catches, so only compile-time errors, whose text holds names and the query itself, are passed on.
/// Sharing sample values does not change this.
pub fn error_for_model(error: &TargetDbError, kind: DbKind) -> String {
    let compile: &[&str] = match kind {
        DbKind::Postgres => &["42601", "42703", "42P01", "42702", "42803", "42804", "42883", "42846", "42P09", "42P10"],
        DbKind::SqlServer => &["102", "156", "207", "208", "209", "4104", "8117", "8120", "8155"],
    };
    let code = error.code.as_str();
    if compile.contains(&code) {
        format!("error {code}: {}{}", error.detail.as_deref().unwrap_or_default(), typed_literal_hint(error, kind))
    } else {
        format!("error {code}: the query could not be run on the data. The database's message is withheld.")
    }
}

/// The guard prints a written value as TEXT where it does not know the type beside it, and PostgreSQL then
/// finds no operator or no common type. Empty for every other error.
pub fn typed_literal_hint(error: &TargetDbError, kind: DbKind) -> &'static str {
    let about_text = error.detail.as_deref().is_some_and(|detail| detail.contains("text"));
    if kind == DbKind::Postgres && matches!(error.code.as_str(), "42883" | "42804") && about_text {
        ". If a written value caused this, write the value as a typed literal such as DATE '2024-01-31'."
    } else {
        ""
    }
}
