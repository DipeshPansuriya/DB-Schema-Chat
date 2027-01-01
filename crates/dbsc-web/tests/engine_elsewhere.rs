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
