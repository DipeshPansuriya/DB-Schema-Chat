//! Saved queries (PLAN.md 11.3, step 5): a question marked correct, or typed in with its SQL, and the routes that
//! save, list and delete it. The only place that writes the `examples` table. A stored SQL is hostile text like the
//! model's: every run of it goes through `Target`, and nothing of an earlier check is kept.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use chrono::{DateTime, Local, NaiveDate};
use dbsc_core::Store;
use dbsc_core::rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use dbsc_knowledge::saved::{self, Filled, MAX_SAVED};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::ask::{self, Target};
use crate::connection::{self, no_connection};
use crate::http::{self, Body, Fail, Owned, Reply};
use crate::workspaces::WorkspaceSettings;
use crate::{App, Shared, sources};

/// Requests for the saved questions that one account may have under way, the waiting ones included: a page asks once, so
/// this is room for a few tabs.
const LISTS_PER_USER: usize = 4;
/// The same for all accounts together, so that the waiting line stays short.
const LISTS: usize = 16;

/// The requests for the saved questions under way, counted by user.
#[derive(Default)]
pub(crate) struct Lists(Arc<Mutex<HashMap<i64, usize>>>);

/// One such request. Dropping it, also with a cancelled request, counts it no more.
struct Listing {
    users: Arc<Mutex<HashMap<i64, usize>>>,
    user: i64,
}

impl Lists {
    fn claim(&self, user: i64) -> Option<Listing> {
        let mut users = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if users.values().sum::<usize>() >= LISTS || users.get(&user).is_some_and(|&under| under >= LISTS_PER_USER) {
            return None;
        }
        *users.entry(user).or_default() += 1;
        Some(Listing { users: self.0.clone(), user })
    }
}

impl Drop for Listing {
    fn drop(&mut self) {
        let mut users = self.users.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(under) = users.get_mut(&self.user) {
            *under -= 1;
            if *under == 0 {
                users.remove(&self.user);
            }
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct SaveInput {
    /// The turn that was marked correct. This or `question`, never both.
    message_id: Option<i64>,
    /// A question the person typed in, to be saved with their own `sql`.
    question: Option<String>,
    /// The SQL the person corrected or wrote; with `messageId` and without it, the SQL of the turn.
    sql: Option<String>,
}

/// What is to be saved, before its SQL is checked.
struct Marked {
    question: String,
    sql: String,
    /// The day "last month" is counted from: that of the question, not of the save.
    asked_on: NaiveDate,
}

struct Row {
    id: i64,
    question: String,
    sql: String,
    created_at: String,
}

fn not_saveable(reason: impl Into<String>) -> Fail {
    Fail::unprocessable("NOT_SAVEABLE", reason)
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// The day of a stored time, where the computer is.
fn local_day(stored: &str) -> Result<NaiveDate, Fail> {
    Ok(DateTime::parse_from_rfc3339(stored).map_err(|_| Fail::Internal("a stored time"))?.with_timezone(&Local).date_naive())
}

/// The saved queries of one workspace, newest first.
fn rows(db: &Connection, wid: i64) -> Result<Vec<Row>, Fail> {
    let mut query = db.prepare("SELECT id, question, sql, created_at FROM examples WHERE workspace_id=?1 ORDER BY id DESC")?;
    let row =
        |r: &dbsc_core::rusqlite::Row| Ok(Row { id: r.get(0)?, question: r.get(1)?, sql: r.get(2)?, created_at: r.get(3)? });
    Ok(query.query_map([wid], row)?.collect::<Result<_, _>>()?)
}

pub(crate) struct Found {
    pub question: String,
    /// The day it was saved.
    pub saved_on: NaiveDate,
    pub filled: Filled,
}

/// The saved question that `asked` repeats, with the SQL to run today. Exact words first, then templates, each newest
/// first.
pub(crate) fn find(app: &App, wid: i64, asked: &str) -> Result<Option<Found>, Fail> {
    let today = today();
    let mut all = rows(&app.store.connect()?, wid)?;
    all.sort_by_key(|row| saved::period_of(&row.sql, &row.question).is_some());
    let found = all.into_iter().find_map(|row| {
        let filled = saved::fill(&row.question, &row.sql, asked, today)?;
        Some((row, filled))
    });
    found.map(|(row, filled)| Ok(Found { saved_on: local_day(&row.created_at)?, question: row.question, filled })).transpose()
}

/// The question and SQL of a turn that was marked correct.
fn from_turn(app: &App, wid: i64, message: i64, edited: Option<String>) -> Result<Marked, Fail> {
    type Text = Option<String>;
    let turn: Option<(Text, Text, Text, Text, String, bool)> = app
        .store
        .connect()?
        .query_row(
            "SELECT m.question, m.status, m.sql, m.details_json, m.created_at,
                    EXISTS(SELECT 1 FROM messages e WHERE e.conversation_id=m.conversation_id AND e.id<m.id)
             FROM messages m JOIN conversations c ON c.id=m.conversation_id WHERE m.id=?1 AND c.workspace_id=?2",
            (message, wid),
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?;
    let (question, status, sql, details, asked_at, later) = turn.ok_or_else(Fail::not_found)?;
    let question = question.unwrap_or_default();
    if later {
        return Err(not_saveable("Only the first question of a chat can be saved. Ask it in a new chat."));
    }
    // A saved view query would hold the view's SQL, which a follow-up sends to the model.
    let details: Value = match details {
        Some(json) => serde_json::from_str(&json)?,
        None => Value::Null,
    };
    if !details["modelSql"].is_null() {
        return Err(not_saveable("This answer used a view and cannot be saved."));
    }
    let sql = match edited {
        Some(edited) => edited.trim().to_string(),
        None if status.as_deref() == Some("answered") => sql.unwrap_or_default(),
        None => return Err(not_saveable("Only an answered question can be saved.")),
    };
    Ok(Marked { question, sql, asked_on: local_day(&asked_at)? })
}

/// A question typed in with its SQL: it has no turn, so it is asked today.
fn typed(question: &str, sql: Option<String>) -> Result<Marked, Fail> {
    let question = ask::typed_question(question)?;
    // Nothing would ever match it.
    if saved::fill(question, "", question, today()).is_none() {
        return Err(not_saveable("Type a question with at least one word."));
    }
    let sql = sql.unwrap_or_default().trim().to_string();
    Ok(Marked { question: question.to_string(), sql, asked_on: today() })
}

/// Saves the answer of a first turn that was marked correct, or a typed question with its SQL: the SQL is checked and
/// run once, then stored. No model is asked.
pub(crate) async fn save(State(app): State<Shared>, Owned { user, wid, session }: Owned, Body(input): Body<SaveInput>) -> Reply {
    // A saved question has run once: without a connection there is nothing to run it on.
    if !connection::is_saved(&app, wid)? {
        let message = "A question can be saved only while a database is connected, because it is run once first.";
        return Err(Fail::unprocessable("NO_CONNECTION", message));
    }
    let Marked { question, sql, asked_on } = match (input.message_id, input.question) {
        (Some(message), None) => from_turn(&app, wid, message, input.sql)?,
        (None, Some(question)) => typed(&question, input.sql)?,
        _ => return Err(Fail::invalid("Send either messageId or question, not both.")),
    };
    if sql.is_empty() || sql.encode_utf16().count() > app.limits.max_sql_length {
        return Err(not_saveable("The SQL is empty or too long."));
    }

    // Held to the end: the owner's saves of this workspace come one after the other, so the count below holds.
    let claim = app.busy.claim(user, wid).ok_or_else(ask::user_is_busy)?;
    let (database, secret) = connection::open(&app, wid)?.ok_or_else(no_connection)?;
    let made = saved::stored_sql(database.kind(), &question, &sql, asked_on);
    let replaced = |row: &Row, stored: &str| saved::same_key((&row.question, &row.sql), (&question, stored));
    let key = made.as_deref().unwrap_or(&sql);
    let others = rows(&app.store.connect()?, wid)?.iter().filter(|row| !replaced(row, key)).count();
    if others >= MAX_SAVED {
        return Err(not_saveable(format!("At most {MAX_SAVED} questions are saved. Delete one first.")));
    }

    claim.in_database();
    let catalog = sources::catalog(&app, wid)?;
    let (_, doc) = sources::load(&app, wid)?;
    let settings = WorkspaceSettings::load(&app.store.connect()?, wid)?;
    let secret = Some(secret);
    let target = Target { app: &app, user, session, wid, database, secret, doc: &doc, catalog: &catalog, settings };
    target.check_run(&sql).await?.map_err(not_saveable)?;

    // What is stored is what went into the guard, never its printed text: the guard cannot read that again.
    let stored = made.map_err(not_saveable)?;
    let mut db = app.store.connect()?;
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // The workspace may be gone since the save began.
    let there: bool = transaction.query_row("SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1)", [wid], |r| r.get(0))?;
    if !there {
        return Err(Fail::not_found());
    }
    let mut older = 0;
    for row in rows(&transaction, wid)?.iter().filter(|row| replaced(row, &stored)) {
        older += transaction.execute("DELETE FROM examples WHERE id=?1 AND workspace_id=?2", (row.id, wid))?;
    }
    // Not `RETURNING` (history.rs).
    transaction.execute(
        "INSERT INTO examples(workspace_id, question, sql, created_at) VALUES(?1, ?2, ?3, ?4)",
        (wid, &question, &stored, Store::now()),
    )?;
    let id = transaction.last_insert_rowid();
    transaction.commit()?;
    let period = saved::period_of(&stored, &question);
    let body = json!({ "id": id, "question": question, "period": period, "replaced": older > 0 });
    Ok((StatusCode::CREATED, Json(body)).into_response())
}

/// Each with why it would be refused today: the guard only, nothing is run. No reason without a schema, or once the
/// connection the schema was read with is gone.
pub(crate) async fn list(State(app): State<Shared>, Owned { user, wid, .. }: Owned) -> Reply {
    let _listing = app.lists.claim(user).ok_or_else(|| {
        let message = "Too many requests for the saved questions at once. Try again in a moment.";
        Fail::Api(StatusCode::TOO_MANY_REQUESTS, "TOO_MANY", message.into())
    })?;
    // Nothing is loaded before the check has its place. What is loaded then is at most `MAX_SAVED` questions with
    // their SQL, each no longer than a save accepts, and the schema.
    let place = http::place(&app.checking).await?;
    let all = rows(&app.store.connect()?, wid)?;
    // A workspace with no schema yet has nothing to check against either.
    let check = match connection::database_of(&app, wid)? {
        Some(database)
            if sources::has_catalog(&app, wid)? && (connection::is_saved(&app, wid)? || sources::from_file(&app, wid)?) =>
        {
            let catalog = sources::catalog(&app, wid)?;
            let (_, doc) = sources::load(&app, wid)?;
            Some((database, ask::allowed_objects(&app, wid, &doc, &catalog)?))
        }
        _ => None,
    };
    let today = today();
    // Up to `MAX_SAVED` statements go through the guard: not on a request thread.
    let checked = move || -> Vec<Value> {
        all.into_iter()
            .map(|row| {
                let problem = check.as_ref().and_then(|(database, allowed)| {
                    match saved::fill(&row.question, &row.sql, &row.question, today) {
                        Some(filled) => database.guard(&filled.sql, allowed).err().map(|rejection| rejection.reason),
                        None => Some("This question cannot be matched any more. Delete it.".to_string()),
                    }
                });
                json!({ "id": row.id, "question": row.question, "sql": row.sql,
                "period": saved::period_of(&row.sql, &row.question), "createdAt": row.created_at, "problem": problem })
            })
            .collect()
    };
    Ok(Json(http::in_place(place, checked).await?).into_response())
}

pub(crate) async fn delete(State(app): State<Shared>, Owned { wid, .. }: Owned, Path((_, id)): Path<(String, String)>) -> Reply {
    let id: i64 = id.parse().map_err(|_| Fail::not_found())?;
    let gone = app.store.connect()?.execute("DELETE FROM examples WHERE id=?1 AND workspace_id=?2", (id, wid))?;
    if gone == 0 {
        return Err(Fail::not_found());
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}
