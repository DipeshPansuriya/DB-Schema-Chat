//! Lane E: HTTP, sign-in, secrets, `.env`, endpoints, ask flow. The database and the guard reach this crate only
//! through `dbsc_core::TargetDatabase`, so its tests use fakes.

mod admin;
mod ai;
mod ask;
mod auth;
mod caps;
mod cloud;
mod connection;
mod env;
mod examples;
mod history;
mod http;
mod schema_file;
mod secrets;
mod sources;
mod views;
mod workspaces;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::header::CONTENT_TYPE;
use axum::routing::{delete, get, post, put};
use dbsc_ai::{AiService, AiSettings};
use dbsc_core::{CloudEngine, CloudModelEntry, GuardLimits, LocalEngine, Machine, Store, TargetDatabase};
use tokio::sync::Semaphore;

pub use admin::{give_new_password, seed_owner};
pub use env::{Network, Settings, find_project_root};

/// The front end, built into the binary.
pub const INDEX_HTML: &str = include_str!("../../../web/index.html");
// One script from several files, joined in this order. tests/ui_assets.rs holds that none is left out.
pub const APP_JS: &str = concat!(
    include_str!("../../../web/core.js"),
    include_str!("../../../web/popup.js"),
    include_str!("../../../web/cloud.js"),
    include_str!("../../../web/shell.js"),
    include_str!("../../../web/workspaces.js"),
    include_str!("../../../web/schema.js"),
    include_str!("../../../web/review.js"),
    include_str!("../../../web/models.js"),
    include_str!("../../../web/superset.js"),
    include_str!("../../../web/settings.js"),
    include_str!("../../../web/answer.js"),
    include_str!("../../../web/names.js"),
    include_str!("../../../web/chat.js"),
    include_str!("../../../web/saved.js"),
    include_str!("../../../web/admin.js"),
    include_str!("../../../web/starters.js"),
    include_str!("../../../web/clarify.js"),
    include_str!("../../../web/chats.js"),
    include_str!("../../../web/results.js"),
    include_str!("../../../web/guide.js"),
    include_str!("../../../web/explain.js"),
    include_str!("../../../web/feedback.js"),
    include_str!("../../../web/map.js"),
    include_str!("../../../web/tablemap.js"),
    include_str!("../../../web/diagram.js"),
    include_str!("../../../web/answermap.js"),
    include_str!("../../../web/example.js"),
    include_str!("../../../web/main.js"),
);
pub const APP_CSS: &str = concat!(
    include_str!("../../../web/app.css"),
    include_str!("../../../web/shell.css"),
    include_str!("../../../web/results.css"),
    include_str!("../../../web/chat.css"),
    include_str!("../../../web/guide.css"),
    include_str!("../../../web/tables.css"),
    include_str!("../../../web/pages.css"),
    include_str!("../../../web/map.css"),
    include_str!("../../../web/answermap.css"),
);
pub const THEME_JS: &str = include_str!("../../../web/theme.js");
pub const FAVICON_SVG: &str = include_str!("../../../web/favicon.svg");

pub const DEFAULT_PORT: u16 = 5080;

// Request bodies are limited per route, before they are parsed: a parsed body takes many times its size in memory.
/// Sign-in routes, which need no sign-in: room for an address and two passwords of 200 characters, escaped.
const AUTH_BODY_BYTES: usize = 8 * 1024;
/// Every other JSON route: the longest SQL a setting allows (100,000 characters), escaped, is well inside.
const JSON_BODY_BYTES: usize = 1024 * 1024;
/// An upload of 10 MB with its multipart frame. Also the schema knowledge on one computer, which has no size of its own.
const UPLOAD_BODY_BYTES: usize = 11 * 1024 * 1024;

/// Password hashes worked out at the same time: each takes a processor for a moment, and a small server has less than
/// one. Two leave room for every other request.
const HASHES_AT_ONCE: usize = 2;
/// Lists of saved questions checked at the same time: up to 100 statements go through the guard for one.
const CHECKS_AT_ONCE: usize = 2;

/// What time it is, for the sign-in limit; tests pass their own.
pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// Everything the HTTP layer works with; tests pass fakes.
pub struct Parts {
    pub store: Store,
    /// Base64 of the 32-byte `APP_MASTER_KEY`.
    pub master_key: Option<String>,
    pub limits: GuardLimits,
    pub databases: Vec<Arc<dyn TargetDatabase>>,
    pub engine: Arc<dyn LocalEngine>,
    pub machine: Arc<dyn Machine>,
    /// OpenRouter and Ollama Cloud (ADR 0002).
    pub cloud: Arc<dyn CloudEngine>,
    /// The built-in cloud list; tests pass their own.
    pub cloud_models: Vec<CloudModelEntry>,
    /// `CloudDailyLimit`: cloud model calls per day for the whole installation. 0 blocks all.
    pub cloud_daily_limit: u32,
    /// `AllowRegistration`: accounts after the first one (ADR 0004, M2).
    pub allow_registration: bool,
    /// Offers views to a model without `sendViews`. For tests of the view path only: the app passes `false`, and no
    /// setting reads into it.
    pub offer_views: bool,
    pub clock: Clock,
    /// Where the store is, to show the installer.
    pub data_dir: PathBuf,
    /// The port it listens on: without public mode only `127.0.0.1` with this port is served.
    pub port: u16,
}

/// What the handlers share.
struct App {
    store: Store,
    secrets: secrets::SecretBox,
    cookies: secrets::Cookies,
    limits: GuardLimits,
    databases: Vec<Arc<dyn TargetDatabase>>,
    engine: Arc<dyn LocalEngine>,
    ai: AiService,
    ai_settings: Arc<AiSettings>,
    cloud: cloud::Providers,
    cloud_models: Vec<CloudModelEntry>,
    cloud_daily_limit: u32,
    busy: ask::Busy,
    asked: caps::Asked,
    uploads: sources::Uploads,
    attempts: auth::Attempts,
    /// The places of `http::off_thread` for password hashes and for the checks of saved questions.
    hashing: Arc<Semaphore>,
    checking: Arc<Semaphore>,
    lists: examples::Lists,
    /// Checked for a sign-in with an email that has no account: a password nobody has.
    nobodys_hash: String,
    allow_registration: bool,
    offer_views: bool,
    clock: Clock,
    data_dir: PathBuf,
    port: u16,
    /// The host name of public mode (ADR 0005, 3); `None` on a person's own computer.
    public_host: Option<String>,
}

impl App {
    /// What a person is told the app runs on.
    fn place(&self) -> &'static str {
        if self.public_host.is_some() { "this server" } else { "this computer" }
    }

    /// What is said when no model can answer and the person asking cannot start or add one. `None` where they can.
    fn model_away(&self) -> Option<&'static str> {
        if self.public_host.is_some() {
            Some("The AI model of this demo is not available right now. Your saved questions still work. Try again later.")
        } else if self.ai.remote() {
            Some("The AI model is not available right now. Your saved questions still work. Try again later.")
        } else {
            None
        }
    }
}

type Shared = Arc<App>;

/// The whole app. `Err` is a reason not to start (for example an unusable master key).
pub fn router(parts: Parts) -> Result<Router, String> {
    build(parts, None)
}

/// The app in public mode, served under `public_host` behind a TLS proxy (ADR 0005, 3). It registers nobody: the owner
/// is made with `seed_owner` first.
pub fn public_router(parts: Parts, public_host: &str) -> Result<Router, String> {
    if parts.allow_registration {
        return Err("AllowRegistration must not be true when PublicHost is set.".into());
    }
    build(parts, Some(public_host.to_string()))
}

fn build(parts: Parts, public_host: Option<String>) -> Result<Router, String> {
    let (secrets, mut cookies) = secrets::keys(parts.master_key.as_deref())?;
    cookies.public = public_host.is_some();
    // The app still starts when this fails: the lines stay as they are.
    if history::end_old(&parts.store).is_err() {
        tracing::error!("Old running lines of the log could not be ended.");
    }
    let ai_settings = Arc::new(AiSettings::new(parts.store.clone()).for_public(public_host.is_some()));
    let auth_body = DefaultBodyLimit::max(AUTH_BODY_BYTES);
    // A server has little memory, and its sample schema is small.
    let knowledge_body = DefaultBodyLimit::max(if public_host.is_some() { JSON_BODY_BYTES } else { UPLOAD_BODY_BYTES });
    let (upload_bytes, uploads) = match public_host {
        Some(_) => (caps::UPLOAD_BODY_BYTES, caps::UPLOADS),
        None => (UPLOAD_BODY_BYTES, sources::UPLOADS),
    };
    let upload_body = DefaultBodyLimit::max(upload_bytes);
    let app = Arc::new(App {
        store: parts.store,
        secrets,
        cookies,
        limits: parts.limits,
        databases: parts.databases,
        ai: AiService::new(parts.engine.clone(), ai_settings.clone(), parts.machine),
        engine: parts.engine,
        ai_settings,
        cloud: cloud::Providers::new(parts.cloud),
        cloud_models: parts.cloud_models,
        cloud_daily_limit: parts.cloud_daily_limit,
        busy: ask::Busy::default(),
        asked: Default::default(),
        uploads: sources::Uploads::new(uploads),
        attempts: auth::Attempts::default(),
        hashing: Arc::new(Semaphore::new(HASHES_AT_ONCE)),
        checking: Arc::new(Semaphore::new(CHECKS_AT_ONCE)),
        lists: Default::default(),
        nobodys_hash: secrets::hash_password(&secrets::new_password()),
        allow_registration: parts.allow_registration,
        offer_views: parts.offer_views,
        clock: parts.clock,
        data_dir: parts.data_dir,
        port: parts.port,
        public_host,
    });

    let mut router = Router::new()
        .route("/api/health/ready", get(http::ready))
        // For the check of a container and of the hosting; no sign-in, no data.
        .route("/health/ready", get(http::ready))
        .route("/api/auth/register", post(auth::register).layer(auth_body))
        .route("/api/auth/registration", get(auth::registration))
        .route("/api/auth/login", post(auth::login).layer(auth_body))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/password", post(auth::password).layer(auth_body))
        .route("/api/admin/accounts", get(admin::accounts).post(admin::add))
        .route("/api/admin/accounts/{uid}", put(admin::set_disabled))
        .route("/api/admin/accounts/{uid}/password", post(admin::reset))
        .route("/api/admin/server", get(admin::server))
        .route("/api/admin/workspaces/{wid}/prepared", put(admin::prepared))
        .route("/api/workspaces", get(workspaces::list).post(workspaces::create))
        .route("/api/workspaces/sample", post(workspaces::create_sample))
        .route("/api/workspaces/{wid}", get(workspaces::read).delete(workspaces::remove))
        .route("/api/workspaces/{wid}/settings", put(workspaces::save_settings))
        .route("/api/workspaces/{wid}/connection", put(connection::save).get(connection::read).delete(connection::remove))
        .route("/api/workspaces/{wid}/schema", put(schema_file::replace).layer(upload_body))
        .route("/api/workspaces/{wid}/introspect", post(connection::introspect))
        .route("/api/workspaces/{wid}/knowledge", get(sources::knowledge).put(sources::save_knowledge).layer(knowledge_body))
        .route("/api/workspaces/{wid}/views/{name}", put(views::save_view).delete(views::delete_view))
        .route("/api/workspaces/{wid}/examples", post(examples::save).get(examples::list))
        .route("/api/workspaces/{wid}/examples/{id}", delete(examples::delete))
        .route("/api/workspaces/{wid}/sources", post(sources::upload).get(sources::list).layer(upload_body))
        .route("/api/workspaces/{wid}/ask", post(ask::ask))
        .route("/api/workspaces/{wid}/run", post(ask::run_edited))
        .route("/api/workspaces/{wid}/progress", get(ask::progress))
        .route("/api/workspaces/{wid}/conversations", get(history::conversations))
        .route("/api/workspaces/{wid}/conversations/{cid}", get(history::conversation).put(history::change))
        .route("/api/workspaces/{wid}/conversations/{cid}/messages/{mid}/rating", put(history::rate))
        .route("/api/workspaces/{wid}/audit", get(history::audit))
        .route("/api/deleted-workspaces", get(history::deleted))
        .route("/api/deleted-workspaces/{wid}/audit", get(history::deleted_audit))
        .route("/api/ai", get(ai::status))
        .route("/api/ai/cloud", put(cloud::switch))
        .route("/api/ai/cloud/keys/{provider}", put(cloud::save_key).delete(cloud::remove_key))
        .route("/api/ai/selected", put(ai::select))
        .route("/api/ai/models/{id}/download", post(ai::download).delete(ai::stop))
        .route("/api/ai/load", post(ai::load))
        .route("/api/ai/options", get(ai::options).put(ai::save_options));
    for (path, kind, body) in [
        ("/", "text/html", INDEX_HTML),
        ("/index.html", "text/html", INDEX_HTML),
        ("/app.js", "text/javascript", APP_JS),
        ("/app.css", "text/css", APP_CSS),
        ("/theme.js", "text/javascript", THEME_JS),
        ("/favicon.svg", "image/svg+xml", FAVICON_SVG),
    ] {
        router = router.route(path, get(move || async move { ([(CONTENT_TYPE, kind)], body) }));
    }
    Ok(router
        .layer(DefaultBodyLimit::max(JSON_BODY_BYTES))
        .layer(axum::middleware::from_fn_with_state(app.clone(), http::protect))
        .with_state(app))
}

/// Listens on `address`, until Ctrl+C. `Settings::network` decides which addresses may be given.
pub async fn serve(router: Router, address: SocketAddr) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(address).await?;
    // Not a graceful shutdown: a question may run for minutes, and Ctrl+C must end it.
    // With the address of each connection, which counts failed sign-ins in public mode.
    let service = router.into_make_service_with_connect_info::<SocketAddr>();
    let server = std::pin::pin!(std::future::IntoFuture::into_future(axum::serve(listener, service)));
    let stop = std::pin::pin!(tokio::signal::ctrl_c());
    match futures_util::future::select(server, stop).await {
        futures_util::future::Either::Left((ended, _)) => ended,
        futures_util::future::Either::Right((stopped, _)) => stopped,
    }
}
