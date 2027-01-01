//! The installer's part (PLAN.md 12.3, F2 and F6): the accounts on this computer and the server settings to read.
//! Every handler takes `Owner`. No route deletes an account (G5).

use axum::Json;
use axum::extract::{FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::IntoResponse;
use dbsc_core::{Store, rusqlite::OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::Shared;
use crate::auth::{checked_email, checked_password, email_taken, hashed};
use crate::http::{Body, Fail, Owner, Reply, is_owner, off_thread, path_id};
use crate::secrets::{hash_password, new_password};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    id: i64,
    email: String,
    created_at: String,
    workspaces: i64,
    disabled: bool,
    is_owner: bool,
}

/// By id, so the installer (the lowest, as in `is_owner`) comes first.
fn list(app: &crate::App) -> Result<Vec<Account>, Fail> {
    let db = app.store.connect()?;
    let mut statement = db.prepare(
        "SELECT u.id, u.email, u.created_at, (SELECT COUNT(*) FROM workspaces w WHERE w.user_id=u.id), u.disabled,
                u.id = (SELECT MIN(id) FROM users)
         FROM users u ORDER BY u.id",
    )?;
    let rows = statement.query_map([], |r| {
        Ok(Account {
            id: r.get(0)?,
            email: r.get(1)?,
            created_at: r.get(2)?,
            workspaces: r.get(3)?,
            disabled: r.get(4)?,
            is_owner: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The `{uid}` of an account that can be turned off and reset: 404 for an unknown one, 403 for the installer's (G5).
pub(crate) struct Changeable {
    id: i64,
    email: String,
}

impl FromRequestParts<Shared> for Changeable {
    type Rejection = Fail;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, Fail> {
        let id = path_id(parts, "uid").await?;
        let email: Option<String> =
            app.store.connect()?.query_row("SELECT email FROM users WHERE id=?1", [id], |r| r.get(0)).optional()?;
        let email = email.ok_or_else(Fail::not_found)?;
        if is_owner(app, id)? {
            let message = "The first account cannot be turned off or given a new password here.";
            return Err(Fail::Api(StatusCode::FORBIDDEN, "FORBIDDEN", message.into()));
        }
        Ok(Self { id, email })
    }
}

pub(crate) async fn accounts(State(app): State<Shared>, _: Owner) -> Reply {
    Ok(Json(list(&app)?).into_response())
}

#[derive(Deserialize)]
pub(crate) struct NewAccount {
    email: Option<String>,
}

/// Also while registration is closed. The app makes the password (S6); this answer is the only place it is in.
pub(crate) async fn add(State(app): State<Shared>, Owner(by): Owner, Body(body): Body<NewAccount>) -> Reply {
    let email = checked_email(body.email)?;
    let password = new_password();
    let hash = hashed(&app, password.clone()).await?;
    let db = app.store.connect()?;
    let added = db.execute(
        "INSERT OR IGNORE INTO users(email, password_hash, created_at) VALUES (?1, ?2, ?3)",
        (&email, hash, Store::now()),
    )?;
    if added != 1 {
        return Err(email_taken());
    }
    let id = db.last_insert_rowid();
    // One line per account action: ids only, never an email or a password.
    tracing::info!(by, account = id, "Account added.");
    let answer = json!({ "id": id, "email": email, "password": password });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

#[derive(Deserialize)]
pub(crate) struct Disabled {
    disabled: bool,
}

/// Turning off ends every sign-in of the account (S7) and keeps everything it has.
pub(crate) async fn set_disabled(
    State(app): State<Shared>,
    Owner(by): Owner,
    account: Changeable,
    Body(body): Body<Disabled>,
) -> Reply {
    app.store
        .connect()?
        .execute("UPDATE users SET disabled=?1, session = session + ?1 WHERE id=?2", (body.disabled, account.id))?;
    let action = if body.disabled { "Account turned off." } else { "Account turned on." };
    tracing::info!(by, account = account.id, "{action}");
    let changed = list(&app)?.into_iter().find(|a| a.id == account.id).ok_or_else(Fail::not_found)?;
    Ok(Json(changed).into_response())
}

/// The owner of public mode, made before the app listens from `OwnerEmail` and `OwnerPassword` when there is no account
/// (ADR 0005, 5); with an account both are ignored. The checks are those of registration, and only the hash is stored.
/// `true` when it was made. The reason not to start names the setting, never its value.
pub fn seed_owner(store: &Store, email: Option<String>, password: Option<String>) -> Result<bool, String> {
    let fail = |e: dbsc_core::rusqlite::Error| format!("The owner account cannot be made: {e}");
    let db = store.connect().map_err(fail)?;
    let some: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM users)", [], |r| r.get(0)).map_err(fail)?;
    if some {
        return Ok(false);
    }
    let email = checked_email(email).map_err(|_| "OwnerEmail must be an email address to make the first account.")?;
    let password =
        checked_password(password).map_err(|_| "OwnerPassword must have 10 to 200 characters to make the first account.")?;
    // Of two starts at the same time only one makes it.
    let added = db
        .execute(
            "INSERT INTO users(email, password_hash, created_at)
             SELECT ?1, ?2, ?3 WHERE NOT EXISTS (SELECT 1 FROM users)",
            (email, hash_password(&password), Store::now()),
        )
        .map_err(fail)?;
    if added == 1 {
        tracing::info!(by = "server settings", account = db.last_insert_rowid(), "Account added.");
    }
    Ok(added == 1)
}

/// Makes a new password for the account of this email (upper or lower case) and ends its sign-ins (S6, S7). `None`
/// when no account has it, else the account's id and the password. For the owner's route below and the
/// `--reset-password` command; only the hash is stored.
pub fn give_new_password(store: &Store, email: &str) -> dbsc_core::rusqlite::Result<Option<(i64, String)>> {
    let password = new_password();
    let id: Option<i64> = store
        .connect()?
        .query_row(
            "UPDATE users SET password_hash=?1, session = session + 1 WHERE email=?2 RETURNING id",
            (hash_password(&password), email),
            |r| r.get(0),
        )
        .optional()?;
    Ok(id.map(|id| (id, password)))
}

/// A new password: the old one and every sign-in end (S7), and the failed tries are forgotten (S10).
pub(crate) async fn reset(State(app): State<Shared>, Owner(by): Owner, account: Changeable) -> Reply {
    let (store, email) = (app.store.clone(), account.email.clone());
    let given = off_thread(&app.hashing, move || give_new_password(&store, &email)).await??;
    let (id, password) = given.ok_or_else(Fail::not_found)?;
    tracing::info!(by, account = id, "New password given.");
    app.attempts.clear(&account.email.to_ascii_lowercase());
    Ok(Json(json!({ "password": password })).into_response())
}

/// Two settings, read only. No other value of `.env` leaves the app (S20).
pub(crate) async fn server(State(app): State<Shared>, _: Owner) -> Reply {
    let data = app.data_dir.to_string_lossy();
    Ok(Json(json!({ "registrationOpen": app.allow_registration, "dataDir": data })).into_response())
}

/// Marks a workspace that `samples/hosted/prepare.py` made ready, whoever's it is. In public mode its account cannot
/// delete it. No route takes the mark away.
pub(crate) async fn prepared(State(app): State<Shared>, _: Owner, Path(wid): Path<i64>) -> Reply {
    let db = app.store.connect()?;
    let changed = db.execute("UPDATE workspaces SET prepared=1 WHERE id=?1 AND prepared=0", [wid])?;
    if changed == 0 && !db.query_row("SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1)", [wid], |r| r.get(0))? {
        return Err(Fail::not_found());
    }
    Ok(Json(json!({ "changed": changed == 1 })).into_response())
}
