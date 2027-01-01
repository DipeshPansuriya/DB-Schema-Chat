//! The target database of a workspace: saved only when its account can write nothing.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use dbsc_core::rusqlite::OptionalExtension;
use dbsc_core::{ConnectionSecret, DbKind, PrivilegeReport, Store, TargetDatabase};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::{Body, Fail, Owned, Reply};
use crate::{App, Shared, sources};

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct ConnectionInput {
    kind: Option<String>,
    host: Option<String>,
    port: i64,
    database: Option<String>,
    username: Option<String>,
    password: Option<String>,
    use_tls: bool,
    trust_cert: bool,
}

impl Default for ConnectionInput {
    fn default() -> Self {
        Self { kind: None, host: None, port: 0, database: None, username: None, password: None, use_tls: true, trust_cert: false }
    }
}

struct Saved {
    kind: String,
    host: String,
    port: u16,
    database: String,
    username: String,
    secret: Vec<u8>,
    use_tls: bool,
    trust_cert: bool,
}

fn load(app: &App, wid: i64) -> Result<Option<Saved>, Fail> {
    let db = app.store.connect()?;
    let saved = db
        .query_row(
            "SELECT kind, host, port, \"database\", username, secret, use_tls, trust_cert FROM connections WHERE workspace_id=?1",
            [wid],
            |r| {
                Ok(Saved {
                    kind: r.get(0)?,
                    host: r.get(1)?,
                    port: r.get(2)?,
                    database: r.get(3)?,
                    username: r.get(4)?,
                    secret: r.get(5)?,
                    use_tls: r.get(6)?,
                    trust_cert: r.get(7)?,
                })
            },
        )
        .optional()?;
    Ok(saved)
}

pub(crate) fn is_saved(app: &App, wid: i64) -> Result<bool, Fail> {
    Ok(load(app, wid)?.is_some())
}

fn database(app: &App, kind: &str) -> Option<Arc<dyn TargetDatabase>> {
    app.databases.iter().find(|d| d.kind().id() == kind).cloned()
}

/// The database that speaks the kind of the saved connection, for work that needs no password.
pub(crate) fn database_of(app: &App, wid: i64) -> Result<Option<Arc<dyn TargetDatabase>>, Fail> {
    Ok(load(app, wid)?.and_then(|c| database(app, &c.kind)))
}

pub(crate) type Opened = (Arc<dyn TargetDatabase>, ConnectionSecret);

/// The one check before a database server is reached (PLAN.md 12.3, F7): for a workspace of any account but the first,
/// only a host and port that a saved connection of the first account uses. Host as text without the case of its ASCII
/// letters, port as a number. In public mode the database and user of that same connection too, as written, so that an
/// invited account can use what the owner connected and try nothing else.
pub(crate) fn may_reach(app: &App, wid: i64, host: &str, port: u16, database: &str, username: &str) -> Result<(), Fail> {
    let db = app.store.connect()?;
    let first: Option<bool> =
        db.query_row("SELECT user_id=(SELECT MIN(id) FROM users) FROM workspaces WHERE id=?1", [wid], |r| r.get(0)).optional()?;
    if first.ok_or_else(Fail::not_found)? {
        return Ok(());
    }
    let mut statement = db.prepare(
        "SELECT c.host, c.port, c.\"database\", c.username FROM connections c JOIN workspaces w ON w.id=c.workspace_id
         WHERE w.user_id=(SELECT MIN(id) FROM users)",
    )?;
    let used = statement
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<Vec<(String, u16, String, String)>, _>>()?;
    // ASCII letters only: a few other characters have a plain letter as their lower case (the Kelvin sign: k).
    let host = host.to_ascii_lowercase();
    let public = app.public_host.is_some();
    let same = |(their_host, at, their_database, user): &(String, u16, String, String)| {
        *at == port && their_host.to_ascii_lowercase() == host && (!public || (their_database == database && user == username))
    };
    if used.iter().any(same) {
        return Ok(());
    }
    let message = match public {
        true => "In this demo only the sample connection can be used.",
        false => "Ask the person who installed the app to connect this server first.",
    };
    Err(Fail::Api(StatusCode::FORBIDDEN, "FORBIDDEN", message.into()))
}

/// The saved connection with its password opened, and the database that speaks its kind. Every use of a saved
/// connection that reaches its server starts here.
pub(crate) fn open(app: &App, wid: i64) -> Result<Option<Opened>, Fail> {
    let Some(c) = load(app, wid)? else { return Ok(None) };
    may_reach(app, wid, &c.host, c.port, &c.database, &c.username)?;
    let target = database(app, &c.kind).ok_or(Fail::Internal("no database of the stored kind"))?;
    let password = app
        .secrets
        .open(&c.secret)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or(Fail::Internal("a stored secret cannot be opened"))?;
    let secret = ConnectionSecret {
        host: c.host,
        port: c.port,
        database: c.database,
        username: c.username,
        password,
        use_tls: c.use_tls,
        trust_cert: c.trust_cert,
    };
    Ok(Some((target, secret)))
}

pub(crate) fn no_connection() -> Fail {
    Fail::unprocessable("NO_CONNECTION", "Connect a database first.")
}

/// The database's name rule as read at connect; `None` when it was never read.
pub(crate) fn case_rule(app: &App, wid: i64) -> Result<Option<bool>, Fail> {
    let audit = app
        .store
        .connect()?
        .query_row("SELECT audit_json FROM connections WHERE workspace_id=?1", [wid], |r| r.get::<_, String>(0))
        .optional()?;
    Ok(match audit {
        Some(json) => serde_json::from_str::<Value>(&json)?["caseSensitive"].as_bool(),
        None => None,
    })
}

/// What `audit_json` holds, as the reference wrote it.
fn audit_json(report: &PrivilegeReport) -> String {
    json!({ "writeRights": report.write_rights, "caseSensitive": report.case_sensitive, "readOnly": report.read_only() })
        .to_string()
}

fn refused(report: &PrivilegeReport) -> Response {
    // The rights are listed beside the message; functions are also named in it, with what to do about them.
    let (message, rights) = if report.write_rights.is_empty() {
        (report.refusal().unwrap_or_default(), &report.row_functions)
    } else {
        ("This account can change data. Connect with a read-only account.".to_string(), &report.write_rights)
    };
    let body = json!({ "error": {
        "code": "ACCOUNT_CAN_WRITE",
        "message": message,
        "rights": rights,
    } });
    (StatusCode::UNPROCESSABLE_ENTITY, Json(body)).into_response()
}

pub(crate) async fn save(State(app): State<Shared>, Owned { wid, .. }: Owned, Body(body): Body<ConnectionInput>) -> Reply {
    let kind = body.kind.as_deref().unwrap_or_default();
    let Some(target) = database(&app, kind).filter(|_| DbKind::from_id(kind).is_some()) else {
        return Err(Fail::invalid("Database type is postgres or sqlserver."));
    };
    let text = |value: &Option<String>| value.as_deref().unwrap_or_default().trim().to_string();
    let (host, database, username) = (text(&body.host), text(&body.database), text(&body.username));
    let password = body.password.clone().unwrap_or_default();
    let port = u16::try_from(body.port).ok().filter(|p| *p > 0);
    let (Some(port), false) = (port, host.is_empty() || database.is_empty() || username.is_empty() || password.is_empty()) else {
        return Err(Fail::invalid("Fill in host, port, database, user and password."));
    };
    may_reach(&app, wid, &host, port, &database, &username)?;
    let secret =
        ConnectionSecret { host, port, database, username, password, use_tls: body.use_tls, trust_cert: body.trust_cert };
    let report = target.check_read_only(&secret).await?;
    if !report.read_only() {
        return Ok(refused(&report));
    }
    let mut db = app.store.connect()?;
    let saving = db.transaction()?;
    // The catalog of the connection before says nothing about this one.
    saving.execute("DELETE FROM catalog WHERE workspace_id=?1", [wid])?;
    saving.execute(
        "INSERT INTO connections(workspace_id, kind, host, port, \"database\", username, secret, use_tls, trust_cert, audit_json, checked_at)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(workspace_id) DO UPDATE SET kind=excluded.kind, host=excluded.host, port=excluded.port, \"database\"=excluded.\"database\",
           username=excluded.username, secret=excluded.secret, use_tls=excluded.use_tls, trust_cert=excluded.trust_cert,
           audit_json=excluded.audit_json, checked_at=excluded.checked_at",
        dbsc_core::rusqlite::params![
            wid,
            kind,
            secret.host,
            secret.port,
            secret.database,
            secret.username,
            app.secrets.seal(secret.password.as_bytes()),
            secret.use_tls,
            secret.trust_cert,
            audit_json(&report),
            Store::now()
        ],
    )?;
    saving.commit()?;
    Ok(Json(json!({ "readOnly": true, "rights": report.write_rights })).into_response())
}

pub(crate) async fn read(State(app): State<Shared>, Owned { wid, .. }: Owned) -> Reply {
    let c = load(&app, wid)?.ok_or_else(Fail::not_found)?;
    let body = json!({
        "kind": c.kind, "host": c.host, "port": c.port, "database": c.database, "username": c.username,
        "useTls": c.use_tls, "trustCert": c.trust_cert, "hasPassword": true,
        "schemaRead": sources::has_catalog(&app, wid)?,
    });
    Ok(Json(body).into_response())
}

pub(crate) async fn introspect(State(app): State<Shared>, Owned { wid, .. }: Owned) -> Reply {
    let (target, secret) = open(&app, wid)?.ok_or_else(no_connection)?;
    let report = target.check_read_only(&secret).await?; // rights may have changed since it was saved
    if !report.read_only() {
        return Ok(refused(&report));
    }
    // The name rule is read again with the rights.
    let checked_at = Store::now();
    app.store.connect()?.execute(
        "UPDATE connections SET audit_json=?1, checked_at=?2 WHERE workspace_id=?3",
        (audit_json(&report), &checked_at, wid),
    )?;
    let found = target.introspect(&secret).await?;
    // Only a schema read writes the catalog, and only for the connection it read: one saved meanwhile has none.
    app.store.connect()?.execute(
        "INSERT INTO catalog(workspace_id, doc_json, read_at)
         SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM connections WHERE workspace_id=?1 AND checked_at=?4)
         ON CONFLICT(workspace_id) DO UPDATE SET doc_json=excluded.doc_json, read_at=excluded.read_at",
        (wid, serde_json::to_string(&found)?, Store::now(), &checked_at),
    )?;
    let (version, existing) = sources::load(&app, wid)?;
    let (merged, summary) = dbsc_knowledge::merge(existing, found);
    sources::save(&app, wid, version, &merged, 0)?
        .ok_or_else(|| Fail::conflict("STALE", "The schema was changed meanwhile. Try again."))?;
    Ok(Json(summary).into_response())
}
