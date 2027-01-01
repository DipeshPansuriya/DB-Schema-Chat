//! Errors in the API's shape, the web protections, and the extractors every handler uses.

use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, FromRequestParts, RawPathParams, Request, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, COOKIE, HOST, LOCATION, REFERRER_POLICY, SET_COOKIE, STRICT_TRANSPORT_SECURITY,
    X_CONTENT_TYPE_OPTIONS,
};
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use dbsc_core::{LlmError, TargetDbError, rusqlite};
use futures_util::FutureExt;
use futures_util::future::{Either, select};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::Shared;
use crate::secrets::Identity;

/// Why a request did not get its answer.
pub(crate) enum Fail {
    Api(StatusCode, &'static str, String),
    /// A status with an empty body.
    Status(StatusCode),
    /// Anything unexpected. The text names the kind only: it is logged and may not hold data.
    Internal(&'static str),
}

impl Fail {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Api(StatusCode::BAD_REQUEST, "INVALID", message.into())
    }

    pub fn not_found() -> Self {
        Self::Api(StatusCode::NOT_FOUND, "NOT_FOUND", "Not found.".into())
    }

    pub fn unprocessable(code: &'static str, message: impl Into<String>) -> Self {
        Self::Api(StatusCode::UNPROCESSABLE_ENTITY, code, message.into())
    }

    pub fn conflict(code: &'static str, message: &str) -> Self {
        Self::Api(StatusCode::CONFLICT, code, message.into())
    }

    fn forbidden(place: &str) -> Self {
        let message = format!("Only the first account on {place} can do this.");
        Self::Api(StatusCode::FORBIDDEN, "FORBIDDEN", message)
    }

    fn bad_request() -> Self {
        Self::Api(StatusCode::BAD_REQUEST, "BAD_REQUEST", "The request is not valid.".into())
    }

    pub fn unauthorized() -> Self {
        Self::Api(StatusCode::UNAUTHORIZED, "UNAUTHORIZED", "Sign in first.".into())
    }
}

pub(crate) type Reply = Result<Response, Fail>;

impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        match self {
            Self::Api(status, code, message) => {
                (status, Json(json!({ "error": { "code": code, "message": message } }))).into_response()
            }
            Self::Status(status) => status.into_response(),
            Self::Internal(kind) => {
                tracing::error!("Request failed: {kind}");
                Self::Api(StatusCode::INTERNAL_SERVER_ERROR, "ERROR", "Something went wrong.".into()).into_response()
            }
        }
    }
}

impl From<rusqlite::Error> for Fail {
    fn from(_: rusqlite::Error) -> Self {
        Self::Internal("the app's own store")
    }
}

impl From<serde_json::Error> for Fail {
    fn from(_: serde_json::Error) -> Self {
        Self::Internal("stored JSON")
    }
}

impl From<TargetDbError> for Fail {
    fn from(e: TargetDbError) -> Self {
        Self::Api(StatusCode::BAD_GATEWAY, "DB_UNREACHABLE", e.message)
    }
}

impl From<LlmError> for Fail {
    fn from(e: LlmError) -> Self {
        let (status, code) = match e {
            LlmError::EngineNotRunning => (StatusCode::BAD_GATEWAY, "ENGINE_NOT_RUNNING"),
            LlmError::NoModel => (StatusCode::UNPROCESSABLE_ENTITY, "NO_MODEL"),
            LlmError::Failed(_) | LlmError::BadReply(_) => (StatusCode::BAD_GATEWAY, "MODEL_ERROR"),
        };
        Self::Api(status, code, e.to_string())
    }
}

pub(crate) async fn ready() -> Response {
    Json(json!({ "status": "ready" })).into_response()
}

pub(crate) fn now_seconds() -> i64 {
    chrono::Utc::now().timestamp()
}

/// The name a request asks for.
enum Name {
    /// The one name that is served, which blocks DNS rebinding: `127.0.0.1` with our port, in public mode `PublicHost`.
    Ours,
    /// `127.0.0.1` with our port in public mode: only the health route, for the check of the container.
    HealthOnly,
    /// `localhost` with our port: sent on to the address. Another program can hold that name's IPv6 address on the
    /// same port, so no cookie and no answer of the API goes out under it.
    Localhost,
    Other,
}

fn name(request: &Request, port: u16, public_host: Option<&str>) -> Name {
    let host = match request.headers().get(HOST) {
        Some(value) => value.to_str().unwrap_or_default(),
        None => request.uri().authority().map_or("", |authority| authority.as_str()),
    };
    if let Some(public) = public_host {
        // A browser leaves out the port 443. No forwarded host is read: the proxy passes `Host` on as it is.
        let ours = host.strip_suffix(":443").unwrap_or(host).eq_ignore_ascii_case(public);
        return match ours {
            true => Name::Ours,
            false if host == format!("127.0.0.1:{port}") => Name::HealthOnly,
            false => Name::Other,
        };
    }
    // A browser leaves out the port 80.
    let (host, at) = match host.rsplit_once(':') {
        Some((host, at)) => (host, at.parse().ok()),
        None => (host, Some(80)),
    };
    match (at == Some(port), host) {
        (true, "127.0.0.1") => Name::Ours,
        (true, host) if host.eq_ignore_ascii_case("localhost") => Name::Localhost,
        _ => Name::Other,
    }
}

fn is_api(request: &Request) -> bool {
    let path = request.uri().path().to_ascii_lowercase();
    path == "/api" || path.starts_with("/api/")
}

/// A page of another site cannot send a custom header without asking first, and nothing here says yes.
fn csrf_header_missing(request: &Request) -> bool {
    let safe = matches!(*request.method(), Method::GET | Method::HEAD);
    let mut values = request.headers().get_all("x-requested-with").iter();
    is_api(request) && !safe && !(values.next().is_some_and(|v| v == "dbsc") && values.next().is_none())
}

fn identity(app: &Shared, request: &Request) -> Option<Identity> {
    let cookie = app.cookies.name();
    let value = request
        .headers()
        .get_all(COOKIE)
        .iter()
        .filter_map(|header| header.to_str().ok())
        .flat_map(|header| header.split(';'))
        .find_map(|pair| pair.trim().split_once('=').filter(|(name, _)| *name == cookie))?
        .1;
    // The cookie alone is not a sign-in: our page sends its key too (N4). The key comes in a header, never in a URL.
    let identity = app.cookies.read(value, now_seconds())?;
    if !identity.has_key(request.headers().get("x-dbsc-key")?.as_bytes()) {
        return None;
    }
    // Only while the account has not signed out since. A store that cannot say counts as signed out.
    let session: i64 = app
        .store
        .connect()
        .and_then(|db| db.query_row("SELECT session FROM users WHERE id=?1", [identity.user], |r| r.get(0)))
        .ok()?;
    (session == identity.session).then_some(identity)
}

/// CSRF header, sign-in cookie and key, the renewal of the cookie and a last-resort panic catch.
async fn served(app: &Shared, mut request: Request, next: Next) -> Response {
    if csrf_header_missing(&request) {
        return Fail::Api(StatusCode::BAD_REQUEST, "CSRF", "Missing request header.".into()).into_response();
    }
    let signed_in = identity(app, &request);
    if let Some(identity) = &signed_in {
        request.extensions_mut().insert(identity.clone());
    }
    let mut response =
        AssertUnwindSafe(next.run(request)).catch_unwind().await.unwrap_or_else(|_| Fail::Internal("panic").into_response());
    let renewal = signed_in.and_then(|identity| app.cookies.renewal(&identity, now_seconds()));
    if let Some(cookie) = renewal.and_then(|c| HeaderValue::try_from(c).ok())
        && !response.headers().contains_key(SET_COOKIE)
    {
        response.headers_mut().insert(SET_COOKIE, cookie);
    }
    response
}

/// Runs `work`, which only computes, off the threads that serve requests, in one of `places`: the others wait their
/// turn. The place goes with the work, which goes on when its request is dropped.
pub(crate) async fn off_thread<T: Send + 'static>(
    places: &Arc<Semaphore>,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Fail> {
    in_place(place(places).await?, work).await
}

/// Waits for one of `places`. Apart from `in_place` for work whose data is loaded only once it has its place, so that
/// nothing is held while it waits.
pub(crate) async fn place(places: &Arc<Semaphore>) -> Result<OwnedSemaphorePermit, Fail> {
    places.clone().acquire_owned().await.map_err(|_| Fail::Internal("no place for work"))
}

pub(crate) async fn in_place<T: Send + 'static>(
    place: OwnedSemaphorePermit,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Fail> {
    tokio::task::spawn_blocking(move || {
        let _place = place;
        work()
    })
    .await
    .map_err(|_| Fail::Internal("work off the request threads"))
}

/// The host check in front of `served`, and the security headers on every answer.
pub(crate) async fn protect(State(app): State<Shared>, request: Request, next: Next) -> Response {
    let api = is_api(&request);
    let mut response = match name(&request, app.port, app.public_host.as_deref()) {
        Name::Ours => served(&app, request, next).await,
        Name::HealthOnly
            if matches!(*request.method(), Method::GET | Method::HEAD) && request.uri().path() == "/health/ready" =>
        {
            next.run(request).await
        }
        Name::Localhost if request.method() == Method::GET && !api => {
            let path = request.uri().path_and_query().map_or("/", |path| path.as_str());
            (StatusCode::TEMPORARY_REDIRECT, [(LOCATION, format!("http://127.0.0.1:{}{path}", app.port))]).into_response()
        }
        _ => (StatusCode::BAD_REQUEST, "Bad Request - Invalid Hostname").into_response(),
    };
    let headers = response.headers_mut();
    let policy = match app.public_host {
        Some(_) => "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
        None => "default-src 'self'; frame-ancestors 'none'",
    };
    headers.insert(CONTENT_SECURITY_POLICY, HeaderValue::from_static(policy));
    headers.insert(REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    // Only in public mode, where TLS ends in front of the app.
    if app.public_host.is_some() {
        headers.insert(STRICT_TRANSPORT_SECURITY, HeaderValue::from_static("max-age=31536000"));
    }
    // What the API answers, a new password among it, is not kept by the browser.
    if api {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    response
}

/// The one check that a sign-in still holds, long after its request arrived: the account is on and its session number
/// is the one of the request. Asked once a request body is read (`read_body`), before SQL is sent (`Target::run`), before
/// the model is asked and after it has answered. 401 otherwise.
pub(crate) fn still_signed_in(app: &crate::App, user: i64, session: i64) -> Result<(), Fail> {
    let holds: bool = app.store.connect()?.query_row(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id=?1 AND session=?2 AND disabled=0)",
        (user, session),
        |r| r.get(0),
    )?;
    if holds { Ok(()) } else { Err(Fail::unauthorized()) }
}

/// The signed-in user; 401 without one.
pub(crate) struct User(pub Identity);

impl FromRequestParts<Shared> for User {
    type Rejection = Fail;

    async fn from_request_parts(parts: &mut Parts, _: &Shared) -> Result<Self, Fail> {
        parts.extensions.get::<Identity>().cloned().map(Self).ok_or_else(Fail::unauthorized)
    }
}

/// The first account (the lowest user id), which alone changes what is shared by every user (ADR 0004, N1).
pub(crate) fn is_owner(app: &crate::App, user: i64) -> Result<bool, Fail> {
    let first: Option<i64> = app.store.connect()?.query_row("SELECT MIN(id) FROM users", [], |r| r.get(0))?;
    Ok(first == Some(user))
}

/// The signed-in owner; 401 without a sign-in, 403 for every other account. Holds its user id, for the log.
pub(crate) struct Owner(pub i64);

impl FromRequestParts<Shared> for Owner {
    type Rejection = Fail;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, Fail> {
        let User(identity) = User::from_request_parts(parts, app).await?;
        if is_owner(app, identity.user)? { Ok(Self(identity.user)) } else { Err(Fail::forbidden(app.place())) }
    }
}

/// A `{wid}` of the signed-in user; anything else is 404, so that other people's ids say nothing.
pub(crate) struct Owned {
    pub user: i64,
    pub wid: i64,
    /// Of the sign-in the request came with.
    pub session: i64,
}

impl FromRequestParts<Shared> for Owned {
    type Rejection = Fail;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, Fail> {
        let wid = path_id(parts, "wid").await?;
        let User(identity) = User::from_request_parts(parts, app).await?;
        let owned: i64 = app.store.connect()?.query_row(
            "SELECT COUNT(*) FROM workspaces WHERE id=?1 AND user_id=?2",
            (wid, identity.user),
            |r| r.get(0),
        )?;
        if owned == 1 { Ok(Self { user: identity.user, wid, session: identity.session }) } else { Err(Fail::not_found()) }
    }
}

/// A numeric part of the path; 404 when it is not a number.
pub(crate) async fn path_id(parts: &mut Parts, name: &str) -> Result<i64, Fail> {
    let params = RawPathParams::from_request_parts(parts, &()).await.map_err(|_| Fail::not_found())?;
    params.iter().find(|(n, _)| *n == name).and_then(|(_, v)| v.parse().ok()).ok_or_else(Fail::not_found)
}

/// A JSON body that has not arrived by then is given up, so that a request cannot wait out what happens to its
/// sign-in. Uploads have their own, longer limit (sources.rs).
const BODY_READ_SECONDS: u64 = 20;
/// How often the clock is looked at while a body is read.
const CLOCK_LOOK: Duration = Duration::from_millis(100);

/// Ends when `seconds` have passed on the app's clock.
async fn read_time_over(app: &crate::App, seconds: u64) {
    let started = (app.clock)();
    while (app.clock)().duration_since(started) < Duration::from_secs(seconds) {
        tokio::time::sleep(CLOCK_LOOK).await;
    }
}

/// Reads a request body; every handler with one does it here. `None` when it did not arrive within `seconds`.
///
/// `sign_in` is the user and session number the request came with. They were checked when it arrived, and the caller can
/// have held the body back since, so they are checked again once it is read: before anything is stored or a connection is
/// opened.
pub(crate) async fn read_body<T>(
    app: &crate::App,
    sign_in: Option<(i64, i64)>,
    seconds: u64,
    read: impl Future<Output = T>,
) -> Result<Option<T>, Fail> {
    let read = std::pin::pin!(read);
    let late = std::pin::pin!(read_time_over(app, seconds));
    let Either::Left((read, _)) = select(read, late).await else { return Ok(None) };
    if let Some((user, session)) = sign_in {
        still_signed_in(app, user, session)?;
    }
    Ok(Some(read))
}

/// A JSON object as the request body.
pub(crate) struct Body<T>(pub T);

impl<T: DeserializeOwned> FromRequest<Shared> for Body<T> {
    type Rejection = Fail;

    async fn from_request(request: Request, app: &Shared) -> Result<Self, Fail> {
        let sign_in = request.extensions().get::<Identity>().map(|identity| (identity.user, identity.session));
        let read = Json::<Value>::from_request(request, app);
        let Some(read) = read_body(app, sign_in, BODY_READ_SECONDS, read).await? else {
            let message = "The request did not arrive in time. Try again.";
            return Err(Fail::Api(StatusCode::REQUEST_TIMEOUT, "REQUEST_TIMEOUT", message.into()));
        };
        let Json(value) = read.map_err(|e: JsonRejection| match e.status() {
            status @ (StatusCode::UNSUPPORTED_MEDIA_TYPE | StatusCode::PAYLOAD_TOO_LARGE) => Fail::Status(status),
            _ => Fail::bad_request(),
        })?;
        parse(value).map(Self)
    }
}

pub(crate) fn parse<T: DeserializeOwned>(value: Value) -> Result<T, Fail> {
    if !value.is_object() {
        return Err(Fail::bad_request());
    }
    serde_json::from_value(value).map_err(|_| Fail::bad_request())
}

pub(crate) fn bad_request() -> Fail {
    Fail::bad_request()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[tokio::test]
    async fn work_off_the_request_threads_takes_only_its_places() {
        let places = Arc::new(Semaphore::new(2));
        let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let jobs = (0..8).map(|_| {
            let (now, most, places) = (now.clone(), most.clone(), places.clone());
            tokio::spawn(async move {
                let work = move || {
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(20));
                    now.fetch_sub(1, Ordering::SeqCst);
                };
                assert!(off_thread(&places, work).await.is_ok());
            })
        });
        for job in jobs.collect::<Vec<_>>() {
            job.await.unwrap();
        }
        assert_eq!(most.load(Ordering::SeqCst), 2);
    }
}
