//! Workspaces and their settings.

use std::collections::HashSet;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::http::header::LOCATION;
use axum::response::{IntoResponse, Response};
use dbsc_core::Store;
use dbsc_core::rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::{Body, Fail, Owned, Reply, User, is_owner};
use crate::{App, Shared, ask, caps, cloud, schema_file};

/// `settings_json`: query limits and data sharing of one workspace. Older stored fields are ignored.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct WorkspaceSettings {
    pub max_rows: i64,
    pub timeout_seconds: i64,
    /// Off: no value of a column is written into a prompt (ADR 0004, N2).
    pub share_data_values: bool,
    /// Also to a cloud model, with `share_data_values` on. Off when absent (ADR 0002, section 2).
    pub share_data_values_cloud: bool,
    /// Questions are answered on this computer only. Only a stored `false` lets them out, so absent is `true`
    /// (ADR 0002, section 11).
    pub local_only: bool,
    /// "Open in Superset" (PLAN.md 16.9): address and database number both set, or it is off. Not secrets.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub superset_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superset_database_id: Option<i64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub superset_schema: String,
}

impl Default for WorkspaceSettings {
    fn default() -> Self {
        Self {
            max_rows: 500,
            timeout_seconds: 30,
            share_data_values: true,
            share_data_values_cloud: false,
            local_only: true,
            superset_url: String::new(),
            superset_database_id: None,
            superset_schema: String::new(),
        }
    }
}

impl WorkspaceSettings {
    fn problem(&self) -> Option<&'static str> {
        if !(1..=5000).contains(&self.max_rows) {
            Some("Max rows is 1 to 5000.")
        } else if !(1..=300).contains(&self.timeout_seconds) {
            Some("Timeout is 1 to 300 seconds.")
        } else if self.superset_url.is_empty() != self.superset_database_id.is_none() {
            Some("Fill in both the Superset address and the database number, or neither.")
        } else if !self.superset_url.is_empty() && !superset_address(&self.superset_url) {
            Some("Superset address: https://, or http:// for localhost only, with no user name, ? or #.")
        } else if self.superset_database_id.is_some_and(|id| !(1..=i64::from(i32::MAX)).contains(&id)) {
            Some("Database number in Superset is 1 to 2147483647.")
        } else if self.superset_schema.chars().count() > 128 || self.superset_schema.chars().any(char::is_control) {
            Some("Superset schema is 128 characters at most, on one line.")
        } else {
            None
        }
    }

    fn links_to_superset(&self) -> bool {
        !self.superset_url.is_empty() || self.superset_database_id.is_some() || !self.superset_schema.is_empty()
    }

    fn without_superset(self) -> Self {
        Self { superset_url: String::new(), superset_database_id: None, superset_schema: String::new(), ..self }
    }

    pub fn load(db: &Connection, wid: i64) -> Result<Self, Fail> {
        let json: String = db.query_row("SELECT settings_json FROM workspaces WHERE id=?1", [wid], |r| r.get(0))?;
        Ok(serde_json::from_str(&json)?)
    }
}

/// `https://`, or `http://` for this computer, then a host, an optional port and a plain path. So no user name, password,
/// query or fragment can be in it. `web/superset.js` checks a stored address again before it makes a link.
fn superset_address(address: &str) -> bool {
    let (rest, plain) = match (address.strip_prefix("https://"), address.strip_prefix("http://")) {
        (Some(rest), _) => (rest, false),
        (None, Some(rest)) => (rest, true),
        (None, None) => return false,
    };
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let mut parts = rest.split('/');
    let authority = parts.next().unwrap_or_default();
    let (host, port) = authority.split_once(':').map_or((authority, None), |(host, port)| (host, Some(port)));
    let made_of =
        |text: &str, more: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c));
    address.len() <= 200
        && made_of(host, ".-")
        && port.is_none_or(|port| made_of(port, "") && port.parse::<u16>().is_ok_and(|port| port > 0))
        && (!plain || host == "localhost" || host == "127.0.0.1")
        && parts.all(|part| made_of(part, "._~-") && part != "." && part != "..")
}

/// The row of `app_settings` with the highest workspace number ever given out.
const LAST_ID: &str = "lastWorkspaceId";

/// The counter only goes up.
fn keep_number(db: &Connection, id: i64) -> Result<(), Fail> {
    db.execute(
        "INSERT INTO app_settings(key, value) VALUES(?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value=MAX(CAST(value AS INTEGER), CAST(excluded.value AS INTEGER))",
        (LAST_ID, id),
    )?;
    Ok(())
}

/// Adds `schemaSource` and `dialect` of the stored schema to `body`; without one, neither is there.
fn add_schema(body: &mut Value, source: Option<String>, dialect: Option<String>) {
    let Some(source) = source else { return };
    body["schemaSource"] = if source == "file" { "file" } else { "database" }.into();
    if let Some(dialect) = dialect.filter(|dialect| !dialect.is_empty()) {
        body["dialect"] = dialect.into();
    }
}

fn table_count(doc: Option<String>) -> Result<usize, Fail> {
    let Some(doc) = doc else { return Ok(0) };
    Ok(serde_json::from_str::<Value>(&doc)?["tables"].as_array().map_or(0, Vec::len))
}

/// In public mode a workspace prepared for a visitor is not theirs to delete, nor is its connection theirs to remove:
/// they cannot connect the sample again.
fn kept(app: &App, user: i64, prepared: bool) -> Result<bool, Fail> {
    Ok(prepared && app.public_host.is_some() && !is_owner(app, user)?)
}

pub(crate) async fn list(State(app): State<Shared>, User(user): User) -> Reply {
    let db = app.store.connect()?;
    let mut statement = db.prepare(
        "SELECT w.id, w.name, c.id IS NOT NULL, k.doc_json, s.source, json_extract(s.doc_json, '$.dialect'), w.prepared
         FROM workspaces w LEFT JOIN connections c ON c.workspace_id=w.id
         LEFT JOIN knowledge k ON k.workspace_id=w.id LEFT JOIN catalog s ON s.workspace_id=w.id
         WHERE w.user_id=?1 ORDER BY w.name",
    )?;
    type Row = (i64, String, bool, Option<String>, Option<String>, Option<String>, bool);
    let rows = statement
        .query_map([user.user], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<Result<Vec<Row>, _>>()?;
    let list = rows
        .into_iter()
        .map(|(id, name, has_connection, doc, source, dialect, prepared)| {
            let mut body = json!({ "id": id, "name": name, "hasConnection": has_connection, "tableCount": table_count(doc)? });
            add_schema(&mut body, source, dialect);
            if kept(&app, user.user, prepared)? {
                body["canDelete"] = false.into();
            }
            Ok(body)
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    Ok(Json(list).into_response())
}

#[derive(Deserialize)]
pub(crate) struct NewWorkspace {
    name: Option<String>,
}

pub(crate) async fn create(State(app): State<Shared>, User(user): User, Body(body): Body<NewWorkspace>) -> Reply {
    let name = body.name.unwrap_or_default().trim().to_string();
    if !(1..=100).contains(&name.encode_utf16().count()) {
        return Err(Fail::invalid("Give the workspace a name (100 characters at most)."));
    }
    let id = insert(&app, user.user, |_| Ok(name.clone()))?.0;
    Ok(created(id, name))
}

/// The name of the sample workspace; a further one of an account gets a number after it.
const SAMPLE: &str = "Sample shop (no database)";

/// The shop of the samples as a workspace with no rows and no connection. Only on a person's own computer.
pub(crate) async fn create_sample(State(app): State<Shared>, User(user): User) -> Reply {
    if app.public_host.is_some() {
        return Err(caps::reached("This demo does not make sample workspaces."));
    }
    let (id, name) = insert(&app, user.user, |db| {
        let mut taken = db.prepare("SELECT name FROM workspaces WHERE user_id=?1")?;
        let taken = taken.query_map([user.user], |r| r.get(0))?.collect::<Result<HashSet<String>, _>>()?;
        let mut name = SAMPLE.to_string();
        let mut number = 1;
        while taken.contains(&name) {
            number += 1;
            name = format!("{SAMPLE} {number}");
        }
        Ok(name)
    })?;
    if let Err(fail) = schema_file::sample(&app, id) {
        // Half a sample is of no use to anyone.
        app.store.connect()?.execute("DELETE FROM workspaces WHERE id=?1", [id])?;
        return Err(fail);
    }
    Ok(created(id, name))
}

fn created(id: i64, name: String) -> Response {
    let location = [(LOCATION, format!("/api/workspaces/{id}"))];
    (StatusCode::CREATED, location, Json(json!({ "id": id, "name": name }))).into_response()
}

/// A new empty workspace of `user`. `named` runs inside the write, so that it can look at the names there are.
fn insert(app: &App, user: i64, named: impl FnOnce(&Connection) -> Result<String, Fail>) -> Result<(i64, String), Fail> {
    let settings = serde_json::to_string(&WorkspaceSettings::default())?;
    let mut db = app.store.connect()?;
    let creating = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    caps::workspace(app, &creating, user)?;
    let name = named(&creating)?;
    // A number is never used twice: the audit log is read by it and keeps the lines of a deleted workspace. The log is
    // looked at for numbers deleted before there was a counter.
    let id: i64 = creating.query_row(
        "SELECT 1 + MAX(
             COALESCE((SELECT CAST(value AS INTEGER) FROM app_settings WHERE key=?1), 0),
             COALESCE((SELECT MAX(id) FROM workspaces), 0),
             COALESCE((SELECT MAX(workspace_id) FROM audit_log), 0))",
        [LAST_ID],
        |r| r.get(0),
    )?;
    keep_number(&creating, id)?;
    creating.execute(
        "INSERT INTO workspaces(id, user_id, name, settings_json, created_at) VALUES(?1, ?2, ?3, ?4, ?5)",
        (id, user, &name, settings, Store::now()),
    )?;
    creating.commit()?;
    Ok((id, name))
}

pub(crate) async fn read(State(app): State<Shared>, Owned { user, wid, .. }: Owned) -> Reply {
    let db = app.store.connect()?;
    let (name, prepared): (String, bool) =
        db.query_row("SELECT name, prepared FROM workspaces WHERE id=?1", [wid], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let mut settings = WorkspaceSettings::load(&db, wid)?;
    // A demo has no link to Superset: an address a visitor typed would put outward links on it.
    if app.public_host.is_some() {
        settings = settings.without_superset();
    }
    let has_connection: bool = db.query_row("SELECT COUNT(*) FROM connections WHERE workspace_id=?1", [wid], |r| r.get(0))?;
    let doc = db.query_row("SELECT doc_json FROM knowledge WHERE workspace_id=?1", [wid], |r| r.get(0)).optional()?;
    type Schema = (Option<String>, Option<String>, Option<String>, Option<String>);
    let found: Option<Schema> = db
        .query_row(
            "SELECT source, json_extract(doc_json, '$.dialect'), file_name, read_at FROM catalog WHERE workspace_id=?1",
            [wid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let (source, dialect, file, read_at) = found.unwrap_or_default();
    let mut body = json!({
        "id": wid, "name": name, "settings": settings, "hasConnection": has_connection, "tableCount": table_count(doc)?,
    });
    add_schema(&mut body, source, dialect);
    if kept(&app, user, prepared)? {
        body["canDelete"] = false.into();
    }
    if let Some(read_at) = read_at {
        body["schemaReadAt"] = read_at.into();
    }
    if let Some(file) = file {
        body["schemaFile"] = file.into();
    }
    Ok(Json(body).into_response())
}

/// Whether this account has to leave the workspace and its connection in place.
pub(crate) fn is_kept(app: &App, user: i64, wid: i64) -> Result<bool, Fail> {
    let prepared = app.store.connect()?.query_row("SELECT prepared FROM workspaces WHERE id=?1", [wid], |r| r.get(0))?;
    kept(app, user, prepared)
}

/// Everything of the workspace goes; its history lines stay, with its name and the date (PLAN.md 12.3, F4).
pub(crate) async fn remove(State(app): State<Shared>, Owned { user, wid, .. }: Owned) -> Reply {
    if is_kept(&app, user, wid)? {
        return Err(caps::reached("This workspace was prepared for the demo and cannot be deleted."));
    }
    // The user's one question-or-run place: nothing of theirs is on its way while the workspace goes.
    let _claim = app.busy.claim(user, wid).ok_or_else(ask::user_is_busy)?;
    // A request that was dropped has freed the place, while its statement may still work.
    if app.busy.still_runs(user) {
        return Err(ask::user_is_busy());
    }
    let mut db = app.store.connect()?;
    // The sealed password and the files are written over, not only unlinked.
    db.pragma_update(None, "secure_delete", true)?;
    let removing = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    keep_number(&removing, wid)?;
    // A name is shown only beside history lines. A server does not keep one without any, or they would pile up.
    removing.execute(
        "INSERT INTO deleted_workspaces(id, name, deleted_at) SELECT id, name, ?2 FROM workspaces WHERE id=?1
         AND (?3 OR EXISTS (SELECT 1 FROM audit_log WHERE workspace_id=?1))",
        (wid, Store::now(), app.public_host.is_none()),
    )?;
    removing.execute("DELETE FROM workspaces WHERE id=?1", [wid])?;
    removing.commit()?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// The switches that decide what may leave, as a screen showed them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Shown {
    local_only: bool,
    share_data_values: bool,
    share_data_values_cloud: bool,
}

/// The settings, and for a change that lets something out, what the screen showed: the notice and the stored switches.
#[derive(Deserialize)]
pub(crate) struct SettingsInput {
    #[serde(flatten)]
    settings: WorkspaceSettings,
    notice: Option<String>,
    shown: Option<Shown>,
}

pub(crate) async fn save_settings(
    State(app): State<Shared>,
    Owned { user, wid, .. }: Owned,
    Body(SettingsInput { mut settings, notice, shown }): Body<SettingsInput>,
) -> Reply {
    if app.public_host.is_some() && settings.links_to_superset() {
        return Err(caps::reached("This demo does not link to Superset."));
    }
    if let Some(problem) = settings.problem() {
        return Err(Fail::invalid(problem));
    }
    // Stored without a last "/".
    if settings.superset_url.ends_with('/') {
        settings.superset_url.pop();
    }
    caps::chosen_timeout(&app, settings.timeout_seconds)?;
    let mut db = app.store.connect()?;
    let writing = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Settings that cannot be read count as closed.
    let before = WorkspaceSettings::load(&writing, wid).unwrap_or_default();
    let lets_out = (before.local_only && !settings.local_only)
        || (!before.share_data_values_cloud && settings.share_data_values_cloud)
        || (!before.share_data_values && settings.share_data_values && settings.share_data_values_cloud);
    let seen = shown.is_some_and(|shown| {
        (shown.local_only, shown.share_data_values, shown.share_data_values_cloud)
            == (before.local_only, before.share_data_values, before.share_data_values_cloud)
    });
    // A screen from before another provider was turned on, or before this workspace was closed again, opens nothing.
    if lets_out && (!seen || notice != Some(cloud::notice(&writing)?)) {
        return Err(Fail::conflict("STALE", "The cloud settings changed. Reload this page, then save."));
    }
    writing.execute("UPDATE workspaces SET settings_json=?1 WHERE id=?2", (serde_json::to_string(&settings)?, wid))?;
    if before.local_only != settings.local_only {
        cloud::switched(&writing, user, wid, settings.local_only)?;
    }
    writing.commit()?;
    Ok(Json(settings).into_response())
}

/// Every workspace is answered on this computer again, and sends no values to a cloud model. Settings that cannot be
/// read are left: they send nothing.
pub(crate) fn close_all(db: &Connection) -> Result<(), Fail> {
    db.execute(
        "UPDATE workspaces SET settings_json=json_set(settings_json, '$.localOnly', json('true'),
             '$.shareDataValuesCloud', json('false'))
         WHERE json_valid(settings_json)",
        [],
    )?;
    Ok(())
}
