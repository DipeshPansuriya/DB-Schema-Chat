//! Conversations of a workspace and the log of every attempted query.

use std::time::Instant;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::request::Parts;
use axum::response::IntoResponse;
use dbsc_core::Store;
use dbsc_core::rusqlite::{OptionalExtension, TransactionBehavior, params_from_iter};
use dbsc_knowledge::hidden_in_name;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::{Body, Fail, Owned, Reply, User, bad_request, path_id};
use crate::{App, Shared, caps};

/// Pinned chats of one workspace: half of the list, so that recent chats still show.
const PINS: i64 = 10;
/// The longest name a person may give a chat, in characters.
const NAME: usize = 80;

pub(crate) async fn conversations(State(app): State<Shared>, Owned { wid, .. }: Owned) -> Reply {
    let db = app.store.connect()?;
    // `lastAt`: when the latest question of the chat was asked.
    let mut statement = db.prepare(
        "SELECT id, title, pinned,
         COALESCE((SELECT created_at FROM messages WHERE conversation_id=conversations.id ORDER BY id DESC LIMIT 1), created_at)
         FROM conversations WHERE workspace_id=?1 ORDER BY pinned DESC, id DESC LIMIT 20",
    )?;
    let list = statement
        .query_map([wid], |r| {
            let mut chat = chat_item(r.get(0)?, r.get(1)?, r.get(2)?);
            chat["lastAt"] = r.get::<_, String>(3)?.into();
            Ok(chat)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(list).into_response())
}

fn chat_item(id: i64, title: String, pinned: bool) -> Value {
    json!({ "id": id, "title": title, "pinned": pinned })
}

#[derive(Deserialize)]
pub(crate) struct Change {
    title: Option<String>,
    pinned: Option<bool>,
}

/// A new name, a pin or both: all of it, or nothing.
pub(crate) async fn change(
    State(app): State<Shared>,
    Owned { wid, .. }: Owned,
    ConversationId(cid): ConversationId,
    Body(Change { title, pinned }): Body<Change>,
) -> Reply {
    if title.is_none() && pinned.is_none() {
        return Err(Fail::invalid("Send a name, a pin or both."));
    }
    let title = title.map(|title| name(&title)).transpose()?;
    let mut db = app.store.connect()?;
    // The pins are counted and set in one write, so that two calls cannot both take the last one.
    let writing = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (old_title, was_pinned): (String, bool) = writing
        .query_row("SELECT title, pinned FROM conversations WHERE id=?1 AND workspace_id=?2", (cid, wid), |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?
        .ok_or_else(Fail::not_found)?;
    if pinned == Some(true) && !was_pinned {
        let pins: i64 =
            writing.query_row("SELECT COUNT(*) FROM conversations WHERE workspace_id=?1 AND pinned", [wid], |r| r.get(0))?;
        if pins >= PINS {
            return Err(Fail::conflict("TOO_MANY_PINS", "You can pin 10 chats. Unpin one first."));
        }
    }
    let (title, pinned) = (title.unwrap_or(old_title), pinned.unwrap_or(was_pinned));
    writing.execute("UPDATE conversations SET title=?1, pinned=?2 WHERE id=?3", (&title, pinned, cid))?;
    writing.commit()?;
    Ok(Json(chat_item(cid, title, pinned)).into_response())
}

/// A name as it is stored: trimmed, one line of plain text.
fn name(given: &str) -> Result<String, Fail> {
    let name = given.trim();
    if name.is_empty() {
        return Err(Fail::invalid("Type a name."));
    }
    if name.chars().any(hidden_in_name) {
        return Err(Fail::invalid("A name cannot hold line breaks or other control characters."));
    }
    if name.chars().all(shows_nothing) {
        return Err(Fail::invalid("Type a name."));
    }
    if name.chars().count() > NAME {
        return Err(Fail::invalid(format!("A name is at most {NAME} characters.")));
    }
    Ok(name.to_string())
}

/// Space, and the characters that are drawn as nothing or as a blank and are not refused outright.
fn shows_nothing(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '\u{ad}' | '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
                | '\u{200c}' | '\u{200d}' | '\u{2061}'..='\u{2064}' | '\u{206a}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
                | '\u{ffa0}' | '\u{e0000}'..='\u{e0fff}'
        )
}

/// The `{cid}` of the path.
pub(crate) struct ConversationId(i64);

impl FromRequestParts<Shared> for ConversationId {
    type Rejection = Fail;

    async fn from_request_parts(parts: &mut Parts, _: &Shared) -> Result<Self, Fail> {
        path_id(parts, "cid").await.map(Self)
    }
}

pub(crate) fn owns_conversation(app: &App, wid: i64, cid: i64) -> Result<bool, Fail> {
    let count: i64 = app.store.connect()?.query_row(
        "SELECT COUNT(*) FROM conversations WHERE id=?1 AND workspace_id=?2",
        (cid, wid),
        |r| r.get(0),
    )?;
    Ok(count > 0)
}

fn stored_json(text: Option<String>) -> Result<Value, Fail> {
    Ok(match text {
        Some(text) => serde_json::from_str(&text)?,
        None => Value::Null,
    })
}

pub(crate) async fn conversation(
    State(app): State<Shared>,
    Owned { wid, .. }: Owned,
    ConversationId(cid): ConversationId,
) -> Reply {
    if !owns_conversation(&app, wid, cid)? {
        return Err(Fail::not_found());
    }
    let db = app.store.connect()?;
    let mut statement = db.prepare(
        "SELECT id, question, status, sql, explanation, assumptions_json, options_json, model, details_json, checked_sql, rating
         FROM messages WHERE conversation_id=?1 ORDER BY id",
    )?;
    type Text = Option<String>;
    let rows = statement
        .query_map([cid], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
            ))
        })?
        .collect::<Result<Vec<(i64, Text, Text, Text, Text, Text, Text, Text, Text, Text, Text)>, _>>()?;
    let messages = rows
        .into_iter()
        .map(|(id, question, status, sql, explanation, assumptions, options, model, details, checked, rating)| {
            // A clarify turn keeps the question it asked where the others keep the explanation.
            let clarify = status.as_deref() == Some("clarify");
            let none = Some(String::new());
            let (explanation, asked) = if clarify { (none, explanation) } else { (explanation, none) };
            let mut message = json!({
                "conversationId": cid, "messageId": id, "userText": question, "status": status, "sql": sql,
                "explanation": explanation, "question": asked,
                "assumptions": stored_json(assumptions)?, "options": stored_json(options)?,
                "model": model, "details": stored_json(details)?, "rating": rating,
            });
            if let Some(checked) = checked {
                message["checkedSql"] = checked.into();
            }
            Ok(message)
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    Ok(Json(messages).into_response())
}

/// The `{mid}` of the path.
pub(crate) struct MessageId(i64);

impl FromRequestParts<Shared> for MessageId {
    type Rejection = Fail;

    async fn from_request_parts(parts: &mut Parts, _: &Shared) -> Result<Self, Fail> {
        path_id(parts, "mid").await.map(Self)
    }
}

/// What the person thought of an answer: `up`, `down`, or `null` to take it back. Kept with the turn, nowhere else.
pub(crate) async fn rate(
    State(app): State<Shared>,
    Owned { wid, .. }: Owned,
    ConversationId(cid): ConversationId,
    MessageId(mid): MessageId,
    Body(body): Body<Value>,
) -> Reply {
    let rating = match body.get("rating") {
        Some(Value::Null) => None,
        Some(Value::String(rating)) if rating == "up" || rating == "down" => Some(rating.as_str()),
        _ => return Err(Fail::invalid("A rating is up, down or null.")),
    };
    // One statement, so that the chat is still of this workspace when it is written.
    let changed = app.store.connect()?.execute(
        "UPDATE messages SET rating=?1 WHERE id=?2 AND conversation_id=?3
         AND EXISTS (SELECT 1 FROM conversations WHERE id=?3 AND workspace_id=?4)",
        (rating, mid, cid, wid),
    )?;
    if changed == 0 {
        return Err(Fail::not_found());
    }
    Ok(Json(json!({ "messageId": mid, "rating": rating })).into_response())
}

/// One attempted query. A line is added once and ended once when the query was sent. The app deletes none, but in
/// public mode the oldest of an account beyond its limit (`caps::roll_history`).
pub(crate) struct Attempt<'a> {
    pub user: i64,
    pub wid: i64,
    pub sql: &'a str,
    pub verdict: &'a str,
    pub reason: Option<&'a str>,
    pub model: &'a str,
}

/// The number of the new line. Not `RETURNING`: it hands out the number also when the commit then fails.
pub(crate) fn record(app: &App, a: &Attempt) -> Result<i64, Fail> {
    let mut db = app.store.connect()?;
    let adding = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    adding.execute(
        "INSERT INTO audit_log(user_id, workspace_id, at, sql, verdict, reason, model)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        dbsc_core::rusqlite::params![a.user, a.wid, Store::now(), a.sql, a.verdict, a.reason, a.model],
    )?;
    let id = adding.last_insert_rowid();
    caps::roll_history(app, &adding, a.user)?;
    adding.commit()?;
    Ok(id)
}

const STOPPED: &str = "Stopped before the result came back. The database may still have run it.";

const APP_STOPPED: &str = "The app stopped before the run ended.";

/// Ends the lines that an earlier start of the app left `running`. No run lasts 10 minutes; a younger line may belong to
/// a run that still works.
pub(crate) fn end_old(store: &Store) -> Result<(), Fail> {
    store.connect()?.execute(
        "UPDATE audit_log SET verdict='error', reason=?1
         WHERE verdict='running' AND datetime(at) < datetime('now', '-10 minutes')",
        [APP_STOPPED],
    )?;
    Ok(())
}

/// The line of a statement that is on its way to the database. Dropped before `close`, also by a request that went
/// away, it ends as `cancelled`.
pub(crate) struct OpenLine {
    store: Store,
    id: i64,
    since: Instant,
    done: bool,
}

/// Writes the line, before the statement is sent: without a line nothing may be run.
pub(crate) fn open(app: &App, user: i64, wid: i64, sql: &str, model: &str) -> Result<OpenLine, Fail> {
    let id = record(app, &Attempt { user, wid, sql, verdict: "running", reason: None, model })?;
    Ok(OpenLine { store: app.store.clone(), id, since: Instant::now(), done: false })
}

impl OpenLine {
    pub(crate) fn close(mut self, verdict: &str, reason: &str, row_count: Option<i64>, ms: Option<i64>) -> Result<(), Fail> {
        // A failed write leaves the line `running`: it must not be told as a stopped run.
        self.done = true;
        self.end(verdict, reason, row_count, ms)
    }

    fn end(&self, verdict: &str, reason: &str, row_count: Option<i64>, ms: Option<i64>) -> Result<(), Fail> {
        let changed = self.store.connect()?.execute(
            "UPDATE audit_log SET verdict=?1, reason=?2, row_count=?3, ms=?4 WHERE id=?5 AND verdict='running'",
            (verdict, reason, row_count, ms, self.id),
        )?;
        if changed == 0 {
            return Err(Fail::Internal("the audit line is gone"));
        }
        Ok(())
    }
}

impl Drop for OpenLine {
    fn drop(&mut self) {
        if !self.done {
            // Nobody is left to tell of a failure, so only the operator's log has it.
            if self.end("cancelled", STOPPED, None, Some(self.since.elapsed().as_millis() as i64)).is_err() {
                tracing::error!("The audit line of a stopped run could not be ended.");
            }
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct Take {
    take: Option<i32>,
}

pub(crate) async fn audit(
    State(app): State<Shared>,
    Owned { wid, .. }: Owned,
    query: Result<Query<Take>, QueryRejection>,
) -> Reply {
    lines(&app, "workspace_id=?1", [wid], query)
}

/// The newest lines that `filter` picks; `filter` is SQL of this file, its values are bound.
fn lines<const N: usize>(app: &App, filter: &str, bound: [i64; N], query: Result<Query<Take>, QueryRejection>) -> Reply {
    let Query(Take { take }) = query.map_err(|_| bad_request())?;
    let db = app.store.connect()?;
    let mut statement = db.prepare(&format!(
        "SELECT at, sql, verdict, reason, row_count, ms, model FROM audit_log WHERE {filter} ORDER BY id DESC LIMIT ?{}",
        N + 1
    ))?;
    let values = bound.into_iter().chain([i64::from(take.unwrap_or(100).clamp(1, 500))]);
    let list = statement
        .query_map(params_from_iter(values), |r| {
            Ok(json!({
                "at": r.get::<_, String>(0)?, "sql": r.get::<_, String>(1)?, "verdict": r.get::<_, String>(2)?,
                "reason": r.get::<_, Option<String>>(3)?, "rowCount": r.get::<_, Option<i64>>(4)?,
                "ms": r.get::<_, Option<i64>>(5)?, "model": r.get::<_, Option<String>>(6)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(list).into_response())
}

/// A line of a workspace that is gone. Who may read it is the line's `user_id`, so another account's never is (S18).
const GONE: &str = "NOT EXISTS (SELECT 1 FROM workspaces w WHERE w.id=audit_log.workspace_id)";

/// The caller's deleted workspaces that ran a query, newest first. Name and date are `null` for one deleted before
/// they were kept (PLAN.md 12.3, F5).
pub(crate) async fn deleted(State(app): State<Shared>, User(user): User) -> Reply {
    let db = app.store.connect()?;
    let mut statement = db.prepare(&format!(
        "SELECT audit_log.workspace_id, d.name, d.deleted_at, COUNT(*) FROM audit_log
         LEFT JOIN deleted_workspaces d ON d.id=audit_log.workspace_id
         WHERE audit_log.user_id=?1 AND {GONE}
         GROUP BY audit_log.workspace_id ORDER BY d.deleted_at DESC, audit_log.workspace_id DESC"
    ))?;
    let list = statement
        .query_map([user.user], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?, "name": r.get::<_, Option<String>>(1)?,
                "deletedAt": r.get::<_, Option<String>>(2)?, "queries": r.get::<_, i64>(3)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(list).into_response())
}

pub(crate) async fn deleted_audit(
    State(app): State<Shared>,
    User(user): User,
    Path(wid): Path<String>,
    query: Result<Query<Take>, QueryRejection>,
) -> Reply {
    let wid: i64 = wid.parse().map_err(|_| Fail::not_found())?;
    lines(&app, &format!("workspace_id=?1 AND user_id=?2 AND {GONE}"), [wid, user.user], query)
}
