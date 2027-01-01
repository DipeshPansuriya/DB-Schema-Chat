//! The schema of a workspace from one SQL file, with no database connection (ADR 0006). The file is read and never
//! run, and it is not kept: only what was read from it.

use axum::Json;
use axum::extract::multipart::MultipartRejection;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Multipart, Query, State};
use axum::response::IntoResponse;
use dbsc_core::rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use dbsc_core::{DbKind, KnowledgeModel, Store};
use dbsc_knowledge::{ImportError, add_schema, clean_file_name, merge, named_file, read_schema};
use serde::Deserialize;
use serde_json::json;

use crate::http::{Fail, Owned, Reply, is_owner};
use crate::{App, Shared, caps, sources};

#[derive(Deserialize)]
pub(crate) struct Of {
    dialect: String,
    /// `add`, or left out to replace.
    mode: Option<String>,
}

/// A connection is the only source of its own schema.
fn no_connection_saved(db: &Connection, wid: i64) -> Result<(), Fail> {
    let saved: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM connections WHERE workspace_id=?1)", [wid], |r| r.get(0))?;
    if saved {
        let message = "This workspace has a database connection. Read its schema, or remove the connection first.";
        return Err(Fail::conflict("HAS_CONNECTION", message));
    }
    Ok(())
}

pub(crate) async fn replace(
    State(app): State<Shared>,
    Owned { user, wid, session }: Owned,
    query: Result<Query<Of>, QueryRejection>,
    form: Result<Multipart, MultipartRejection>,
) -> Reply {
    // On a server the owner alone gives a file (ADR 0006, 9): the stored schema is not counted in the limits of an
    // account. Refused before anything of the body is read.
    let hosted = app.public_host.is_some();
    if hosted && !is_owner(&app, user)? {
        return Err(caps::reached("This demo does not take a schema file yet."));
    }
    let (kind, mode) = query
        .ok()
        .and_then(|Query(of)| Some((DbKind::from_id(&of.dialect)?, of.mode)))
        .ok_or_else(|| Fail::invalid("Database type is postgres or sqlserver."))?;
    let add = match mode.as_deref() {
        None => false,
        Some("add") => true,
        Some(_) => return Err(Fail::invalid("The mode is add, or it is left out.")),
    };
    let form = form.map_err(|_| Fail::invalid("Send a file."))?;
    no_connection_saved(&app.store.connect()?, wid)?;
    let place = sources::claim_place(&app, user)?;
    // Reading takes up to about 250 times the size of a file, so a server takes it as small as an uploaded SQL file:
    // about 32 MB.
    let (path, content) = sources::receive(&app, user, session, form, caps::SQL_BYTES).await?;
    // Not on a request worker. The place goes with the work, which goes on even when the client leaves.
    let answer = tokio::task::spawn_blocking(move || {
        let _place = place;
        store(&app, wid, kind, add, sources::base_name(&path), &content)
    })
    .await
    .map_err(|_| Fail::Internal("reading a schema file"))??;
    Ok(Json(answer).into_response())
}

/// The shop of the samples, built into the program: its schema file, and the files that describe it. No rows.
const SAMPLE_SCHEMA: (&str, &[u8]) =
    ("shop-postgres.schema.sql", include_bytes!("../../../samples/schema-only/shop-postgres.schema.sql"));
const SAMPLE_DETAILS: [(&str, &[u8]); 2] = [
    ("description.md", include_bytes!("../../../samples/shop/description.md")),
    ("dictionary.csv", include_bytes!("../../../samples/shop/dictionary.csv")),
];

/// Fills the new workspace `wid` as a person would who gives it these files.
pub(crate) fn sample(app: &App, wid: i64) -> Result<(), Fail> {
    let (name, schema) = SAMPLE_SCHEMA;
    store(app, wid, DbKind::Postgres, false, name, schema)?;
    for (name, content) in SAMPLE_DETAILS {
        sources::import(app, wid, name, content)?;
    }
    Ok(())
}

/// The schema as read, as it is stored.
fn stored_catalog(db: &Connection, wid: i64) -> Result<Option<String>, Fail> {
    Ok(db.query_row("SELECT doc_json FROM catalog WHERE workspace_id=?1", [wid], |r| r.get(0)).optional()?)
}

fn other_database(stored: &str) -> Fail {
    let name = match DbKind::from_id(stored) {
        Some(DbKind::SqlServer) => "SQL Server",
        _ => "PostgreSQL",
    };
    let message = format!("The stored tables are for {name}. Choose a file for the same database.");
    Fail::unprocessable("OTHER_DATABASE", message)
}

fn changed_meanwhile() -> Fail {
    Fail::conflict("STALE", "The schema was changed meanwhile. Try again.")
}

/// Reads the file, then writes the catalog and the knowledge in one step, or nothing.
fn store(app: &App, wid: i64, kind: DbKind, add: bool, name: &str, content: &[u8]) -> Result<serde_json::Value, Fail> {
    let name = clean_file_name(name);
    let read_at = Store::now();
    let mut db = app.store.connect()?;
    // Read before the write starts, which would keep every other writer waiting.
    let before = if add { stored_catalog(&db, wid)? } else { None };
    let bad_file = |e: ImportError| Fail::unprocessable("BAD_FILE", e.0);
    let (found, report, (updated, kept)) = match &before {
        Some(json) => {
            let stored: KnowledgeModel = serde_json::from_str(json)?;
            if stored.dialect != kind.id() {
                return Err(other_database(&stored.dialect));
            }
            let added = add_schema(content, kind, &stored, &name).map_err(bad_file)?;
            (added.model, added.report, (added.updated, added.kept))
        }
        None => {
            let (mut found, report) = read_schema(content, kind).map_err(bad_file)?;
            named_file(&mut found, &name);
            (found, report, (0, 0))
        }
    };
    let mut catalog = serde_json::to_value(&found)?;
    // The database's rule about the case of names is kept beside the tables, and more tables do not change it.
    if let Some(json) = &before
        && let Some(rule) = serde_json::from_str::<serde_json::Value>(json)?.get("caseSensitive")
    {
        catalog["caseSensitive"] = rule.clone();
    }
    let writing = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let there: bool = writing.query_row("SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1)", [wid], |r| r.get(0))?;
    if !there {
        return Err(Fail::not_found());
    }
    // A connection may have been saved while the file was read.
    no_connection_saved(&writing, wid)?;
    if add && stored_catalog(&writing, wid)? != before {
        return Err(changed_meanwhile());
    }
    writing.execute(
        "INSERT INTO catalog(workspace_id, doc_json, read_at, source, file_name) VALUES(?1, ?2, ?3, 'file', ?4)
         ON CONFLICT(workspace_id) DO UPDATE SET doc_json=excluded.doc_json, read_at=excluded.read_at,
           source=excluded.source, file_name=excluded.file_name",
        (wid, serde_json::to_string(&catalog)?, &read_at, (!name.is_empty()).then_some(&name)),
    )?;
    let (version, existing) = sources::load_from(&writing, wid)?;
    let (merged, summary) = merge(existing, found);
    sources::save_in(app, &writing, wid, version, &merged, 0)?.ok_or_else(changed_meanwhile)?;
    writing.commit()?;
    let mut answer = serde_json::to_value(report)?;
    for (key, value) in [
        ("schemaSource", json!("file")),
        ("dialect", json!(kind.id())),
        ("fileName", json!(name)),
        ("readAt", json!(read_at)),
        ("added", json!(summary.added)),
        ("removed", json!(summary.removed)),
        ("lostDescriptions", json!(summary.lost_texts)),
    ] {
        answer[key] = value;
    }
    if add {
        (answer["updated"], answer["kept"]) = (json!(updated), json!(kept));
    }
    Ok(answer)
}
