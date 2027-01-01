//! Sign-in by email.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::header::SET_COOKIE;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use dbsc_core::{Store, rusqlite::OptionalExtension};
use serde::Deserialize;
use serde_json::json;

use crate::Shared;
use crate::http::{Body, Fail, Reply, User, is_owner, now_seconds, off_thread};
use crate::secrets::{Identity, hash_password, verify_password};

/// Failed sign-ins per email within `WINDOW` before the email waits for `WINDOW` (ADR 0004, M2). In public mode: per
/// email and client address, so that a stranger cannot make the owner of an account wait.
const FAILURES: usize = 5;
/// Public mode: failed sign-ins per email from all addresses together, which slows guessing spread over many of them.
/// Twenty times one address, so that it takes at least 20 addresses to reach.
const FAILURES_FROM_ALL: usize = 100;
const WINDOW: Duration = Duration::from_secs(15 * 60);
const TRACKED: usize = 1000;
/// Characters of an email without an account that are kept: such a one has whatever length the request has.
const KEPT: usize = 320;

#[derive(Default)]
struct Tries {
    at: Vec<Instant>,
    locked: Option<Instant>,
}

impl Tries {
    fn waits(&self, now: Instant) -> bool {
        self.locked.is_some_and(|since| now.duration_since(since) < WINDOW)
    }

    /// Forgets what is older than the window.
    fn age(&mut self, now: Instant) {
        self.at.retain(|&at| now.duration_since(at) < WINDOW);
        if !self.waits(now) {
            self.locked = None;
        }
    }
}

type Table = Mutex<HashMap<String, Tries>>;

/// The sign-ins that did not succeed, in memory only, by email; in public mode by email and client address, with the
/// count of all addresses beside it. Emails without an account have tables of their own, so that made-up ones take no
/// room from the accounts.
#[derive(Default)]
pub(crate) struct Attempts {
    known: Table,
    unknown: Table,
    known_from_all: Table,
    unknown_from_all: Table,
}

/// Counts one try in `tries`: `false` when it has to wait, which it does after `limit` of them.
fn count(tries: &mut Tries, now: Instant, limit: usize) -> bool {
    tries.age(now);
    if tries.locked.is_some() {
        return false;
    }
    tries.at.push(now);
    if tries.at.len() >= limit {
        tries.locked = Some(now);
    }
    true
}

/// The entry for `key` of a table of made-up names: a full table forgets the one tried longest ago.
fn entry_or_forget(all: &mut HashMap<String, Tries>, key: String) -> &mut Tries {
    if !all.contains_key(&key) && all.len() >= TRACKED {
        let oldest = all.iter().min_by_key(|(_, tries)| tries.at.last().copied()).map(|(key, _)| key.clone());
        oldest.and_then(|key| all.remove(&key));
    }
    all.entry(key).or_default()
}

fn lock(table: &Table) -> std::sync::MutexGuard<'_, HashMap<String, Tries>> {
    table.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An email has no line break, so this names one email and one address.
fn pair(email: &str, address: IpAddr) -> String {
    format!("{email}\n{address}")
}

impl Attempts {
    /// Counts one try before the password is looked at, so that tries made at the same time cannot pass the limit.
    /// A right password takes the count away again. `false`: this email has to wait, or it is a new one and there is
    /// no room for it: an email with a failed try in the window is never forgotten to make room.
    fn take(&self, email: &str, now: Instant) -> bool {
        let mut all = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if !all.contains_key(email) && all.len() >= TRACKED {
            all.retain(|_, tries| {
                tries.age(now);
                !tries.at.is_empty() || tries.locked.is_some()
            });
            if all.len() >= TRACKED {
                return false;
            }
        }
        count(all.entry(email.into()).or_default(), now, FAILURES)
    }

    /// `take` for an email without an account. A full table forgets the one tried longest ago, and never refuses: a
    /// refusal would be an answer that an email with an account does not get.
    fn take_unknown(&self, email: &str, now: Instant) -> bool {
        let email: String = email.chars().take(KEPT).collect();
        let mut all = lock(&self.unknown);
        count(entry_or_forget(&mut all, email), now, FAILURES)
    }

    /// `take` in public mode, for an email with an account. Never refused for lack of room: an account has at most
    /// `FAILURES_FROM_ALL` tries in a window, so the accounts bound the table.
    fn take_from(&self, email: &str, address: IpAddr, now: Instant) -> bool {
        let mut totals = lock(&self.known_from_all);
        let total = totals.entry(email.into()).or_default();
        total.age(now);
        if total.locked.is_some() {
            return false;
        }
        let mut pairs = lock(&self.known);
        if pairs.len() >= TRACKED {
            pairs.retain(|_, tries| {
                tries.age(now);
                !tries.at.is_empty() || tries.locked.is_some()
            });
        }
        count(pairs.entry(pair(email, address)).or_default(), now, FAILURES) && count(total, now, FAILURES_FROM_ALL)
    }

    /// `take_from` for an email without an account, with the same limits, so that they say nothing about it.
    fn take_unknown_from(&self, email: &str, address: IpAddr, now: Instant) -> bool {
        let email: String = email.chars().take(KEPT).collect();
        let mut totals = lock(&self.unknown_from_all);
        let total = entry_or_forget(&mut totals, email.clone());
        total.age(now);
        if total.locked.is_some() {
            return false;
        }
        let mut pairs = lock(&self.unknown);
        count(entry_or_forget(&mut pairs, pair(&email, address)), now, FAILURES) && count(total, now, FAILURES_FROM_ALL)
    }

    /// After a right password: the tries of this address go, and its own try from the count of all addresses.
    fn succeeded(&self, email: &str, address: Option<IpAddr>) {
        let Some(address) = address else { return self.clear(email) };
        lock(&self.known).remove(&pair(email, address));
        if let Some(total) = lock(&self.known_from_all).get_mut(email) {
            total.at.pop();
            if total.at.len() < FAILURES_FROM_ALL {
                total.locked = None;
            }
        }
    }

    /// Forgets every try for this account, from every address.
    pub(crate) fn clear(&self, email: &str) {
        let of_address = format!("{email}\n");
        lock(&self.known).retain(|key, _| key != email && !key.starts_with(&of_address));
        lock(&self.known_from_all).remove(email);
    }
}

/// The address a sign-in comes from: `None` on one computer, where nothing of it is read. In public mode the app is
/// reached through the proxy alone, which appends the address it saw to `X-Forwarded-For`: only the last entry is
/// taken, since the client writes what stands before it. Without the header, the address of the connection.
pub(crate) struct Client(Option<IpAddr>);

impl FromRequestParts<Shared> for Client {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, Self::Rejection> {
        if app.public_host.is_none() {
            return Ok(Self(None));
        }
        let forwarded = parts.headers.get_all("x-forwarded-for").iter().next_back();
        let seen = forwarded
            .and_then(|value| value.to_str().ok())
            .and_then(|list| list.rsplit(',').next())
            .and_then(|last| last.trim().parse::<IpAddr>().ok())
            .or_else(|| parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|socket| socket.0.ip()));
        Ok(Self(Some(seen.unwrap_or(IpAddr::from([0, 0, 0, 0])).to_canonical())))
    }
}

/// An account can be made: the setting allows it, or there is none yet. Never in public mode (ADR 0005, 5).
fn may_register(app: &crate::App) -> Result<bool, Fail> {
    if app.public_host.is_some() {
        return Ok(false);
    }
    let none: bool = app.store.connect()?.query_row("SELECT COUNT(*) = 0 FROM users", [], |r| r.get(0))?;
    Ok(app.allow_registration || none)
}

fn closed(app: &crate::App) -> Fail {
    let message = format!("New accounts are closed on {}. Sign in with an existing account.", app.place());
    Fail::Api(StatusCode::FORBIDDEN, "REGISTRATION_CLOSED", message)
}

/// For the sign-in screen, which offers a new account only when one can be made.
pub(crate) async fn registration(State(app): State<Shared>) -> Reply {
    let mut answer = json!({ "open": may_register(&app)? });
    // The page words itself for a server, and shows the notice of the demo.
    if app.public_host.is_some() {
        answer["public"] = true.into();
    }
    Ok(Json(answer).into_response())
}

#[derive(Deserialize)]
pub(crate) struct Credentials {
    email: Option<String>,
    password: Option<String>,
}

/// A plain address: what the reference's `MailAddress` accepts without a display name or quoting.
fn is_email(text: &str) -> bool {
    let atom = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && !part.ends_with('.')
            && !part.chars().any(|c| c.is_whitespace() || c.is_control() || "()<>[]:;@\\,\"".contains(c))
    };
    text.split_once('@').is_some_and(|(local, domain)| atom(local) && atom(domain))
}

/// The address as it is stored, for every way of making an account.
pub(crate) fn checked_email(text: Option<String>) -> Result<String, Fail> {
    let email = text.unwrap_or_default().trim().to_string();
    if is_email(&email) { Ok(email) } else { Err(Fail::invalid("Enter a valid email address.")) }
}

/// The length rule for a password a person chooses.
pub(crate) fn checked_password(text: Option<String>) -> Result<String, Fail> {
    let password = text.unwrap_or_default();
    if (10..=200).contains(&password.encode_utf16().count()) {
        Ok(password)
    } else {
        Err(Fail::invalid("Password needs at least 10 characters."))
    }
}

pub(crate) fn email_taken() -> Fail {
    Fail::conflict("EMAIL_TAKEN", "That email is already registered.")
}

/// Counts one try of a password of the account with this stored address, or says to wait.
fn count_try(app: &crate::App, stored: &str, Client(from): &Client) -> Result<(), Fail> {
    let (email, now) = (stored.to_ascii_lowercase(), (app.clock)());
    let may = match *from {
        Some(address) => app.attempts.take_from(&email, address, now),
        None => app.attempts.take(&email, now),
    };
    if may { Ok(()) } else { Err(too_many()) }
}

/// `count_try` for an email without an account.
fn count_unknown_try(app: &crate::App, email: &str, Client(from): &Client) -> Result<(), Fail> {
    let (email, now) = (email.to_ascii_lowercase(), (app.clock)());
    let may = match *from {
        Some(address) => app.attempts.take_unknown_from(&email, address, now),
        None => app.attempts.take_unknown(&email, now),
    };
    if may { Ok(()) } else { Err(too_many()) }
}

fn too_many() -> Fail {
    let message = "Too many failed sign-ins for this email. Try again in 15 minutes.";
    Fail::Api(StatusCode::TOO_MANY_REQUESTS, "TOO_MANY", message.into())
}

fn bad_login(message: &str) -> Fail {
    Fail::Api(StatusCode::UNAUTHORIZED, "BAD_LOGIN", message.into())
}

/// `verify_password` off the request threads.
async fn password_is(app: &crate::App, hash: String, password: String) -> Result<bool, Fail> {
    off_thread(&app.hashing, move || verify_password(&hash, &password)).await
}

/// `hash_password` off the request threads.
pub(crate) async fn hashed(app: &crate::App, password: String) -> Result<String, Fail> {
    off_thread(&app.hashing, move || hash_password(&password)).await
}

/// A new cookie and key: the answer to a sign-in and to a change of password.
fn signed_in(app: &crate::App, user: i64, email: &str, session: i64) -> Response {
    let (cookie, key) = app.cookies.issue(user, email, session, now_seconds());
    ([(SET_COOKIE, cookie)], Json(json!({ "email": email, "key": key }))).into_response()
}

pub(crate) async fn register(State(app): State<Shared>, Body(body): Body<Credentials>) -> Reply {
    let email = checked_email(body.email)?;
    let password = checked_password(body.password)?;
    if !may_register(&app)? {
        return Err(closed(&app));
    }
    let hash = hashed(&app, password).await?;
    // The rule is in the statement too: of two first accounts at the same time, only one is made.
    let added = app.store.connect()?.execute(
        "INSERT OR IGNORE INTO users(email, password_hash, created_at)
         SELECT ?1, ?2, ?3 WHERE ?4 OR NOT EXISTS (SELECT 1 FROM users)",
        (&email, hash, Store::now(), app.allow_registration),
    )?;
    if added != 1 {
        return Err(if may_register(&app)? { email_taken() } else { closed(&app) });
    }
    Ok(StatusCode::CREATED.into_response())
}

pub(crate) async fn login(State(app): State<Shared>, client: Client, Body(body): Body<Credentials>) -> Reply {
    let email = body.email.unwrap_or_default().trim().to_string();
    let found: Option<(i64, String, String, i64, bool)> = app
        .store
        .connect()?
        .query_row("SELECT id, email, password_hash, session, disabled FROM users WHERE email=?1", [&email], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .optional()?;
    // The count is by the account's own address, so that every way of writing it that finds it shares one. An email
    // without an account is counted the same way and costs a password check too, so that neither the answer nor its
    // time says which of the two it is.
    match &found {
        Some((_, stored, ..)) => count_try(&app, stored, &client)?,
        None => count_unknown_try(&app, &email, &client)?,
    }
    let password = body.password.unwrap_or_default();
    let hash = found.as_ref().map_or_else(|| app.nobodys_hash.clone(), |(_, _, hash, ..)| hash.clone());
    let right = password_is(&app, hash, password).await?;
    match found {
        Some((id, stored, _, session, disabled)) if right => {
            app.attempts.succeeded(&stored.to_ascii_lowercase(), client.0);
            // Said only after a right password, so that it says nothing to anyone else (S8).
            if disabled {
                return Err(Fail::Api(StatusCode::FORBIDDEN, "ACCOUNT_OFF", "This account is turned off.".into()));
            }
            Ok(signed_in(&app, id, &stored, session))
        }
        _ => Err(bad_login("Email or password is wrong.")),
    }
}

#[derive(Deserialize)]
pub(crate) struct Change {
    current: Option<String>,
    next: Option<String>,
}

/// My password. A wrong current one counts as a failed sign-in (S12); a change ends every other sign-in (S13).
pub(crate) async fn password(State(app): State<Shared>, User(identity): User, client: Client, Body(body): Body<Change>) -> Reply {
    let next = checked_password(body.next)?;
    let (stored, hash): (String, String) =
        app.store
            .connect()?
            .query_row("SELECT email, password_hash FROM users WHERE id=?1", [identity.user], |r| Ok((r.get(0)?, r.get(1)?)))?;
    count_try(&app, &stored, &client)?;
    if !password_is(&app, hash, body.current.unwrap_or_default()).await? {
        return Err(bad_login("The current password is wrong."));
    }
    app.attempts.succeeded(&stored.to_ascii_lowercase(), client.0);
    let next = hashed(&app, next).await?;
    // Only if the sign-in still holds: a turn-off or reset made meanwhile is not undone.
    let changed = app.store.connect()?.execute(
        "UPDATE users SET password_hash=?1, session = session + 1 WHERE id=?2 AND session=?3",
        (next, identity.user, identity.session),
    )?;
    if changed != 1 {
        return Err(Fail::unauthorized());
    }
    tracing::info!(by = identity.user, account = identity.user, "Password changed.");
    Ok(signed_in(&app, identity.user, &identity.email, identity.session + 1))
}

/// Ends every sign-in of the account: a kept copy of the cookie stops working too (ADR 0004, N3).
pub(crate) async fn logout(State(app): State<Shared>, signed_in: Option<Extension<Identity>>) -> Reply {
    if let Some(Extension(identity)) = signed_in {
        app.store.connect()?.execute("UPDATE users SET session = session + 1 WHERE id=?1", [identity.user])?;
    }
    Ok((StatusCode::NO_CONTENT, [(SET_COOKIE, app.cookies.expired())]).into_response())
}

pub(crate) async fn me(State(app): State<Shared>, User(identity): User) -> Reply {
    Ok(Json(json!({ "email": identity.email, "isOwner": is_owner(&app, identity.user)? })).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r3204_l3_at_most_1000_emails_are_tracked_and_none_is_dropped_inside_its_window() {
        let (attempts, start) = (Attempts::default(), Instant::now());
        for n in 0..TRACKED {
            assert!(attempts.take(&format!("{n}@example.com"), start + Duration::from_millis(n as u64)));
        }
        assert!(!attempts.take("new@example.com", start + Duration::from_secs(60)), "no room");
        assert!(attempts.take("0@example.com", start + Duration::from_secs(60)), "a tracked one goes on");
        assert_eq!(attempts.known.lock().unwrap().len(), TRACKED);
        // The one that was tried again stays; the others have aged out.
        assert!(attempts.take("new@example.com", start + Duration::from_secs(15 * 60 + 1)));
        assert_eq!(attempts.known.lock().unwrap().len(), 2);
    }

    #[test]
    fn a2_the_table_of_unknown_emails_is_bounded_and_never_refuses_a_new_one() {
        let (attempts, start) = (Attempts::default(), Instant::now());
        for n in 0..=TRACKED {
            assert!(attempts.take_unknown(&format!("{n}@example.com"), start + Duration::from_millis(n as u64)));
        }
        assert!(attempts.take_unknown(&"x".repeat(10_000), start + Duration::from_secs(60)));
        let all = attempts.unknown.lock().unwrap();
        assert_eq!(all.len(), TRACKED);
        assert!(!all.contains_key("0@example.com"), "the one tried longest ago went first");
        assert!(all.keys().all(|email| email.len() <= KEPT));
        assert!(attempts.known.lock().unwrap().is_empty(), "no room is taken from the accounts");
    }
}
