//! Public mode only: what one account may keep and send, so that it cannot fill the disk or the memory of a small
//! server. On one computer nothing here refuses.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use dbsc_core::rusqlite::{Connection, OptionalExtension};

use crate::App;
use crate::http::Fail;

/// Workspaces of one account: one per sample, and a few to try.
const WORKSPACES: i64 = 5;
/// Uploaded files of one account, in all its workspaces: the samples need two each.
const FILES: i64 = 10;
/// Bytes an account's uploaded files, their reports and its schema knowledge take on disk.
const STORED_BYTES: i64 = 5 * 1024 * 1024;
/// History lines kept for one account, the newest ones: at most about 60 MB of SQL. A full history stops no query.
const LOG_LINES: i64 = 1_000;
/// Chat turns of one account; deleting a workspace frees them.
const TURNS: i64 = 1_000;

/// New questions one account may put to the model in an hour. An answer takes several seconds of a small server, and
/// one question at a time is answered in the whole app. A saved answer is not counted.
const QUESTIONS_AN_HOUR: usize = 30;
const HOUR: Duration = Duration::from_secs(3600);

/// When each account asked the model within the last hour. In memory: a restart starts the count again.
pub(crate) type Asked = Mutex<HashMap<i64, VecDeque<Instant>>>;

/// Counts one new question of `user` for the model; `Err` when the hour's share is used up.
pub(crate) fn question(app: &App, user: i64) -> Result<(), Fail> {
    if app.public_host.is_none() {
        return Ok(());
    }
    let now = (app.clock)();
    let mut asked = app.asked.lock().unwrap_or_else(PoisonError::into_inner);
    let times = asked.entry(user).or_default();
    while times.front().is_some_and(|&at| now.duration_since(at) >= HOUR) {
        times.pop_front();
    }
    if times.len() >= QUESTIONS_AN_HOUR {
        let message = format!(
            "This demo takes {QUESTIONS_AN_HOUR} new questions an hour from one account. Saved questions still work. Try again later."
        );
        return Err(Fail::Api(StatusCode::TOO_MANY_REQUESTS, "TOO_MANY", message));
    }
    times.push_back(now);
    Ok(())
}

/// The longest a statement may run, the default of a workspace: a longer one would hold one of the few run places.
const TIMEOUT_SECONDS: i64 = 30;

/// Uploads read at the same time: one place for the first account and one for all others, so that the memory of reading
/// stays small (`FILE_BYTES`).
pub(crate) const UPLOADS: usize = 2;
/// The largest uploaded file. Reading one takes up to about 55 times its size, so about 30 MB.
pub(crate) const FILE_BYTES: usize = 512 * 1024;
/// SQL takes about 225 times its size to read, so it gets less: about 30 MB too.
pub(crate) const SQL_BYTES: usize = 128 * 1024;
/// The request of an upload: the file and its multipart frame.
pub(crate) const UPLOAD_BODY_BYTES: usize = FILE_BYTES + 64 * 1024;
/// The schema knowledge as stored: below the limit of the request that saves it again.
pub(crate) const KNOWLEDGE_BYTES: usize = 768 * 1024;

pub(crate) fn reached(message: impl Into<String>) -> Fail {
    Fail::Api(StatusCode::UNPROCESSABLE_ENTITY, "DEMO_LIMIT", message.into())
}

/// The time a statement gets for a workspace that says `seconds`.
pub(crate) fn timeout(app: &App, seconds: i64) -> i64 {
    if app.public_host.is_some() { seconds.min(TIMEOUT_SECONDS) } else { seconds }
}

/// `Err` when a workspace is to be given more time than `timeout` would leave it.
pub(crate) fn chosen_timeout(app: &App, seconds: i64) -> Result<(), Fail> {
    if timeout(app, seconds) == seconds {
        Ok(())
    } else {
        Err(Fail::invalid(format!("In this demo the timeout is 1 to {TIMEOUT_SECONDS} seconds.")))
    }
}

/// `Err` with `message` when `sql`, a count for the account `user`, has come to `most`.
fn below(app: &App, db: &Connection, sql: &str, user: i64, most: i64, message: &str) -> Result<(), Fail> {
    if app.public_host.is_none() {
        return Ok(());
    }
    let now: i64 = db.query_row(sql, [user], |r| r.get(0))?;
    if now < most { Ok(()) } else { Err(reached(message)) }
}

pub(crate) fn workspace(app: &App, db: &Connection, user: i64) -> Result<(), Fail> {
    let sql = "SELECT COUNT(*) FROM workspaces WHERE user_id=?1";
    let message = format!("This demo allows {WORKSPACES} workspaces for one account. Delete one first.");
    below(app, db, sql, user, WORKSPACES, &message)
}

pub(crate) fn turn(app: &App, user: i64) -> Result<(), Fail> {
    let sql = "SELECT COUNT(*) FROM messages m JOIN conversations c ON c.id=m.conversation_id
               JOIN workspaces w ON w.id=c.workspace_id WHERE w.user_id=?1";
    let message = format!("This demo keeps {TURNS} questions for one account. Delete a workspace to ask more.");
    below(app, &app.store.connect()?, sql, user, TURNS, &message)
}

/// Drops the oldest history lines of `user` beyond the limit, and with them the names of deleted workspaces that no
/// line speaks of any more, which nothing shows.
pub(crate) fn roll_history(app: &App, db: &Connection, user: i64) -> Result<(), Fail> {
    if app.public_host.is_none() {
        return Ok(());
    }
    let gone = db.execute(
        "DELETE FROM audit_log WHERE user_id=?1
         AND id <= (SELECT id FROM audit_log WHERE user_id=?1 ORDER BY id DESC LIMIT 1 OFFSET ?2)",
        (user, LOG_LINES),
    )?;
    if gone > 0 {
        db.execute("DELETE FROM deleted_workspaces WHERE id NOT IN (SELECT workspace_id FROM audit_log)", [])?;
    }
    Ok(())
}

/// What `user` has stored: the files, their reports and the schema knowledge, in all workspaces.
fn stored(db: &Connection, user: i64) -> Result<i64, Fail> {
    let sql = "SELECT
        (SELECT COALESCE(SUM(length(s.content) + length(CAST(s.report_json AS BLOB))), 0)
         FROM sources s JOIN workspaces w ON w.id=s.workspace_id WHERE w.user_id=?1)
        + (SELECT COALESCE(SUM(length(CAST(k.doc_json AS BLOB))), 0)
           FROM knowledge k JOIN workspaces w ON w.id=k.workspace_id WHERE w.user_id=?1)";
    Ok(db.query_row(sql, [user], |r| r.get(0))?)
}

fn full() -> Fail {
    reached(format!(
        "This demo keeps {FILES} files, and {} MB of files and descriptions, for one account. Delete a workspace to add more.",
        STORED_BYTES / (1024 * 1024)
    ))
}

/// Room for `more` bytes in one more file.
pub(crate) fn file(app: &App, user: i64, more: usize) -> Result<(), Fail> {
    if app.public_host.is_none() {
        return Ok(());
    }
    let db = app.store.connect()?;
    let sql = "SELECT COUNT(*) FROM sources s JOIN workspaces w ON w.id=s.workspace_id WHERE w.user_id=?1";
    let files: i64 = db.query_row(sql, [user], |r| r.get(0))?;
    if files >= FILES || stored(&db, user)?.saturating_add(more as i64) > STORED_BYTES {
        return Err(full());
    }
    Ok(())
}

/// Room for the schema knowledge of `wid` at `new` bytes, with `beside` bytes stored with it. One that does not grow
/// is always taken, so that what is too large can be made smaller.
pub(crate) fn knowledge(app: &App, db: &Connection, wid: i64, new: usize, beside: usize) -> Result<(), Fail> {
    if app.public_host.is_none() {
        return Ok(());
    }
    let sql = "SELECT w.user_id, COALESCE(length(CAST(k.doc_json AS BLOB)), 0) FROM workspaces w
               LEFT JOIN knowledge k ON k.workspace_id=w.id WHERE w.id=?1";
    let found: Option<(i64, i64)> = db.query_row(sql, [wid], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    // A workspace that is gone takes nothing: the write says so.
    let Some((user, old)) = found else { return Ok(()) };
    if new as i64 <= old && beside == 0 {
        return Ok(());
    }
    if new as i64 > old && new > KNOWLEDGE_BYTES {
        let message = format!(
            "The descriptions of this workspace would be larger than {} KB, the limit of this demo.",
            KNOWLEDGE_BYTES / 1024
        );
        return Err(reached(message));
    }
    if stored(db, user)?.saturating_add(new as i64 - old).saturating_add(beside as i64) > STORED_BYTES {
        return Err(full());
    }
    Ok(())
}
