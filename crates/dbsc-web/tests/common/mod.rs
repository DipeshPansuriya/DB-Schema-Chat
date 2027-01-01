//! The HTTP-level harness: the real router with a fake database, engine and computer.
#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use dbsc_core::*;
use dbsc_web::{Parts, router};
use serde_json::{Value, json};
use tokio::sync::{Semaphore, oneshot};
use tower::ServiceExt;

pub struct DbState {
    /// The text the guard prints; what it was given when `None`.
    pub printed: Option<&'static str>,
    pub rights: Vec<String>,
    pub row_functions: Vec<String>,
    pub unreachable: bool,
    pub allow_sql: bool,
    pub case_sensitive: Option<bool>,
    pub executed: Vec<String>,
    pub errors: VecDeque<TargetDbError>,
    pub last_allowed: Option<AllowedObjects>,
    pub verdicts: VecDeque<Rejection>,
    /// With `allow_sql`, SQL holding this is refused all the same.
    pub refused_word: Option<&'static str>,
    /// The tables the guard reports for what it allows.
    pub read: Vec<ReadTable>,
    pub secrets: Vec<ConnectionSecret>,
    /// Set to make the next `execute` wait until it is dropped.
    pub hang: bool,
    /// Set to make the next `execute` wait until the test adds a permit.
    pub gate: Option<Arc<Semaphore>>,
    /// While set, a statement goes on, holding its run place, until the test adds a permit for it, also when its call
    /// is dropped: a server that has not stopped yet.
    pub server: Option<Arc<Semaphore>>,
    /// What `introspect` finds, instead of the one table `ord_hdr`.
    pub schema: Option<KnowledgeModel>,
    /// The columns of a result, instead of the one column `n`.
    pub columns: Option<Vec<QueryColumn>>,
    /// The limits of each run.
    pub limits: Vec<QueryLimits>,
}

pub struct FakeDb {
    pub state: Mutex<DbState>,
    /// While set, every check of `guard` waits, on the thread that runs it.
    pub hold_checks: AtomicBool,
    /// How many checks have begun.
    pub checks: AtomicU64,
    pub dropped: Arc<AtomicBool>,
}

impl Default for FakeDb {
    fn default() -> Self {
        Self {
            state: Mutex::new(DbState {
                rights: Vec::new(),
                row_functions: Vec::new(),
                unreachable: false,
                allow_sql: false,
                case_sensitive: None,
                executed: Vec::new(),
                errors: VecDeque::new(),
                last_allowed: None,
                verdicts: VecDeque::new(),
                refused_word: None,
                read: Vec::new(),
                secrets: Vec::new(),
                hang: false,
                gate: None,
                server: None,
                schema: None,
                columns: None,
                printed: None,
                limits: Vec::new(),
            }),
            dropped: Arc::default(),
            hold_checks: AtomicBool::new(false),
            checks: AtomicU64::new(0),
        }
    }
}

impl FakeDb {
    /// Holds the next run until a permit is added to the returned gate.
    pub fn hold(&self) -> Arc<Semaphore> {
        let gate = Arc::new(Semaphore::new(0));
        self.state.lock().unwrap().gate = Some(gate.clone());
        gate
    }

    /// Waits until the database has been sent `n` statements.
    pub async fn until_executed(&self, n: usize) {
        for _ in 0..200 {
            if self.state.lock().unwrap().executed.len() >= n {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("only {:?} ran", self.state.lock().unwrap().executed);
    }
}

/// Sets its flag when dropped: how a test sees that a future was cancelled.
struct OnDrop(Arc<AtomicBool>);

impl Drop for OnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

pub fn db_error(message: &str, detail: Option<&str>, code: &str, retryable: bool) -> TargetDbError {
    TargetDbError { message: message.into(), detail: detail.map(Into::into), code: code.into(), retryable }
}

impl TargetDatabase for FakeDb {
    fn kind(&self) -> DbKind {
        DbKind::Postgres
    }

    fn check_read_only<'a>(&'a self, secret: &'a ConnectionSecret) -> BoxFuture<'a, Result<PrivilegeReport, TargetDbError>> {
        Box::pin(async move {
            let mut s = self.state.lock().unwrap();
            s.secrets.push(secret.clone());
            if s.unreachable {
                return Err(db_error("Could not reach the database.", None, "", false));
            }
            Ok(PrivilegeReport {
                write_rights: s.rights.clone(),
                row_functions: s.row_functions.clone(),
                case_sensitive: s.case_sensitive,
            })
        })
    }

    fn introspect<'a>(&'a self, _: &'a ConnectionSecret) -> BoxFuture<'a, Result<KnowledgeModel, TargetDbError>> {
        Box::pin(async {
            if let Some(found) = self.state.lock().unwrap().schema.clone() {
                return Ok(found);
            }
            Ok(KnowledgeModel {
                dialect: "postgres".into(),
                tables: vec![TableInfo {
                    schema: "public".into(),
                    name: "ord_hdr".into(),
                    columns: vec![ColumnInfo {
                        name: "o_id".into(),
                        type_name: "integer".into(),
                        pk: true,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            })
        })
    }

    fn guard(&self, sql: &str, allowed: &AllowedObjects) -> GuardResult {
        self.checks.fetch_add(1, Ordering::SeqCst);
        // Never for good: a test that fails while it holds the checks must still end.
        let since = Instant::now();
        while self.hold_checks.load(Ordering::SeqCst) && since.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let mut s = self.state.lock().unwrap();
        s.last_allowed = Some(allowed.clone());
        if let Some(rejection) = s.verdicts.pop_front() {
            return Err(rejection);
        }
        if s.allow_sql && !s.refused_word.is_some_and(|word| sql.contains(word)) {
            Ok(SafeSql::from_guard(s.printed.unwrap_or(sql).into(), s.read.clone()))
        } else {
            Err(Rejection::new("The SQL checker is not installed yet."))
        }
    }

    fn execute<'a>(
        &'a self,
        _: &'a ConnectionSecret,
        sql: &'a SafeSql,
        limits: QueryLimits,
        place: RunPlace,
    ) -> BoxFuture<'a, Result<QueryResult, TargetDbError>> {
        Box::pin(async move {
            let (hang, gate, server) = {
                let mut s = self.state.lock().unwrap();
                let report = PrivilegeReport {
                    write_rights: s.rights.clone(),
                    row_functions: s.row_functions.clone(),
                    case_sensitive: s.case_sensitive,
                };
                if let Some(reason) = report.refusal() {
                    return Err(db_error(&reason, None, "", false));
                }
                s.executed.push(sql.as_str().into());
                s.limits.push(limits);
                if let Some(error) = s.errors.pop_front() {
                    return Err(error);
                }
                (std::mem::take(&mut s.hang), s.gate.take(), s.server.clone())
            };
            // As the real adapters: the statement's own task keeps the place; without one, the call does.
            let _place = match server {
                Some(server) => {
                    let (answer, answered) = oneshot::channel();
                    tokio::spawn(async move {
                        let _place = place;
                        server.acquire().await.unwrap().forget();
                        answer.send(()).ok();
                    });
                    answered.await.ok();
                    None
                }
                None => Some(place),
            };
            if hang {
                let _guard = OnDrop(self.dropped.clone());
                std::future::pending::<()>().await;
            }
            if let Some(gate) = gate {
                gate.acquire().await.unwrap().forget();
            }
            let columns = self.state.lock().unwrap().columns.clone();
            Ok(QueryResult {
                columns: columns.unwrap_or_else(|| vec![QueryColumn { name: "n".into(), type_name: "integer".into() }]),
                rows: vec![vec![Some("SECRET-ROW-VALUE".into())]],
                truncated: false,
                ms: 3,
            })
        })
    }
}

/// The next answer of the fake model, written in the form of the profile of the model that is asked.
#[derive(Clone)]
pub enum Canned {
    Sql(String),
    Cannot(String),
    /// Exactly this text, whatever the profile.
    Raw(String),
    /// The inner answer, ended by the length limit.
    Cut(Box<Canned>),
}

impl Canned {
    /// The text and whether the engine says it was cut off.
    fn render(self, profile: ReplyProfile) -> (String, bool) {
        let form = |sql: String, cannot: String| match profile {
            ReplyProfile::Json => json!({ "sql": sql, "cannot": cannot }).to_string(),
            ReplyProfile::SqlBlock if cannot.is_empty() => format!("```sql\n{sql}\n```"),
            ReplyProfile::SqlBlock => format!("CANNOT: {cannot}"),
        };
        match self {
            Self::Sql(sql) => (form(sql, String::new()), false),
            Self::Cannot(why) => (form(String::new(), why), false),
            Self::Raw(text) => (text, false),
            Self::Cut(inner) => (inner.render(profile).0, true),
        }
    }
}

impl From<&str> for Canned {
    fn from(text: &str) -> Self {
        Self::Raw(text.into())
    }
}

impl From<String> for Canned {
    fn from(text: String) -> Self {
        Self::Raw(text)
    }
}

pub struct ModelState {
    pub replies: VecDeque<Canned>,
    pub requests: Vec<LlmRequest>,
    /// The `format` of each request.
    pub formats: Vec<Option<Value>>,
    pub models: Vec<String>,
    pub fail: Option<String>,
    /// Set to make the engine fail when asked how it is.
    pub status_fails: Option<String>,
    pub usage: Option<LlmUsage>,
    /// Set to make the next call wait until it is dropped, after reporting some progress.
    pub hang: bool,
    pub hanging: bool,
    /// Set to make every call wait until the test adds a permit for it.
    pub holds: Option<Arc<Semaphore>>,
    pub running: bool,
    /// The engine is on another host, run by someone else.
    pub remote: bool,
    pub installed: Vec<InstalledModel>,
    pub downloads: Vec<String>,
    pub loads: Vec<String>,
    /// The model the engine says it holds.
    pub loaded: Option<String>,
    /// With a gate, a download stops at 50% and again while verifying until the gate is released.
    pub gate: Option<Arc<Semaphore>>,
    pub download_fails: Option<String>,
}

pub struct FakeModel {
    pub state: Mutex<ModelState>,
    pub cancelled: Arc<AtomicBool>,
}

fn catalog_installed() -> Vec<InstalledModel> {
    dbsc_ai::catalog::models()
        .iter()
        .map(|m| InstalledModel { tag: m.ollama.tag.clone(), digest: m.ollama.digest.clone() })
        .collect()
}

impl Default for FakeModel {
    fn default() -> Self {
        Self {
            state: Mutex::new(ModelState {
                replies: VecDeque::new(),
                requests: Vec::new(),
                formats: Vec::new(),
                models: Vec::new(),
                fail: None,
                status_fails: None,
                usage: None,
                hang: false,
                hanging: false,
                holds: None,
                running: true,
                remote: false,
                installed: catalog_installed(),
                downloads: Vec::new(),
                loads: Vec::new(),
                loaded: None,
                gate: None,
                download_fails: None,
            }),
            cancelled: Arc::default(),
        }
    }
}

impl FakeModel {
    pub fn uninstall(&self) {
        self.state.lock().unwrap().installed.clear();
    }

    pub fn install(&self, tag: &str, digest: Option<&str>) {
        let mut s = self.state.lock().unwrap();
        if s.installed.len() == dbsc_ai::catalog::models().len() {
            s.installed.clear();
        }
        let digest = digest
            .map(String::from)
            .unwrap_or_else(|| dbsc_ai::catalog::models().iter().find(|m| m.ollama.tag == tag).unwrap().ollama.digest.clone());
        s.installed.push(InstalledModel { tag: tag.into(), digest });
    }

    pub fn push(&self, reply: impl Into<Canned>) {
        self.state.lock().unwrap().replies.push_back(reply.into());
    }

    pub fn request(&self, index: usize) -> LlmRequest {
        self.state.lock().unwrap().requests[index].clone()
    }

    pub fn calls(&self) -> usize {
        self.state.lock().unwrap().requests.len()
    }

    /// Everything the model was sent in one request.
    pub fn sent(&self, index: usize) -> String {
        let r = self.request(index);
        r.system.join("\n") + &r.user
    }

    fn check_running(&self) -> Result<(), LlmError> {
        if self.state.lock().unwrap().running { Ok(()) } else { Err(LlmError::EngineNotRunning) }
    }
}

impl LocalEngine for FakeModel {
    fn id(&self) -> &'static str {
        "ollama"
    }

    fn remote(&self) -> bool {
        self.state.lock().unwrap().remote
    }

    fn status(&self) -> BoxFuture<'_, Result<EngineStatus, LlmError>> {
        Box::pin(async {
            if let Some(reason) = &self.state.lock().unwrap().status_fails {
                return Err(LlmError::Failed(reason.clone()));
            }
            let running = self.state.lock().unwrap().running;
            let loaded_model = self.state.lock().unwrap().loaded.clone();
            Ok(EngineStatus { running, version: running.then(|| "0.0-fake".into()), loaded_model })
        })
    }

    fn installed(&self) -> BoxFuture<'_, Result<Vec<InstalledModel>, LlmError>> {
        Box::pin(async {
            self.check_running()?;
            Ok(self.state.lock().unwrap().installed.clone())
        })
    }

    fn download<'a>(&'a self, model: &'a ModelEntry, progress: DownloadReport) -> BoxFuture<'a, Result<(), LlmError>> {
        Box::pin(async move {
            self.check_running()?;
            let (gate, fails) = {
                let mut s = self.state.lock().unwrap();
                s.downloads.push(model.ollama.tag.clone());
                (s.gate.clone(), s.download_fails.clone())
            };
            if let Some(reason) = fails {
                return Err(LlmError::Failed(reason));
            }
            let total = model.ollama.bytes;
            progress(DownloadProgress { completed: total / 2, total, verifying: false });
            let guard = OnDrop(self.cancelled.clone());
            if let Some(gate) = &gate {
                gate.acquire().await.unwrap().forget();
            }
            progress(DownloadProgress { completed: total, total, verifying: true });
            if let Some(gate) = &gate {
                gate.acquire().await.unwrap().forget();
            }
            std::mem::forget(guard);
            let mut s = self.state.lock().unwrap();
            s.installed.push(InstalledModel { tag: model.ollama.tag.clone(), digest: model.ollama.digest.clone() });
            Ok(())
        })
    }

    fn load<'a>(&'a self, model: &'a ModelEntry) -> BoxFuture<'a, Result<(), LlmError>> {
        Box::pin(async move {
            self.check_running()?;
            self.state.lock().unwrap().loads.push(model.ollama.tag.clone());
            Ok(())
        })
    }

    fn generate<'a>(
        &'a self,
        model: &'a ModelEntry,
        request: &'a LlmRequest,
        schema: Option<&'a Value>,
    ) -> BoxFuture<'a, Result<LlmResult, LlmError>> {
        Box::pin(async move {
            let hang = {
                let mut s = self.state.lock().unwrap();
                s.requests.push(request.clone());
                s.formats.push(schema.cloned());
                s.models.push(model.ollama.tag.clone());
                if let Some(reason) = &s.fail {
                    return Err(LlmError::Failed(reason.clone()));
                }
                std::mem::take(&mut s.hang)
            };
            if hang {
                let _guard = OnDrop(self.cancelled.clone());
                if let Some(report) = &request.progress {
                    report(42);
                }
                self.state.lock().unwrap().hanging = true;
                std::future::pending::<()>().await;
            }
            let holds = self.state.lock().unwrap().holds.clone();
            if let Some(holds) = holds {
                holds.acquire().await.unwrap().forget();
            }
            let mut s = self.state.lock().unwrap();
            let (text, cut_off) = s.replies.pop_front().expect("a reply was queued").render(model.profile);
            Ok(LlmResult { text, model: model.ollama.tag.clone(), usage: s.usage, cut_off })
        })
    }
}

pub fn sql_reply(sql: &str) -> Canned {
    Canned::Sql(sql.into())
}

pub fn cannot_reply(why: &str) -> Canned {
    Canned::Cannot(why.into())
}

/// The profile of the model the tests ask: the default of the built-in list.
pub fn profile() -> ReplyProfile {
    dbsc_ai::catalog::models()[0].profile
}

pub struct FakeMachine(pub Mutex<MachineInfo>);

impl Default for FakeMachine {
    fn default() -> Self {
        Self(Mutex::new(MachineInfo { memory_gb: 16.0, cores: 8, free_disk_bytes: 100_000_000_000 }))
    }
}

impl Machine for FakeMachine {
    fn read(&self) -> MachineInfo {
        *self.0.lock().unwrap()
    }
}

/// The fake of both cloud services: nothing leaves the computer. With no reply queued it answers one plain SELECT.
pub struct CloudState {
    pub replies: VecDeque<Canned>,
    /// Each call to a model: the entry, the key and the request.
    pub calls: Vec<(CloudModelEntry, String, LlmRequest)>,
    pub checks: Vec<(CloudProvider, String)>,
    pub fail: Option<String>,
    pub check_fails: Option<String>,
    pub usage: Option<LlmUsage>,
    /// Set to make the next call wait until it is dropped.
    pub hang: bool,
    /// Set to make every call wait until the test adds a permit for it.
    pub holds: Option<Arc<Semaphore>>,
}

pub struct FakeCloud {
    pub state: Mutex<CloudState>,
}

impl Default for FakeCloud {
    fn default() -> Self {
        Self {
            state: Mutex::new(CloudState {
                replies: VecDeque::new(),
                calls: Vec::new(),
                checks: Vec::new(),
                fail: None,
                check_fails: None,
                usage: None,
                hang: false,
                holds: None,
            }),
        }
    }
}

impl FakeCloud {
    pub fn push(&self, reply: impl Into<Canned>) {
        self.state.lock().unwrap().replies.push_back(reply.into());
    }

    pub fn calls(&self) -> usize {
        self.state.lock().unwrap().calls.len()
    }

    /// Everything a provider was sent in one call.
    pub fn sent(&self, index: usize) -> String {
        let s = self.state.lock().unwrap();
        let request = &s.calls[index].2;
        request.system.join("\n") + &request.user
    }
}

impl CloudEngine for FakeCloud {
    fn check_key<'a>(&'a self, provider: CloudProvider, key: &'a str) -> BoxFuture<'a, Result<(), LlmError>> {
        Box::pin(async move {
            let mut s = self.state.lock().unwrap();
            s.checks.push((provider, key.into()));
            s.check_fails.clone().map_or(Ok(()), |reason| Err(LlmError::Failed(reason)))
        })
    }

    fn generate<'a>(
        &'a self,
        entry: &'a CloudModelEntry,
        key: &'a str,
        request: &'a LlmRequest,
    ) -> BoxFuture<'a, Result<LlmResult, LlmError>> {
        Box::pin(async move {
            let (hang, holds) = {
                let mut s = self.state.lock().unwrap();
                s.calls.push((entry.clone(), key.into(), request.clone()));
                (std::mem::take(&mut s.hang), s.holds.clone())
            };
            if hang {
                std::future::pending::<()>().await;
            }
            if let Some(holds) = holds {
                holds.acquire().await.unwrap().forget();
            }
            let mut s = self.state.lock().unwrap();
            if let Some(reason) = &s.fail {
                return Err(LlmError::Failed(reason.clone()));
            }
            let reply = s.replies.pop_front().unwrap_or_else(|| sql_reply("SELECT COUNT(*) FROM ord_hdr"));
            let (text, cut_off) = reply.render(entry.profile);
            Ok(LlmResult { text, model: entry.model.clone(), usage: s.usage, cut_off })
        })
    }
}

/// One offered model of each provider, and one that is not offered. Made-up names.
pub fn cloud_models() -> Vec<CloudModelEntry> {
    let entry = |provider, model: &str, name: &str, offered| CloudModelEntry {
        provider,
        model: model.into(),
        name: name.into(),
        profile: ReplyProfile::SqlBlock,
        send_tables: SendTables::Wide,
        send_views: false,
        offered,
    };
    vec![
        entry(CloudProvider::OpenRouter, "maker/alpha", "Alpha", true),
        entry(CloudProvider::OllamaCloud, "beta", "Beta", true),
        entry(CloudProvider::OpenRouter, "maker/untested", "Untested", false),
    ]
}

pub struct TestApp {
    pub data: tempfile::TempDir,
    pub db: Arc<FakeDb>,
    pub model: Arc<FakeModel>,
    pub machine: Arc<FakeMachine>,
    pub cloud: Arc<FakeCloud>,
    pub router: Router,
    pub store: Store,
    pub master_key: String,
    /// Seconds the app's clock runs ahead.
    pub ahead: Arc<AtomicU64>,
}

pub fn random_key() -> String {
    let mut key = [0u8; 32];
    aws_lc_rs::rand::fill(&mut key).unwrap();
    STANDARD.encode(key)
}

impl TestApp {
    /// More than one account may register, as most tests need.
    pub fn new() -> Self {
        Self::with_registration(true)
    }

    /// `AllowRegistration` as it is when nothing sets it.
    pub fn closed() -> Self {
        Self::with_registration(false)
    }

    /// Views are offered to the model, which no built-in model asks for: for the tests of the view path.
    pub fn with_views() -> Self {
        Self::build(true, true)
    }

    fn with_registration(allow_registration: bool) -> Self {
        Self::build(allow_registration, false)
    }

    fn build(allow_registration: bool, offer_views: bool) -> Self {
        Self::with_parts(allow_registration, offer_views, |_| {})
    }

    /// `change` replaces any part before the app is built.
    pub fn with_parts(allow_registration: bool, offer_views: bool, change: impl FnOnce(&mut Parts)) -> Self {
        let ahead = Arc::new(AtomicU64::new(0));
        let (start, seconds) = (Instant::now(), ahead.clone());
        let data = tempfile::tempdir().unwrap();
        let store = Store::open(data.path()).unwrap();
        let (db, model, machine) =
            (Arc::new(FakeDb::default()), Arc::new(FakeModel::default()), Arc::new(FakeMachine::default()));
        let cloud = Arc::new(FakeCloud::default());
        let master_key = random_key();
        let mut parts = Parts {
            store: store.clone(),
            master_key: Some(master_key.clone()),
            limits: GuardLimits::default(),
            databases: vec![db.clone()],
            engine: model.clone(),
            machine: machine.clone(),
            cloud: cloud.clone(),
            cloud_models: cloud_models(),
            cloud_daily_limit: 100,
            allow_registration,
            offer_views,
            clock: Arc::new(move || start + Duration::from_secs(seconds.load(Ordering::SeqCst))),
            data_dir: data.path().into(),
            port: 5080,
        };
        change(&mut parts);
        let router = router(parts).unwrap();
        Self { data, db, model, machine, cloud, router, store, master_key, ahead }
    }

    pub fn client(&self) -> Client {
        Client { router: self.router.clone(), cookie: Arc::default(), key: Arc::default(), csrf: true }
    }

    pub async fn signed_in(&self, email: &str) -> Client {
        let client = self.client();
        let body = json!({ "email": email, "password": "correct-horse-battery" });
        assert_eq!(client.post("/api/auth/register", &body).await.status, 201);
        assert_eq!(client.post("/api/auth/login", &body).await.status, 200);
        client
    }

    /// A signed-in user with a connected, introspected workspace (table public.ord_hdr).
    pub async fn connected(&self, email: &str) -> (Client, i64) {
        let client = self.signed_in(email).await;
        let id = client.new_workspace().await;
        client.put(&format!("/api/workspaces/{id}/connection"), &connection()).await.ok();
        client.send("POST", &format!("/api/workspaces/{id}/introspect"), None, Vec::new()).await.ok();
        (client, id)
    }
}

pub fn connection() -> Value {
    json!({ "kind": "postgres", "host": "127.0.0.1", "port": 55432, "database": "shop", "username": "dbsc_ro",
            "password": "MARKER-db-pass", "useTls": false, "trustCert": false })
}

#[derive(Clone)]
pub struct Client {
    router: Router,
    pub cookie: Arc<Mutex<HashMap<String, String>>>,
    /// What the page keeps from the sign-in answer and sends as `X-Dbsc-Key`; empty sends none.
    pub key: Arc<Mutex<String>>,
    pub csrf: bool,
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|e| panic!("{e}: {} {}", self.status, self.text()))
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn code(&self) -> String {
        self.json()["error"]["code"].as_str().unwrap().to_string()
    }

    pub fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", |v| v.to_str().unwrap())
    }

    /// The body of a 2xx reply.
    pub fn ok(&self) -> Value {
        assert!(self.status.is_success(), "{}: {}", self.status, self.text());
        if self.body.is_empty() { Value::Null } else { self.json() }
    }
}

impl Client {
    /// The same browser, on another instance of the app.
    pub fn on(mut self, router: Router) -> Self {
        self.router = router;
        self
    }

    pub async fn raw(&self, mut request: Request<Body>) -> Reply {
        let cookies = self.cookie.lock().unwrap().iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
        if !cookies.is_empty() {
            request.headers_mut().insert("cookie", cookies.parse().unwrap());
        }
        let key = self.key.lock().unwrap().clone();
        if !key.is_empty() {
            request.headers_mut().insert("x-dbsc-key", key.parse().unwrap());
        }
        let login = ["/api/auth/login", "/api/auth/password"].contains(&request.uri().path());
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        for value in parts.headers.get_all("set-cookie") {
            let pair = value.to_str().unwrap().split(';').next().unwrap();
            let (name, v) = pair.split_once('=').unwrap();
            if v.is_empty() {
                self.cookie.lock().unwrap().remove(name);
            } else {
                self.cookie.lock().unwrap().insert(name.into(), v.into());
            }
        }
        let body = axum::body::to_bytes(body, usize::MAX).await.unwrap().to_vec();
        if login && parts.status.is_success() {
            let answer: Value = serde_json::from_slice(&body).unwrap();
            *self.key.lock().unwrap() = answer["key"].as_str().unwrap_or_default().into();
        }
        Reply { status: parts.status, headers: parts.headers, body }
    }

    pub async fn send(&self, method: &str, path: &str, content_type: Option<&str>, body: Vec<u8>) -> Reply {
        let mut request = Request::builder().method(method).uri(path).header("host", "127.0.0.1:5080");
        if self.csrf {
            request = request.header("x-requested-with", "dbsc");
        }
        if let Some(value) = content_type {
            request = request.header("content-type", value);
        }
        self.raw(request.body(Body::from(body)).unwrap()).await
    }

    pub async fn get(&self, path: &str) -> Reply {
        self.send("GET", path, None, Vec::new()).await
    }

    pub async fn post(&self, path: &str, body: &Value) -> Reply {
        self.send("POST", path, Some("application/json"), body.to_string().into_bytes()).await
    }

    pub async fn put(&self, path: &str, body: &Value) -> Reply {
        self.send("PUT", path, Some("application/json"), body.to_string().into_bytes()).await
    }

    pub async fn delete(&self, path: &str) -> Reply {
        self.send("DELETE", path, None, Vec::new()).await
    }

    pub async fn upload(&self, path: &str, field: &str, file_name: &str, content: &[u8]) -> Reply {
        let mut body = format!(
            "--XbX\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{file_name}\"\r\n\
             Content-Type: application/octet-stream\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(content);
        body.extend_from_slice(b"\r\n--XbX--\r\n");
        self.send("POST", path, Some("multipart/form-data; boundary=XbX"), body).await
    }

    pub async fn new_workspace(&self) -> i64 {
        self.post("/api/workspaces", &json!({ "name": "Shop" })).await.ok()["id"].as_i64().unwrap()
    }
}

/// Polls until `done`, for work that goes on after its request.
pub async fn until(client: &Client, path: &str, done: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..200 {
        let value = client.get(path).await.ok();
        if done(&value) {
            return value;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("never happened: {}", client.get(path).await.text());
}

/// A workspace that is gone while the app still works on it, which the delete route now refuses (S15).
pub fn vanish(app: &TestApp, id: i64) {
    let gone = app.store.connect().unwrap().execute("DELETE FROM workspaces WHERE id=?1", [id]).unwrap();
    assert_eq!(gone, 1);
}
