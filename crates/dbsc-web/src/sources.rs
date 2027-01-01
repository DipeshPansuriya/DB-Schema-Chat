//! The schema knowledge of a workspace and the files uploaded to describe it.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use axum::Json;
use axum::extract::multipart::{MultipartError, MultipartRejection};
use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use dbsc_core::rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use dbsc_core::{ColumnInfo, KnowledgeModel, Store, TableInfo};
use dbsc_knowledge::ImportReport;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::{Body, Fail, Owned, Reply, bad_request, is_owner, read_body};
use crate::{App, Shared, caps, views};
use dbsc_knowledge::clean_file_name;

/// Uploads in flight in the whole app (ADR 0004, M2): one upload can use hundreds of MB. Each user has one at most,
/// and one place is kept for the first account.
pub(crate) const UPLOADS: usize = 4;
/// A body that has not arrived by then is given up, so that a stalled upload does not keep its place.
const UPLOAD_READ_SECONDS: u64 = 60;

/// The users with an upload in flight, each with whether it is the first account.
pub(crate) struct Uploads {
    users: Arc<Mutex<HashMap<i64, bool>>>,
    places: usize,
}

/// One user's place. Dropping it, also on a cancelled request, frees it.
pub(crate) struct Place {
    users: Arc<Mutex<HashMap<i64, bool>>>,
    user: i64,
}

impl Uploads {
    pub(crate) fn new(places: usize) -> Self {
        Self { users: Arc::default(), places }
    }

    fn claim(&self, user: i64, owner: bool) -> Option<Place> {
        let mut users = self.users.lock().unwrap_or_else(PoisonError::into_inner);
        let others = users.values().filter(|owner| !**owner).count();
        if users.contains_key(&user) || users.len() >= self.places || (!owner && others >= self.places - 1) {
            return None;
        }
        users.insert(user, owner);
        Some(Place { users: self.users.clone(), user })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.users.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.user);
    }
}

const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;

/// `dbsc_knowledge` answers another type without naming SQL, which it reads.
const OTHER_TYPE: &str = "Use CSV, JSON, MD, TXT, DOCX, Mermaid";
const TYPES: &str = "Use CSV, JSON, MD, TXT, DOCX, Mermaid (.mmd), DBML, SQL, PNG, JPG or PDF with matching content.";

/// Public mode: these are stored without being read, so they are not taken at all.
const ATTACHMENTS: [&str; 4] = [".png", ".jpg", ".jpeg", ".pdf"];

/// `most_hosted` is the limit of public mode for this kind of file.
fn too_large(app: &App, most_hosted: usize) -> Fail {
    let limit = match app.public_host {
        Some(_) => format!("{} KB, the limit of this demo", most_hosted / 1024),
        None => "10 MB".into(),
    };
    Fail::Api(StatusCode::PAYLOAD_TOO_LARGE, "TOO_LARGE", format!("The file is larger than {limit}."))
}

/// The smaller sizes and the fewer types of public mode.
fn hosted_file(app: &App, name: &str, content: &[u8]) -> Result<(), Fail> {
    if app.public_host.is_none() {
        return Ok(());
    }
    let name = name.to_ascii_lowercase();
    if ATTACHMENTS.iter().any(|end| name.ends_with(end)) {
        let message = "This demo does not take pictures or PDF files: they would be stored without being read.";
        return Err(Fail::unprocessable("BAD_FILE", message));
    }
    if content.len() > caps::FILE_BYTES {
        return Err(too_large(app, caps::FILE_BYTES));
    }
    if name.ends_with(".sql") && content.len() > caps::SQL_BYTES {
        let message = format!("The SQL file is larger than {} KB, the limit of this demo.", caps::SQL_BYTES / 1024);
        return Err(Fail::unprocessable("BAD_FILE", message));
    }
    Ok(())
}

/// Version 0 and an empty model before anything was saved.
pub(crate) fn load(app: &App, wid: i64) -> Result<(i64, KnowledgeModel), Fail> {
    load_from(&app.store.connect()?, wid)
}

/// `load` inside a write that is already open.
pub(crate) fn load_from(db: &Connection, wid: i64) -> Result<(i64, KnowledgeModel), Fail> {
    let row: Option<(i64, String)> = db
        .query_row("SELECT version, doc_json FROM knowledge WHERE workspace_id=?1", [wid], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    match row {
        Some((version, json)) => Ok((version, serde_json::from_str(&json)?)),
        None => Ok((0, KnowledgeModel::default())),
    }
}

/// What the last schema read found: the only source of what exists (ADR 0004). `Fail` until it was read.
pub(crate) fn catalog(app: &App, wid: i64) -> Result<KnowledgeModel, Fail> {
    let json: Option<String> =
        app.store.connect()?.query_row("SELECT doc_json FROM catalog WHERE workspace_id=?1", [wid], |r| r.get(0)).optional()?;
    let Some(json) = json else {
        return Err(Fail::unprocessable(
            "NO_SCHEMA",
            "The schema of this database has not been read yet. Read the schema again.",
        ));
    };
    Ok(serde_json::from_str(&json)?)
}

pub(crate) fn has_catalog(app: &App, wid: i64) -> Result<bool, Fail> {
    let found = app.store.connect()?.query_row("SELECT 1 FROM catalog WHERE workspace_id=?1", [wid], |_| Ok(())).optional()?;
    Ok(found.is_some())
}

/// Drops from `doc` every table and column the catalog does not have.
pub(crate) fn narrow(doc: &mut KnowledgeModel, catalog: &KnowledgeModel) {
    let real: HashMap<(&str, &str), HashSet<&str>> = catalog
        .tables
        .iter()
        .map(|t| ((t.schema.as_str(), t.name.as_str()), t.columns.iter().map(|c| c.name.as_str()).collect()))
        .collect();
    doc.tables.retain_mut(|table| {
        let Some(columns) = real.get(&(table.schema.as_str(), table.name.as_str())) else {
            return false;
        };
        table.columns.retain(|column| columns.contains(column.name.as_str()));
        true
    });
}

/// A database has every table once and every column of a table once, and so does a stored document.
fn lists_twice(doc: &KnowledgeModel) -> bool {
    let mut tables = HashSet::new();
    doc.tables.iter().any(|table| {
        let mut columns = HashSet::new();
        !tables.insert((table.schema.as_str(), table.name.as_str()))
            || table.columns.iter().any(|c| !columns.insert(c.name.as_str()))
    })
}

/// The new version, or `None` when someone saved since `expected`. `beside` is the size of a file stored with it.
pub(crate) fn save(app: &App, wid: i64, expected: i64, doc: &KnowledgeModel, beside: usize) -> Result<Option<i64>, Fail> {
    let mut db = app.store.connect()?;
    // One write at a time, so that the sizes looked at are those written over.
    let writing = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let saved = save_in(app, &writing, wid, expected, doc, beside)?;
    writing.commit()?;
    Ok(saved)
}

/// `save` inside a write that is already open. The only place that writes the schema knowledge, so public mode's limit
/// on it holds for every way of saving.
pub(crate) fn save_in(
    app: &App,
    writing: &Connection,
    wid: i64,
    expected: i64,
    doc: &KnowledgeModel,
    beside: usize,
) -> Result<Option<i64>, Fail> {
    let Some(next) = expected.checked_add(1) else { return Ok(None) };
    let json = serde_json::to_string(doc)?;
    caps::knowledge(app, writing, wid, json.len(), beside)?;
    let changed = if expected == 0 {
        writing.execute(
            "INSERT OR IGNORE INTO knowledge(workspace_id, version, doc_json, updated_at) VALUES(?1, ?2, ?3, ?4)",
            (wid, next, json, Store::now()),
        )?
    } else {
        writing.execute(
            "UPDATE knowledge SET version=?1, doc_json=?2, updated_at=?3 WHERE workspace_id=?4 AND version=?5",
            (next, json, Store::now(), wid, expected),
        )?
    };
    Ok((changed == 1).then_some(next))
}

pub(crate) async fn knowledge(State(app): State<Shared>, Owned { wid, .. }: Owned) -> Reply {
    let (version, doc) = load(&app, wid)?;
    let problems = views::problems(&app, wid, &doc)?;
    Ok(Json(json!({ "version": version, "doc": doc, "viewProblems": problems })).into_response())
}

#[derive(Deserialize)]
pub(crate) struct KnowledgeUpdate {
    #[serde(default)]
    version: i64,
    doc: Option<KnowledgeModel>,
}

pub(crate) async fn save_knowledge(
    State(app): State<Shared>,
    Owned { wid, .. }: Owned,
    Body(body): Body<KnowledgeUpdate>,
) -> Reply {
    let mut doc = body.doc.ok_or_else(|| Fail::invalid("Nothing to save."))?;
    // Before any other work, which is meant for a document as a database has it.
    if lists_twice(&doc) {
        return Err(Fail::invalid("The document lists a table or a column twice."));
    }
    // Without a catalog every table would be dropped, so nothing is saved before the schema is read.
    narrow(&mut doc, &catalog(&app, wid)?);
    let stale = || Fail::conflict("STALE", "Someone saved a newer version. Reload and try again.");
    // The views stay as stored, whatever was sent: only the view route makes or confirms one. They are those of the
    // version that is replaced, so a client that names a later version cannot write over a view saved meanwhile.
    let (stored_version, stored) = load(&app, wid)?;
    if stored_version != body.version {
        return Err(stale());
    }
    mark_edits(&mut doc, &stored);
    doc.views = stored.views;
    let version = save(&app, wid, body.version, &doc, 0)?.ok_or_else(stale)?;
    Ok(Json(json!({ "version": version })).into_response())
}

/// A text that differs from the stored one was written by the person who saves it, whatever the client says about it:
/// a later schema read keeps it. The name of a file behind a text is the server's alone: it stays with a text that is
/// unchanged and goes with an edit.
fn mark_edits(doc: &mut KnowledgeModel, stored: &KnowledgeModel) {
    let tables: HashMap<(&str, &str), &TableInfo> =
        stored.tables.iter().map(|t| ((t.schema.as_str(), t.name.as_str()), t)).collect();
    for table in &mut doc.tables {
        let before = tables.get(&(table.schema.as_str(), table.name.as_str()));
        let same = before.filter(|b| b.meaning == table.meaning && b.usage == table.usage);
        table.file = same.map(|b| b.file.clone()).unwrap_or_default();
        if same.is_none() && !table.meaning.is_empty() {
            table.origin = "user".into();
        }
        let columns: HashMap<&str, &ColumnInfo> = before.iter().flat_map(|b| &b.columns).map(|c| (c.name.as_str(), c)).collect();
        for column in &mut table.columns {
            let same = columns.get(column.name.as_str()).filter(|w| w.meaning == column.meaning);
            column.file = same.map(|w| w.file.clone()).unwrap_or_default();
            if same.is_none() && !column.meaning.is_empty() {
                column.origin = "user".into();
            }
        }
    }
    let joins: HashMap<(&str, &str), &str> =
        stored.joins.iter().map(|j| ((j.from.as_str(), j.to.as_str()), j.file.as_str())).collect();
    for join in &mut doc.joins {
        join.file = joins.get(&(join.from.as_str(), join.to.as_str())).map_or_else(String::new, |f| (*f).to_string());
    }
    let words: HashMap<(&str, &str), &str> =
        stored.glossary.iter().map(|g| ((g.term.as_str(), g.meaning.as_str()), g.file.as_str())).collect();
    for term in &mut doc.glossary {
        term.file = words.get(&(term.term.as_str(), term.meaning.as_str())).map_or_else(String::new, |f| (*f).to_string());
    }
}

/// The part named `file`, after the whole form was read.
async fn file_part(mut form: Multipart) -> Result<Option<(String, Vec<u8>)>, MultipartError> {
    let mut found = None;
    while let Some(field) = form.next_field().await? {
        let wanted = found.is_none() && field.name().is_some_and(|n| n.eq_ignore_ascii_case("file"));
        let file_name = field.file_name().map(String::from);
        let bytes = field.bytes().await?;
        if let (true, Some(file_name)) = (wanted, file_name) {
            found = Some((file_name, bytes.to_vec()));
        }
    }
    Ok(found)
}

/// The one place of `user` for a file being read, claimed before its body is.
pub(crate) fn claim_place(app: &App, user: i64) -> Result<Place, Fail> {
    let waiting = match app.public_host {
        Some(_) => "Another file is being read, and this demo reads one at a time. Try again in a minute.",
        None => "Another file is being read. Try again when it is done.",
    };
    app.uploads.claim(user, is_owner(app, user)?).ok_or_else(|| Fail::conflict("BUSY", waiting))
}

/// The name and content of the file a request sends: there, not empty, not over the limit of any upload, and in public
/// mode not over `most_hosted`.
pub(crate) async fn receive(
    app: &App,
    user: i64,
    session: i64,
    form: Multipart,
    most_hosted: usize,
) -> Result<(String, Vec<u8>), Fail> {
    // A request far over the limit is cut off while it is read; that is the same refusal as below.
    let Some(read) = read_body(app, Some((user, session)), UPLOAD_READ_SECONDS, file_part(form)).await? else {
        let message = format!("The file did not arrive within {UPLOAD_READ_SECONDS} seconds. Send it again.");
        return Err(Fail::Api(StatusCode::REQUEST_TIMEOUT, "UPLOAD_TIMEOUT", message));
    };
    let (path, content) = read
        .map_err(|e| if e.status() == StatusCode::PAYLOAD_TOO_LARGE { too_large(app, most_hosted) } else { bad_request() })?
        // A form with no file chosen sends an empty part without a name.
        .filter(|(name, bytes)| !name.is_empty() || !bytes.is_empty())
        .ok_or_else(|| Fail::invalid("Choose a file."))?;
    if content.is_empty() {
        return Err(Fail::invalid("The file is empty."));
    }
    let most = if app.public_host.is_some() { most_hosted } else { MAX_FILE_BYTES };
    if content.len() > most {
        return Err(too_large(app, most_hosted));
    }
    Ok((path, content))
}

/// The file's name without any folder a client sent with it.
pub(crate) fn base_name(path: &str) -> &str {
    path.rsplit(std::path::is_separator).next().unwrap_or_default()
}

pub(crate) async fn upload(
    State(app): State<Shared>,
    Owned { user, wid, session }: Owned,
    form: Result<Multipart, MultipartRejection>,
) -> Reply {
    let form = form.map_err(|_| Fail::invalid("Send a file."))?;
    let place = claim_place(&app, user)?;
    // A full account is told before its file is read.
    caps::file(&app, user, 0)?;
    let (path, content) = receive(&app, user, session, form, caps::FILE_BYTES).await?;
    hosted_file(&app, &path, &content)?;
    caps::file(&app, user, content.len())?;
    // Parsing a large file takes long, so not on a request worker. The place goes with the work, which goes on even
    // when the client leaves.
    let report = tokio::task::spawn_blocking(move || {
        let _place = place;
        import(&app, wid, &path, &content)
    })
    .await
    .map_err(|_| Fail::Internal("reading an upload"))??;
    Ok(Json(report).into_response())
}

pub(crate) fn import(app: &App, wid: i64, path: &str, content: &[u8]) -> Result<ImportReport, Fail> {
    // A saved connection whose schema was not read gets the catalog's own message.
    if !crate::connection::is_saved(app, wid)? && !has_catalog(app, wid)? {
        return Err(Fail::unprocessable("NO_SCHEMA", "Connect the database first, so uploads can be matched to real tables."));
    }
    let real = catalog(app, wid)?;
    let (version, mut doc) = load(app, wid)?;
    if doc.tables.is_empty() {
        return Err(Fail::unprocessable("NO_SCHEMA", "No tables were read from the database, so there is nothing to match."));
    }
    narrow(&mut doc, &real);
    let name = base_name(path);
    let report = dbsc_knowledge::import(&mut doc, name, content, &app.limits)
        .map_err(|e| Fail::unprocessable("BAD_FILE", if e.0.starts_with(OTHER_TYPE) { TYPES.to_string() } else { e.0 }))?;
    narrow(&mut doc, &real);
    if app.public_host.is_some() && serde_json::to_string(&doc)?.len() > caps::KNOWLEDGE_BYTES {
        let message = "With this file the descriptions of the workspace would be too large for this demo.";
        return Err(Fail::unprocessable("BAD_FILE", message));
    }
    save(app, wid, version, &doc, content.len())?
        .ok_or_else(|| Fail::conflict("STALE", "The schema was changed meanwhile. Upload again."))?;
    let kind = match name.rsplit_once('.') {
        Some((_, extension)) if !extension.is_empty() => format!(".{}", extension.to_lowercase()),
        _ => String::new(),
    };
    app.store.connect()?.execute(
        "INSERT INTO sources(workspace_id, file_name, type, content, report_json, created_at) VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
        (wid, clean_file_name(name), kind, content, serde_json::to_string(&report)?, Store::now()),
    )?;
    Ok(report)
}

pub(crate) async fn list(State(app): State<Shared>, Owned { wid, .. }: Owned) -> Reply {
    let db = app.store.connect()?;
    let mut statement =
        db.prepare("SELECT file_name, report_json, created_at FROM sources WHERE workspace_id=?1 ORDER BY id DESC")?;
    let rows = statement
        .query_map([wid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<Vec<(String, String, String)>, _>>()?;
    let list = rows
        .into_iter()
        .map(|(file_name, report, created_at)| {
            let report: Value = serde_json::from_str(&report)?;
            Ok(json!({ "fileName": file_name, "report": report, "createdAt": created_at }))
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    Ok(Json(list).into_response())
}
