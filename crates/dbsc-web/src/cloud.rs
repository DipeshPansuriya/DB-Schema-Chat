//! The cloud part of ADR 0002 on the server: the stored on state and keys, the routes of the first account, and
//! `send`, the one way a question reaches a provider. Nothing else calls `app.cloud`.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use dbsc_core::rusqlite::types::Value as Column;
use dbsc_core::rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use dbsc_core::{CloudEngine, CloudModelEntry, CloudProvider, LlmRequest, LlmResult, LlmUsage, Store};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::http::{Body, Fail, Owner, Reply, User, is_owner, still_signed_in};
use crate::workspaces::{self, WorkspaceSettings};
use crate::{App, Shared, ask};

/// The version of the text the first account agrees to (ADR 0002, section 1). A record of another one reads as off.
const VERSION: i64 = 1;
/// The rows of `app_settings`.
const STATE: &str = "cloud.state";
/// Counts the changes of provider or notice version, each of which closes every workspace again.
const EPOCH: &str = "cloud.epoch";

/// The engine that reaches the providers. The field is private, so only this module can call it.
pub(crate) struct Providers(Arc<dyn CloudEngine>);

impl Providers {
    pub(crate) fn new(engine: Arc<dyn CloudEngine>) -> Self {
        Self(engine)
    }
}

const UNREADABLE_KEY: &str = "The stored key cannot be read. Type it again.";

/// What the first account chose. Kept when turned off, so that the same choice later closes no workspace again.
#[derive(Serialize, Deserialize, PartialEq)]
struct Stored {
    on: bool,
    provider: CloudProvider,
    model: String,
    notice: i64,
}

fn setting(db: &Connection, key: &str) -> Result<Option<String>, Fail> {
    Ok(db.query_row("SELECT value FROM app_settings WHERE key=?1", [key], |r| r.get(0)).optional()?)
}

fn set_setting(db: &Connection, key: &str, value: &str) -> Result<(), Fail> {
    db.execute(
        "INSERT INTO app_settings(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [key, value],
    )?;
    Ok(())
}

/// A record that cannot be read counts as none, so as off.
fn stored(db: &Connection) -> Result<Option<Stored>, Fail> {
    Ok(setting(db, STATE)?.and_then(|json| serde_json::from_str(&json).ok()))
}

fn epoch(db: &Connection) -> Result<i64, Fail> {
    Ok(setting(db, EPOCH)?.and_then(|text| text.parse().ok()).unwrap_or(0))
}

/// What a screen is shown and sends back: the version of the text and the change it was shown after. A screen from
/// before another provider was turned on holds another one.
pub(crate) fn notice(db: &Connection) -> Result<String, Fail> {
    Ok(format!("{VERSION}.{}", epoch(db)?))
}

fn key_name(provider: CloudProvider) -> String {
    format!("cloud.key.{}", provider.id())
}

/// What is sealed with a key, so that another sealed secret moved into its place is refused.
fn sealed_as(provider: CloudProvider) -> String {
    format!("cloud-key\0{}\0", provider.id())
}

enum Key {
    None,
    Unreadable,
    Open(String),
}

fn key(app: &App, db: &Connection, provider: CloudProvider) -> Result<Key, Fail> {
    let Some(text) = setting(db, &key_name(provider))? else { return Ok(Key::None) };
    let opened = STANDARD
        .decode(text)
        .ok()
        .and_then(|sealed| app.secrets.open(&sealed))
        .and_then(|plain| String::from_utf8(plain).ok())
        .and_then(|plain| plain.strip_prefix(&sealed_as(provider)).map(String::from));
    Ok(opened.map_or(Key::Unreadable, Key::Open))
}

fn offered<'a>(app: &'a App, provider: CloudProvider, model: &str) -> Option<&'a CloudModelEntry> {
    app.cloud_models.iter().find(|m| m.offered && m.provider == provider && m.model == model)
}

/// The model and key questions go to; `None` while the cloud is off. On means all of: the record says on, with the
/// current notice version, an offered model and a readable key.
fn active(app: &App, db: &Connection) -> Result<Option<(CloudModelEntry, String)>, Fail> {
    let Some(chosen) = stored(db)?.filter(|s| s.on && s.notice == VERSION) else { return Ok(None) };
    let Some(entry) = offered(app, chosen.provider, &chosen.model) else { return Ok(None) };
    Ok(match key(app, db, chosen.provider)? {
        Key::Open(key) => Some((entry.clone(), key)),
        Key::None | Key::Unreadable => None,
    })
}

/// The cloud model of the installation, while the cloud is on. Whether a workspace's questions go to it is
/// `ask::source`'s to say.
pub(crate) fn model(app: &App) -> Result<Option<CloudModelEntry>, Fail> {
    Ok(active(app, &app.store.connect()?)?.map(|(entry, _)| entry))
}

/// The `cloud` object of `GET /ai`, for every account. No key.
pub(crate) fn view(app: &App, owner: bool) -> Result<Value, Fail> {
    let db = app.store.connect()?;
    let chosen = stored(&db)?;
    let on = active(app, &db)?.is_some();
    let mut has_key = Map::new();
    let mut unreadable = false;
    for provider in CloudProvider::ALL {
        let found = key(app, &db, provider)?;
        unreadable |= matches!(found, Key::Unreadable);
        has_key.insert(provider.id().into(), (!matches!(found, Key::None)).into());
    }
    let problem = match &chosen {
        _ if unreadable => Some(UNREADABLE_KEY),
        Some(s) if s.on && s.notice != VERSION => Some("The notice about the cloud has changed. Turn it on again to go on."),
        Some(s) if s.on && offered(app, s.provider, &s.model).is_none() => {
            Some("The chosen cloud model is no longer offered. Choose another.")
        }
        _ => None,
    };
    let list: Vec<Value> = app
        .cloud_models
        .iter()
        .filter(|m| m.offered)
        .map(|m| json!({ "provider": m.provider, "model": m.model, "name": m.name }))
        .collect();
    let name = chosen.as_ref().and_then(|s| offered(app, s.provider, &s.model)).map(|m| &m.name);
    Ok(json!({
        "on": on,
        "provider": chosen.as_ref().map(|s| s.provider),
        "model": chosen.as_ref().map(|s| &s.model),
        "name": name,
        "notice": notice(&db)?,
        "hasKey": has_key,
        "offered": list,
        "usage": usage(app, &db)?,
        "problem": problem.map(|said| ask::told(said, owner)),
    }))
}

/// Today's calls of the limit, and tokens and reported cost of the last 30 days.
fn usage(app: &App, db: &Connection) -> Result<Value, Fail> {
    let today = chrono::Local::now().date_naive();
    let since = today - chrono::Days::new(29);
    let (prompt, output, cost): (i64, i64, Option<i64>) = db.query_row(
        "SELECT COALESCE(SUM(prompt_tokens), 0), COALESCE(SUM(output_tokens), 0), SUM(cost_micro_usd)
         FROM cloud_calls WHERE kind='call' AND day>=?1",
        [since.to_string()],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(json!({
        "callsToday": calls_on(db, &today.to_string())?, "limit": app.cloud_daily_limit,
        "promptTokens": prompt, "outputTokens": output, "costMicroUsd": cost,
    }))
}

fn calls_on(db: &Connection, day: &str) -> Result<i64, Fail> {
    Ok(db.query_row("SELECT COUNT(*) FROM cloud_calls WHERE kind='call' AND day=?1", [day], |r| r.get(0))?)
}

/// The day of a line, by the computer's clock and time zone.
fn today() -> String {
    chrono::Local::now().date_naive().to_string()
}

/// A line of `cloud_calls` that is not a call: `on`, `off`, a failed key check, `check`, or a workspace's switch, `allow`
/// or `local`.
fn note(
    db: &Connection,
    kind: &str,
    user: i64,
    workspace: Option<i64>,
    chosen: Option<(CloudProvider, &str)>,
) -> Result<(), Fail> {
    db.execute(
        "INSERT INTO cloud_calls(at, day, kind, user_id, workspace_id, provider, model) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        dbsc_core::rusqlite::params![
            Store::now(),
            today(),
            kind,
            user,
            workspace,
            chosen.map(|(provider, _)| provider.id()),
            chosen.map(|(_, model)| model),
        ],
    )?;
    Ok(())
}

/// The record of a workspace's switch. It does not count for the daily limit.
pub(crate) fn switched(db: &Connection, user: i64, wid: i64, local_only: bool) -> Result<(), Fail> {
    note(db, if local_only { "local" } else { "allow" }, user, Some(wid), None)
}

pub(crate) fn changed() -> Fail {
    Fail::conflict("CLOUD_CHANGED", "The cloud settings changed. Reload this page and ask again.")
}

/// 409 for a question from a screen that did not show it going to the cloud as it is now.
pub(crate) fn check_notice(app: &App, shown: Option<&str>) -> Result<(), Fail> {
    if shown == Some(notice(&app.store.connect()?)?.as_str()) { Ok(()) } else { Err(changed()) }
}

/// Who asks, and what the question was read with.
pub(crate) struct Asker<'a> {
    pub(crate) user: i64,
    pub(crate) session: i64,
    pub(crate) wid: i64,
    /// `ask::run_state` as the question began.
    pub(crate) read_as: &'a [Column],
    /// Value lists are in the request.
    pub(crate) values_sent: bool,
}

/// Nothing of a workspace leaves unless its stored settings say so. Anything unclear is an error.
fn may_leave(db: &Connection, wid: i64) -> Result<(), Fail> {
    if WorkspaceSettings::load(db, wid)?.local_only {
        return Err(ask::stale());
    }
    Ok(())
}

/// The line of a call, written before it is made. Dropped before `end`, also by a request that went away, it ends as
/// `cancelled`.
struct Line {
    store: Store,
    id: i64,
    done: bool,
}

impl Line {
    fn end(&mut self, outcome: &str, usage: Option<LlmUsage>) {
        self.done = true;
        let usage = usage.unwrap_or_default();
        let written = self.store.connect().and_then(|db| {
            db.execute(
                "UPDATE cloud_calls SET outcome=?1, prompt_tokens=?2, output_tokens=?3, cost_micro_usd=?4 WHERE id=?5",
                (outcome, usage.prompt_tokens, usage.output_tokens, usage.cost_micro_usd, self.id),
            )
        });
        // The call is made and counted; its answer is not thrown away for this.
        if written.is_err() {
            tracing::error!("The line of a cloud call could not be ended.");
        }
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        if !self.done {
            self.end("cancelled", None);
        }
    }
}

/// Every check, the count and the line, in one write to the store: everything is read again here, so that nothing that
/// changed since the question arrived goes unseen. The key is what the call is then made with.
fn open_line(app: &App, asker: &Asker<'_>, entry: &CloudModelEntry, chars: usize) -> Result<(Line, String), Fail> {
    let mut db = app.store.connect()?;
    // Nobody else writes until the line is in: the reads below, also those on other connections, stay true.
    let writing = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    still_signed_in(app, asker.user, asker.session)?;
    let key = active(app, &writing)?.filter(|(now, _)| now == entry).ok_or_else(changed)?.1;
    if ask::run_state(app, asker.wid)? != asker.read_as {
        return Err(ask::stale());
    }
    may_leave(&writing, asker.wid)?;
    let day = today();
    let limit = app.cloud_daily_limit;
    if calls_on(&writing, &day)? >= i64::from(limit) {
        let message =
            format!("Today's limit of {limit} cloud questions is used up. Saved questions still work. It starts again tomorrow.");
        return Err(Fail::Api(StatusCode::TOO_MANY_REQUESTS, "CLOUD_LIMIT", message));
    }
    writing.execute(
        "INSERT INTO cloud_calls(at, day, kind, user_id, workspace_id, provider, model, chars, values_sent, outcome)
         VALUES(?1, ?2, 'call', ?3, ?4, ?5, ?6, ?7, ?8, 'sent')",
        dbsc_core::rusqlite::params![
            Store::now(),
            day,
            asker.user,
            asker.wid,
            entry.provider.id(),
            entry.model,
            i64::try_from(chars).unwrap_or(i64::MAX),
            asker.values_sent,
        ],
    )?;
    let id = writing.last_insert_rowid();
    writing.commit()?;
    Ok((Line { store: app.store.clone(), id, done: false }, key))
}

/// The one way a question reaches a provider: the first call, the retry and each repair.
pub(crate) async fn send(app: &App, asker: &Asker<'_>, entry: &CloudModelEntry, request: &LlmRequest) -> Result<LlmResult, Fail> {
    let chars = request.system.iter().map(|block| block.chars().count()).sum::<usize>() + request.user.chars().count();
    let (mut line, key) = open_line(app, asker, entry, chars)?;
    let result = app.cloud.0.generate(entry, &key, request).await;
    match &result {
        Ok(answer) => line.end("answered", answer.usage),
        Err(_) => line.end("failed", None),
    }
    match result {
        Ok(answer) => Ok(answer),
        Err(error) => Err(ask::for_account(error, is_owner(app, asker.user)?).into()),
    }
}

fn provider(id: &str) -> Option<CloudProvider> {
    CloudProvider::ALL.into_iter().find(|p| p.id() == id)
}

#[derive(Deserialize)]
pub(crate) struct KeyInput {
    key: Option<String>,
}

/// Sealed and stored; nobody is called.
pub(crate) async fn save_key(State(app): State<Shared>, _: Owner, Path(id): Path<String>, Body(body): Body<KeyInput>) -> Reply {
    let provider = provider(&id).ok_or_else(Fail::not_found)?;
    let typed = body.key.unwrap_or_default();
    let typed = typed.trim();
    if !(1..=512).contains(&typed.len()) || !typed.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Fail::invalid("A key is 1 to 512 letters, digits and signs, with no space inside."));
    }
    let sealed = app.secrets.seal(format!("{}{typed}", sealed_as(provider)).as_bytes());
    let db = app.store.connect()?;
    // As in `remove_key`: the key it replaces is written over.
    db.pragma_update(None, "secure_delete", true)?;
    set_setting(&db, &key_name(provider), &STANDARD.encode(sealed))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Also turns the cloud off when it was this provider's.
pub(crate) async fn remove_key(State(app): State<Shared>, Owner(user): Owner, Path(id): Path<String>) -> Reply {
    let provider = provider(&id).ok_or_else(Fail::not_found)?;
    let mut db = app.store.connect()?;
    // The sealed key is written over, not only unlinked.
    db.pragma_update(None, "secure_delete", true)?;
    let writing = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    writing.execute("DELETE FROM app_settings WHERE key=?1", [key_name(provider)])?;
    if stored(&writing)?.is_some_and(|s| s.provider == provider) {
        turn_off(&writing, user)?;
    }
    writing.commit()?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn turn_off(db: &Connection, user: i64) -> Result<(), Fail> {
    let Some(chosen) = stored(db)?.filter(|s| s.on) else { return Ok(()) };
    note(db, "off", user, None, Some((chosen.provider, &chosen.model)))?;
    set_setting(db, STATE, &serde_json::to_string(&Stored { on: false, ..chosen })?)
}

#[derive(Deserialize)]
pub(crate) struct Switch {
    on: bool,
    provider: Option<String>,
    model: Option<String>,
    notice: Option<String>,
}

/// On: the notice that was shown, an offered model and a stored key, which is checked only now. Off: no more asked.
pub(crate) async fn switch(
    State(app): State<Shared>,
    Owner(user): Owner,
    User(identity): User,
    Body(body): Body<Switch>,
) -> Reply {
    if !body.on {
        let mut db = app.store.connect()?;
        let writing = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        turn_off(&writing, user)?;
        writing.commit()?;
        return Ok(Json(view(&app, true)?).into_response());
    }
    let db = app.store.connect()?;
    check_notice(&app, body.notice.as_deref())?;
    let entry = body
        .provider
        .as_deref()
        .and_then(provider)
        .and_then(|p| offered(&app, p, body.model.as_deref().unwrap_or_default()))
        .ok_or_else(|| Fail::unprocessable("CLOUD_MODEL", "No cloud model of that name is offered."))?;
    let provider = entry.provider;
    let key = match key(&app, &db, provider)? {
        Key::Open(key) => key,
        Key::None => {
            let message = format!("Save a key for {} first.", provider.name());
            return Err(Fail::unprocessable("CLOUD_NO_KEY", message));
        }
        Key::Unreadable => return Err(Fail::unprocessable("CLOUD_NO_KEY", UNREADABLE_KEY)),
    };
    let before = (setting(&db, STATE)?, setting(&db, &key_name(provider))?);
    still_signed_in(&app, identity.user, identity.session)?;
    if let Err(error) = app.cloud.0.check_key(provider, &key).await {
        // The request has left: a key that is not accepted leaves a line too.
        note(&app.store.connect()?, "check", user, None, Some((provider, &entry.model)))?;
        return Err(error.into());
    }

    let mut db = app.store.connect()?;
    let writing = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    still_signed_in(&app, identity.user, identity.session)?;
    // Another tab may have changed the choice or the key while the provider was asked.
    if (setting(&writing, STATE)?, setting(&writing, &key_name(provider))?) != before {
        return Err(ask::stale());
    }
    let last = stored(&writing)?.map(|s| (s.provider, s.notice));
    if last != Some((provider, VERSION)) {
        // Another named company or another list of fields: every owner is asked again (ADR 0002, section 11).
        workspaces::close_all(&writing)?;
        set_setting(&writing, EPOCH, &(epoch(&writing)? + 1).to_string())?;
    }
    let chosen = Stored { on: true, provider, model: entry.model.clone(), notice: VERSION };
    set_setting(&writing, STATE, &serde_json::to_string(&chosen)?)?;
    note(&writing, "on", user, None, Some((provider, &entry.model)))?;
    writing.commit()?;
    Ok(Json(view(&app, true)?).into_response())
}

#[cfg(test)]
mod tests {
    use dbsc_core::rusqlite::Connection;

    use super::may_leave;

    #[test]
    fn only_a_stored_false_lets_a_workspace_out() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE workspaces (id INTEGER PRIMARY KEY, settings_json TEXT NOT NULL)").unwrap();
        let stored = [
            (r#"{"localOnly":false}"#, true),
            (r#"{"localOnly":true}"#, false),
            ("{}", false),
            (r#"{"localOnly":null}"#, false),
            (r#"{"localOnly":"false"}"#, false),
            (r#"{"localOnly":false"#, false),
            ("", false),
        ];
        for (id, (settings, leaves)) in stored.into_iter().enumerate() {
            db.execute("INSERT INTO workspaces VALUES(?1, ?2)", (id as i64, settings)).unwrap();
            assert_eq!(may_leave(&db, id as i64).is_ok(), leaves, "{settings}");
        }
        assert!(may_leave(&db, 99).is_err(), "no such workspace");
    }
}
