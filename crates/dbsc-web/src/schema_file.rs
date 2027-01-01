//! The schema of a workspace from one SQL file, with no database connection (ADR 0006). The file is read and never
//! run, and it is not kept: only what was read from it.

use axum::Json;
use axum::extract::multipart::MultipartRejection;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Multipart, Query, State};
use axum::response::IntoResponse;
use dbsc_core::rusqlite::{Connection, TransactionBehavior};
use dbsc_core::{DbKind, Store};
use dbsc_knowledge::{merge, named_file, read_schema};
use serde::Deserialize;
use serde_json::json;

use crate::http::{Fail, Owned, Reply, is_owner};
use crate::{App, Shared, caps, sources};

/// Characters kept of the file's name.
const MAX_NAME: usize = 200;

#[derive(Deserialize)]
pub(crate) struct Of {
    dialect: String,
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
    let kind = query
        .ok()
        .and_then(|Query(of)| DbKind::from_id(&of.dialect))
        .ok_or_else(|| Fail::invalid("Database type is postgres or sqlserver."))?;
    let form = form.map_err(|_| Fail::invalid("Send a file."))?;
    no_connection_saved(&app.store.connect()?, wid)?;
    let place = sources::claim_place(&app, user)?;
    // Reading takes up to about 250 times the size of a file, so a server takes it as small as an uploaded SQL file:
    // about 32 MB.
    let (path, content) = sources::receive(&app, user, session, form, caps::SQL_BYTES).await?;
    // Not on a request worker. The place goes with the work, which goes on even when the client leaves.
    let answer = tokio::task::spawn_blocking(move || {
        let _place = place;
        store(&app, wid, kind, sources::base_name(&path), &content)
    })
    .await
    .map_err(|_| Fail::Internal("reading a schema file"))??;
    Ok(Json(answer).into_response())
}

/// Reads the file, then writes the catalog and the knowledge in one step, or nothing.
fn store(app: &App, wid: i64, kind: DbKind, name: &str, content: &[u8]) -> Result<serde_json::Value, Fail> {
    let (mut found, report) = read_schema(content, kind).map_err(|e| Fail::unprocessable("BAD_FILE", e.0))?;
    let name: String = name.chars().take(MAX_NAME).collect();
    let read_at = Store::now();
    let mut db = app.store.connect()?;
    let writing = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let there: bool = writing.query_row("SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1)", [wid], |r| r.get(0))?;
    if !there {
        return Err(Fail::not_found());
    }
    // A connection may have been saved while the file was read.
    no_connection_saved(&writing, wid)?;
    writing.execute(
        "INSERT INTO catalog(workspace_id, doc_json, read_at, source, file_name) VALUES(?1, ?2, ?3, 'file', ?4)
         ON CONFLICT(workspace_id) DO UPDATE SET doc_json=excluded.doc_json, read_at=excluded.read_at,
           source=excluded.source, file_name=excluded.file_name",
        (wid, serde_json::to_string(&found)?, &read_at, &name),
    )?;
    named_file(&mut found, &name);
    let (version, existing) = sources::load_from(&writing, wid)?;
    let (merged, summary) = merge(existing, found);
    sources::save_in(app, &writing, wid, version, &merged, 0)?
        .ok_or_else(|| Fail::conflict("STALE", "The schema was changed meanwhile. Try again."))?;
    writing.commit()?;
    let mut answer = serde_json::to_value(report)?;
    for (key, value) in [
        ("schemaSource", json!("file")),
        ("dialect", json!(kind.id())),
        ("fileName", json!(name)),
        ("readAt", json!(read_at)),
        ("added", json!(summary.added)),
        ("removed", json!(summary.removed)),
    ] {
        answer[key] = value;
    }
    Ok(answer)
}
