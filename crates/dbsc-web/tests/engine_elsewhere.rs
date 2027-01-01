//! An engine on another host (ADR 0005, 4), and what public mode says and limits about the model.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use dbsc_web::{Parts, public_router};
use serde_json::{Value, json};
use tower::ServiceExt;

const HOST: &str = "dbchat.example.com";
const OWNER: &str = "owner@example.com";
const PASSWORD: &str = "MARKER-owner-password";
const ADDS: &str = "The person who runs the server adds models.";
const DEMO_AWAY: &str = "The AI model of this demo is not available right now. Your saved questions still work. Try again later.";
const LIGHT: &str = "qwen25coder-15b";
const STANDARD: &str = "qwen35-2b";

fn model<'a>(status: &'a Value, id: &str) -> &'a Value {
    status["models"].as_array().unwrap().iter().find(|m| m["id"] == id).unwrap()
}

fn remote() -> TestApp {
    let app = TestApp::new();
    app.model.state.lock().unwrap().remote = true;
    app
}

#[tokio::test]
async fn a_remote_engine_takes_no_download_and_no_stop() {
    let app = remote();
    app.model.uninstall();
    let owner = app.signed_in(OWNER).await;
    for method in ["POST", "DELETE"] {
        for id in [LIGHT, STANDARD] {
            let reply = owner.send(method, &format!("/api/ai/models/{id}/download"), None, Vec::new()).await;
            assert_eq!(reply.status, 422, "{method} {id}");
            assert_eq!(reply.json()["error"], json!({ "code": "CANNOT_DOWNLOAD", "message": ADDS }), "{method} {id}");
        }
    }
    assert!(app.model.state.lock().unwrap().downloads.is_empty());
    let status = owner.get("/api/ai").await.ok();
    assert_eq!(status["engine"]["remote"], true);
    assert_eq!(model(&status, LIGHT)["state"], "not_installed");
    assert_eq!(model(&status, LIGHT)["message"], ADDS);
}

#[tokio::test]
async fn a_remote_engine_offers_only_the_light_model_whatever_the_memory_here_is() {
    for memory in [2.0, 64.0] {
        let app = remote();
        app.machine.0.lock().unwrap().memory_gb = memory;
        let owner = app.signed_in(OWNER).await;
        let status = owner.get("/api/ai").await.ok();
        assert_eq!(model(&status, LIGHT)["state"], "ready", "{memory}");
        assert_eq!(model(&status, STANDARD)["state"], "not_offered", "{memory}");
        assert_eq!(status["selected"], LIGHT);
        let reply = owner.put("/api/ai/selected", &json!({ "modelId": STANDARD })).await;
        assert_eq!(reply.status, 422, "{memory}");
        // The engine is the app's own: an installed model is still loaded.
        assert_eq!(owner.send("POST", "/api/ai/load", None, Vec::new()).await.status, 202);
    }
}

#[tokio::test]
async fn an_engine_on_this_computer_is_not_called_remote() {
    let app = TestApp::new();
    let owner = app.signed_in(OWNER).await;
    let status = owner.get("/api/ai").await.ok();
    assert!(status["engine"].get("remote").is_none(), "{status}");
    assert_eq!(status["engine"]["message"], "");
}

/// The public app, with a clock the test moves.
struct Demo {
    app: TestApp,
    router: Router,
    ahead: Arc<AtomicU64>,
}

impl Demo {
    fn new() -> Self {
        let app = TestApp::new();
        app.db.state.lock().unwrap().allow_sql = true;
        assert_eq!(dbsc_web::seed_owner(&app.store, Some(OWNER.into()), Some(PASSWORD.into())), Ok(true));
        let ahead = Arc::new(AtomicU64::new(0));
        let (start, seconds) = (Instant::now(), ahead.clone());
        let parts = Parts {
            store: app.store.clone(),
            master_key: Some(app.master_key.clone()),
            limits: Default::default(),
            databases: vec![app.db.clone()],
            engine: app.model.clone(),
            machine: app.machine.clone(),
            cloud: app.cloud.clone(),
            cloud_models: cloud_models(),
            cloud_daily_limit: 100,
            allow_registration: false,
            offer_views: false,
            clock: Arc::new(move || start + Duration::from_secs(seconds.load(SeqCst))),
            data_dir: app.data.path().into(),
            port: 5080,
        };
        let router = public_router(parts, HOST).unwrap();
        Self { app, router, ahead }
    }

    async fn sign_in(&self, email: &str, password: &str) -> Account {
        let account = Account { router: self.router.clone(), cookie: String::new(), key: String::new() };
        let body = json!({ "email": email, "password": password });
        let (status, cookie, body) = account.send("POST", "/api/auth/login", body).await;
        assert_eq!(status, 200, "{body}");
        let cookie = cookie.unwrap().split(';').next().unwrap().to_string();
        Account { cookie, key: body["key"].as_str().unwrap().into(), ..account }
    }

    async fn owner(&self) -> Account {
        self.sign_in(OWNER, PASSWORD).await
    }
}

struct Account {
    router: Router,
    cookie: String,
    key: String,
}

impl Account {
    async fn send(&self, method: &str, path: &str, body: Value) -> (StatusCode, Option<String>, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("host", HOST)
            .header("x-requested-with", "dbsc")
            .header("content-type", "application/json")
            .header("cookie", &self.cookie)
            .header("x-dbsc-key", &self.key);
        let body = if body.is_null() { Body::empty() } else { Body::from(body.to_string()) };
        let response = self.router.clone().oneshot(request.body(body).unwrap()).await.unwrap();
        let status = response.status();
        let cookie = response.headers().get("set-cookie").map(|value| value.to_str().unwrap().to_string());
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, cookie, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    async fn call(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let (status, _, body) = self.send(method, path, body).await;
        (status, body)
    }

    /// A connected workspace with its schema read.
    async fn connected(&self) -> i64 {
        let (status, made) = self.call("POST", "/api/workspaces", json!({ "name": "Shop" })).await;
        assert!(status.is_success(), "{made}");
        let id = made["id"].as_i64().unwrap();
        let (status, body) = self.call("PUT", &format!("/api/workspaces/{id}/connection"), connection()).await;
        assert!(status.is_success(), "{body}");
        let (status, body) = self.call("POST", &format!("/api/workspaces/{id}/introspect"), Value::Null).await;
        assert!(status.is_success(), "{body}");
        id
    }

    async fn ask(&self, workspace: i64, question: &str) -> (StatusCode, Value) {
        self.call("POST", &format!("/api/workspaces/{workspace}/ask"), json!({ "question": question })).await
    }
}

#[tokio::test]
async fn a_visitor_is_never_told_to_start_anything() {
    let demo = Demo::new();
    let owner = demo.owner().await;
    let id = owner.connected().await;
    let refused = |code: &str| json!({ "error": { "code": code, "message": DEMO_AWAY } });
    // Not reached.
    demo.app.model.state.lock().unwrap().running = false;
    assert_eq!(owner.ask(id, "how many").await.1, refused("ENGINE_NOT_RUNNING"));
    assert_eq!(owner.call("POST", "/api/ai/load", Value::Null).await.1, refused("ENGINE_NOT_RUNNING"));
    assert_eq!(owner.call("GET", "/api/ai", Value::Null).await.1["engine"]["message"], DEMO_AWAY);
    // Reached, with no model.
    demo.app.model.state.lock().unwrap().running = true;
    demo.app.model.uninstall();
    assert_eq!(owner.ask(id, "how many").await.1, refused("NO_MODEL"));
    assert_eq!(owner.call("GET", "/api/ai", Value::Null).await.1["engine"]["message"], DEMO_AWAY);
}

#[tokio::test]
async fn a_visitor_gets_no_advice_about_the_machine_when_the_model_fails() {
    let demo = Demo::new();
    let owner = demo.owner().await;
    let (status, made) = owner.call("POST", "/api/admin/accounts", json!({ "email": "v@example.com" })).await;
    assert!(status.is_success(), "{made}");
    let visitor = demo.sign_in("v@example.com", made["password"].as_str().unwrap()).await;
    let id = visitor.connected_as(&owner).await;
    demo.app.model.state.lock().unwrap().fail = Some("Not enough memory. Close other programs or choose the Light model.".into());
    let (status, body) = visitor.ask(id, "how many").await;
    assert_eq!(status, 502);
    assert_eq!(body["error"]["message"], DEMO_AWAY);
}

impl Account {
    /// Another account's workspace reaches the database the owner saved.
    async fn connected_as(&self, owner: &Account) -> i64 {
        owner.connected().await;
        self.connected().await
    }
}

#[tokio::test]
async fn an_account_asks_the_model_30_new_questions_an_hour() {
    let demo = Demo::new();
    let owner = demo.owner().await;
    let id = owner.connected().await;
    demo.app.model.push(sql_reply("SELECT 1"));
    let (status, first) = owner.ask(id, "how many are saved").await;
    assert_eq!(status, 200, "{first}");
    let save = json!({ "messageId": first["messageId"], "sql": "SELECT 1" });
    let (status, body) = owner.call("POST", &format!("/api/workspaces/{id}/examples"), save).await;
    assert!(status.is_success(), "{body}");
    for n in 2..=30 {
        demo.app.model.push(sql_reply("SELECT 1"));
        assert_eq!(owner.ask(id, &format!("question {n}")).await.0, 200, "{n}");
    }
    let (status, body) = owner.ask(id, "one more").await;
    assert_eq!(status, 429);
    assert_eq!(
        body["error"],
        json!({ "code": "TOO_MANY", "message":
            "This demo takes 30 new questions an hour from one account. Saved questions still work. Try again later." })
    );
    assert_eq!(demo.app.model.calls(), 30);
    let (status, saved) = owner.ask(id, "how many are saved").await;
    assert_eq!((status.as_u16(), saved["model"].as_str()), (200, Some("saved")), "{saved}");

    demo.ahead.store(3600, SeqCst);
    demo.app.model.push(sql_reply("SELECT 1"));
    assert_eq!(owner.ask(id, "an hour later").await.0, 200);
}

#[tokio::test]
async fn one_computer_has_no_limit_on_questions() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().allow_sql = true;
    let (client, id) = app.connected(OWNER).await;
    for n in 0..31 {
        app.model.push(sql_reply("SELECT 1"));
        client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": format!("question {n}") })).await.ok();
    }
}

/// Options no small server can run: each is above what public mode allows.
fn heavy() -> Value {
    json!({ "contextTokens": 32768, "maxOutputTokens": 32768, "keepAlive": "24h", "think": false, "gpuLayers": null,
            "threads": 256, "modelTimeoutSeconds": 3600, "maxRepairs": 0 })
}

fn bounded() -> Value {
    json!({ "contextTokens": 8192, "maxOutputTokens": 2048, "keepAlive": "30m", "think": false, "gpuLayers": null,
            "threads": 2, "modelTimeoutSeconds": 120, "maxRepairs": 0 })
}

#[tokio::test]
async fn public_mode_saves_no_ai_option_above_its_bounds() {
    let demo = Demo::new();
    let owner = demo.owner().await;
    for (name, value, said) in [
        ("contextTokens", json!(8193), "context size"),
        ("maxOutputTokens", json!(2049), "longest answer"),
        ("keepAlive", json!("31m"), "model loaded"),
        ("keepAlive", json!("1h"), "model loaded"),
        ("keepAlive", json!("1801s"), "model loaded"),
        ("threads", json!(3), "Threads"),
        ("modelTimeoutSeconds", json!(121), "time limit"),
    ] {
        let mut options = bounded();
        options[name] = value.clone();
        let (status, body) = owner.call("PUT", "/api/ai/options", options).await;
        assert_eq!((status.as_u16(), body["error"]["code"].as_str()), (400, Some("INVALID")), "{name} {value}: {body}");
        assert!(body["error"]["message"].as_str().unwrap().contains(said), "{body}");
    }
    for keep in ["30m", "1800s", "0"] {
        let mut options = bounded();
        options["keepAlive"] = keep.into();
        assert_eq!(owner.call("PUT", "/api/ai/options", options).await.0, 200, "{keep}");
    }
}

#[tokio::test]
async fn public_mode_uses_no_stored_ai_option_above_its_bounds() {
    let demo = Demo::new();
    // Saved on one computer, before the app became public.
    let local = demo.app.client();
    local.post("/api/auth/login", &json!({ "email": OWNER, "password": PASSWORD })).await.ok();
    let id = demo.owner().await.connected().await;
    local.put("/api/ai/options", &heavy()).await.ok();
    let owner = demo.owner().await;
    demo.app.model.push(sql_reply("SELECT 1"));
    assert_eq!(owner.ask(id, "how many").await.0, 200);
    let used = demo.app.model.request(0).options;
    assert_eq!(serde_json::to_value(used).unwrap(), bounded());
    let shown = owner.call("GET", "/api/ai/options", Value::Null).await.1;
    assert_eq!(shown["options"], bounded());
    assert_eq!(shown["defaults"]["modelTimeoutSeconds"], 120);
}

#[tokio::test]
async fn one_computer_keeps_the_ai_options_as_saved() {
    let app = TestApp::new();
    let client = app.signed_in(OWNER).await;
    client.put("/api/ai/options", &heavy()).await.ok();
    assert_eq!(client.get("/api/ai/options").await.ok()["options"], heavy());
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(100)).await;
}

#[tokio::test]
async fn public_mode_does_not_load_a_model_that_is_loaded() {
    let demo = Demo::new();
    let owner = demo.owner().await;
    let tag = dbsc_ai::catalog::models()[0].ollama.tag.clone();
    demo.app.model.state.lock().unwrap().loaded = Some(tag.clone());
    assert_eq!(owner.call("POST", "/api/ai/load", Value::Null).await.0, 202);
    settle().await;
    assert!(demo.app.model.state.lock().unwrap().loads.is_empty());
    demo.app.model.state.lock().unwrap().loaded = None;
    assert_eq!(owner.call("POST", "/api/ai/load", Value::Null).await.0, 202);
    settle().await;
    assert_eq!(demo.app.model.state.lock().unwrap().loads, std::slice::from_ref(&tag));

    // One computer: as before.
    let app = TestApp::new();
    app.model.state.lock().unwrap().loaded = Some(tag.clone());
    let client = app.signed_in(OWNER).await;
    assert_eq!(client.send("POST", "/api/ai/load", None, Vec::new()).await.status, 202);
    settle().await;
    assert_eq!(app.model.state.lock().unwrap().loads, [tag]);
}

#[tokio::test]
async fn public_mode_tells_a_visitor_nothing_about_the_machine_or_the_engine_version() {
    let demo = Demo::new();
    let owner = demo.owner().await;
    let (status, made) = owner.call("POST", "/api/admin/accounts", json!({ "email": "v@example.com" })).await;
    assert!(status.is_success(), "{made}");
    let visitor = demo.sign_in("v@example.com", made["password"].as_str().unwrap()).await;
    let seen = visitor.call("GET", "/api/ai", Value::Null).await.1;
    assert_eq!((&seen["engine"]["version"], &seen["machine"]), (&Value::Null, &Value::Null), "{seen}");
    assert_eq!(seen["engine"]["state"], "running");
    assert!(seen["models"].is_array());
    let seen = owner.call("GET", "/api/ai", Value::Null).await.1;
    assert_eq!(seen["engine"]["version"], "0.0-fake");
    assert_eq!(seen["machine"]["cores"], 8);
}
