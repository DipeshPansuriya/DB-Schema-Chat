//! What public mode adds for a server that strangers reach (hosted review), beside what the same request does on one
//! computer.

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode};
use common::*;
use dbsc_web::{Parts, public_router};
use serde_json::{Value, json};
use tower::ServiceExt;

const HOST: &str = "dbchat.example.com";
const OWNER: &str = "owner@example.com";
const PASSWORD: &str = "MARKER-owner-password";

/// The public app over a store that has the seeded owner; its clock is `app.ahead`.
fn public() -> (TestApp, Router) {
    let app = TestApp::new();
    assert_eq!(dbsc_web::seed_owner(&app.store, Some(OWNER.into()), Some(PASSWORD.into())), Ok(true));
    let (start, seconds) = (Instant::now(), app.ahead.clone());
    let router = public_router(
        Parts {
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
            clock: Arc::new(move || start + Duration::from_secs(seconds.load(Ordering::SeqCst))),
            data_dir: app.data.path().into(),
            port: 5080,
        },
        HOST,
    )
    .unwrap();
    (app, router)
}

fn request(method: &str, path: &str, more: &[(&str, &str)], body: Vec<u8>) -> Request<Body> {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", HOST)
        .header("x-requested-with", "dbsc")
        .header("content-type", "application/json");
    for (name, value) in more {
        request = request.header(*name, *value);
    }
    request.body(Body::from(body)).unwrap()
}

async fn answered(router: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
    let response = router.clone().oneshot(request).await.unwrap();
    let (status, headers) = (response.status(), response.headers().clone());
    let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, headers, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

/// A sign-in with these `X-Forwarded-For` header lines; its status.
async fn login(router: &Router, forwarded: &[&str], email: &str, password: &str) -> u16 {
    let more: Vec<_> = forwarded.iter().map(|value| ("x-forwarded-for", *value)).collect();
    let body = json!({ "email": email, "password": password }).to_string().into_bytes();
    answered(router, request("POST", "/api/auth/login", &more, body)).await.0.as_u16()
}

// ----- H-2: failed sign-ins are counted per client address -----

#[tokio::test]
async fn failed_sign_ins_from_one_address_do_not_lock_out_another() {
    let (app, router) = public();
    for _ in 0..5 {
        assert_eq!(login(&router, &["203.0.113.7"], OWNER, "wrong-password").await, 401);
    }
    assert_eq!(login(&router, &["203.0.113.7"], OWNER, PASSWORD).await, 429, "the same address waits");
    assert_eq!(login(&router, &["198.51.100.1"], OWNER, PASSWORD).await, 200, "another one does not");
    app.ahead.store(15 * 60 + 1, Ordering::SeqCst);
    assert_eq!(login(&router, &["203.0.113.7"], OWNER, PASSWORD).await, 200);
}

#[tokio::test]
async fn only_the_last_forwarded_address_counts() {
    let (_app, router) = public();
    // Entries before the last one are whatever the client sent.
    for n in 0..5 {
        let value = format!("10.0.0.{n}, 203.0.113.7");
        assert_eq!(login(&router, &[&value], OWNER, "wrong-password").await, 401);
    }
    assert_eq!(login(&router, &["10.9.9.9, 203.0.113.7"], OWNER, PASSWORD).await, 429);
    assert_eq!(login(&router, &["10.9.9.9", "203.0.113.7"], OWNER, PASSWORD).await, 429, "two header lines");
    assert_eq!(login(&router, &["203.0.113.7, 198.51.100.1"], OWNER, PASSWORD).await, 200);
}

#[tokio::test]
async fn without_a_forwarded_header_the_socket_address_counts() {
    let (_app, router) = public();
    let from = |address: &str, password: &str| {
        let body = json!({ "email": OWNER, "password": password }).to_string().into_bytes();
        let mut request = request("POST", "/api/auth/login", &[], body);
        request.extensions_mut().insert(ConnectInfo(address.parse::<std::net::SocketAddr>().unwrap()));
        request
    };
    for port in 1000..1005 {
        assert_eq!(answered(&router, from(&format!("192.0.2.1:{port}"), "wrong-password")).await.0, 401);
    }
    assert_eq!(answered(&router, from("192.0.2.1:9999", PASSWORD)).await.0, 429);
    assert_eq!(answered(&router, from("192.0.2.2:1000", PASSWORD)).await.0, 200);
}

/// Guessing spread over many addresses is still slowed, alike for an email with and without an account.
#[tokio::test]
async fn one_email_takes_at_most_100_failed_sign_ins_from_all_addresses() {
    for email in [OWNER, "nobody@example.com"] {
        let (app, router) = public();
        for n in 0..100 {
            let address = format!("203.0.113.{}", n / 5);
            assert_eq!(login(&router, &[&address], email, "wrong-password").await, 401, "{email} {n}");
        }
        assert_eq!(login(&router, &["198.51.100.1"], email, PASSWORD).await, 429, "{email}");
        app.ahead.store(15 * 60 + 1, Ordering::SeqCst);
        let after = if email == OWNER { 200 } else { 401 };
        assert_eq!(login(&router, &["198.51.100.1"], email, PASSWORD).await, after, "{email}");
    }
}

#[tokio::test]
async fn on_one_computer_the_forwarded_header_is_not_read() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let body = json!({ "email": "a@example.com", "password": "wrong-password" }).to_string();
    for n in 0..6 {
        let request = Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header("host", "127.0.0.1:5080")
            .header("x-requested-with", "dbsc")
            .header("content-type", "application/json")
            .header("x-forwarded-for", format!("203.0.113.{n}"))
            .body(Body::from(body.clone()))
            .unwrap();
        assert_eq!(client.raw(request).await.status, if n < 5 { 401 } else { 429 }, "{n}");
    }
}

// ----- H-3: hashing does not hold the threads that serve requests -----

/// The test runtime has one thread, as a small server has.
#[tokio::test]
async fn the_health_route_answers_while_passwords_are_checked() {
    let (_app, router) = public();
    let order = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut running = Vec::new();
    for n in 0..6 {
        let (router, order) = (router.clone(), order.clone());
        running.push(tokio::spawn(async move {
            let address = format!("203.0.113.{n}");
            assert_eq!(login(&router, &[&address], OWNER, "wrong-password").await, 401);
            order.lock().unwrap().push("sign-in");
        }));
    }
    let (health, seen) = (router.clone(), order.clone());
    running.push(tokio::spawn(async move {
        assert_eq!(answered(&health, request("GET", "/health/ready", &[], Vec::new())).await.0, 200);
        seen.lock().unwrap().push("health");
    }));
    for task in running {
        task.await.unwrap();
    }
    let order = order.lock().unwrap().clone();
    assert_eq!(order.first(), Some(&"health"), "{order:?}");
}

// ----- A signed-in account of the public app -----

struct Account {
    router: Router,
    cookie: String,
    key: String,
}

impl Account {
    async fn sign_in(router: &Router, email: &str, password: &str) -> Self {
        let body = json!({ "email": email, "password": password }).to_string().into_bytes();
        let (status, headers, body) = answered(router, request("POST", "/api/auth/login", &[], body)).await;
        assert_eq!(status, 200, "{body}");
        let cookie = headers["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_string();
        Self { router: router.clone(), cookie, key: body["key"].as_str().unwrap().to_string() }
    }

    async fn owner(router: &Router) -> Self {
        Self::sign_in(router, OWNER, PASSWORD).await
    }

    /// An account the owner makes.
    async fn visitor(router: &Router, email: &str) -> Self {
        let owner = Self::owner(router).await;
        let made = owner.ok("POST", "/api/admin/accounts", json!({ "email": email })).await;
        Self::sign_in(router, email, made["password"].as_str().unwrap()).await
    }

    async fn send(&self, method: &str, path: &str, content_type: &str, body: Vec<u8>) -> (StatusCode, Value) {
        let mut request = request(method, path, &[("cookie", &self.cookie), ("x-dbsc-key", &self.key)], body);
        request.headers_mut().insert("content-type", content_type.parse().unwrap());
        let (status, _, body) = answered(&self.router, request).await;
        (status, body)
    }

    async fn call(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let body = if body.is_null() { Vec::new() } else { body.to_string().into_bytes() };
        self.send(method, path, "application/json", body).await
    }

    async fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        let (status, answer) = self.call(method, path, body).await;
        assert!(status.is_success(), "{method} {path}: {status} {answer}");
        answer
    }

    async fn upload(&self, workspace: i64, name: &str, content: &[u8]) -> (u16, String) {
        let head = format!("--b\r\ncontent-disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\r\n");
        let body = [head.as_bytes(), content, b"\r\n--b--\r\n"].concat();
        let path = format!("/api/workspaces/{workspace}/sources");
        let (status, answer) = self.send("POST", &path, "multipart/form-data; boundary=b", body).await;
        (status.as_u16(), answer["error"]["code"].as_str().unwrap_or_default().to_string())
    }

    async fn workspace(&self) -> i64 {
        self.ok("POST", "/api/workspaces", json!({ "name": "Shop" })).await["id"].as_i64().unwrap()
    }

    /// A workspace with the sample connection and its schema read (table `ord_hdr`).
    async fn connected(&self) -> i64 {
        let id = self.workspace().await;
        self.ok("PUT", &format!("/api/workspaces/{id}/connection"), connection()).await;
        self.ok("POST", &format!("/api/workspaces/{id}/introspect"), Value::Null).await;
        id
    }
}

fn refused(answer: (StatusCode, Value)) -> (u16, String) {
    (answer.0.as_u16(), answer.1["error"]["code"].as_str().unwrap_or_default().to_string())
}

// ----- H-5 and H-6: what one account may keep and send on a server -----

#[tokio::test]
async fn schema_knowledge_has_the_limit_of_other_json_bodies() {
    let (_app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.connected().await;
    let path = format!("/api/workspaces/{id}/knowledge");
    let body = json!({ "version": 1, "doc": { "description": "x".repeat(1024 * 1024) } });
    assert_eq!(owner.call("PUT", &path, body).await.0, 413);
}

#[tokio::test]
async fn an_account_has_at_most_5_workspaces() {
    let (_app, router) = public();
    let visitor = Account::visitor(&router, "v@example.com").await;
    let mut last = 0;
    for _ in 0..5 {
        last = visitor.workspace().await;
    }
    let sixth = visitor.call("POST", "/api/workspaces", json!({ "name": "More" })).await;
    assert_eq!(refused(sixth), (422, "DEMO_LIMIT".into()));
    visitor.ok("DELETE", &format!("/api/workspaces/{last}"), Value::Null).await;
    visitor.workspace().await;
}

#[tokio::test]
async fn pictures_and_pdf_are_refused_and_files_are_smaller() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.connected().await;
    for (name, content) in [("a.png", &b"\x89PNG...."[..]), ("a.JPG", b"\xFF\xD8\xFF."), ("a.jpeg", b"x"), ("a.pdf", b"%PDF-1")] {
        assert_eq!(owner.upload(id, name, content).await, (422, "BAD_FILE".into()), "{name}");
    }
    let spaces = |size: usize| vec![b' '; size];
    assert_eq!(owner.upload(id, "a.txt", &spaces(512 * 1024 + 1)).await, (413, "TOO_LARGE".into()));
    assert_eq!(owner.upload(id, "a.txt", &spaces(2 * 1024 * 1024)).await, (413, "TOO_LARGE".into()), "over the body limit");
    assert_eq!(owner.upload(id, "a.sql", &spaces(128 * 1024 + 1)).await, (422, "BAD_FILE".into()));
    assert_eq!(owner.upload(id, "a.sql", &spaces(128 * 1024)).await.0, 200);
    assert_eq!(owner.upload(id, "a.txt", b"Orders of the shop.").await.0, 200);
    let stored: i64 = app.store.connect().unwrap().query_row("SELECT COUNT(*) FROM sources", [], |r| r.get(0)).unwrap();
    assert_eq!(stored, 2);
}

#[tokio::test]
async fn an_account_keeps_at_most_10_files_and_5_mb() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.connected().await;
    for n in 0..10 {
        assert_eq!(owner.upload(id, &format!("{n}.txt"), b"About orders.").await.0, 200, "{n}");
    }
    assert_eq!(owner.upload(id, "more.txt", b"x").await, (422, "DEMO_LIMIT".into()));
    let db = app.store.connect().unwrap();
    db.execute("DELETE FROM sources", []).unwrap();
    db.execute(
        "INSERT INTO sources(workspace_id, file_name, type, content, report_json, created_at)
         VALUES(?1, 'a', '', zeroblob(5 * 1024 * 1024 - 100), '{}', '')",
        [id],
    )
    .unwrap();
    assert_eq!(owner.upload(id, "more.txt", &[b'x'; 200]).await, (422, "DEMO_LIMIT".into()));
}

#[tokio::test]
async fn an_upload_may_not_make_the_knowledge_too_large_to_save_again() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.connected().await;
    fill_knowledge(&app, &owner, id).await;
    assert_eq!(owner.upload(id, "a.txt", b"More.").await, (422, "BAD_FILE".into()));
}

const KNOWLEDGE_BYTES: usize = 768 * 1024;

fn knowledge_bytes(app: &TestApp, id: i64) -> usize {
    let sql = "SELECT length(CAST(doc_json AS BLOB)) FROM knowledge WHERE workspace_id=?1";
    app.store.connect().unwrap().query_row(sql, [id], |r| r.get::<_, i64>(0)).unwrap() as usize
}

/// The knowledge of the workspace with one meaning of `length` characters; the answer to saving it.
async fn describe(account: &Account, id: i64, length: usize) -> (u16, String) {
    let path = format!("/api/workspaces/{id}/knowledge");
    let mut knowledge = account.ok("GET", &path, Value::Null).await;
    knowledge["doc"]["tables"][0]["columns"][0]["meaning"] = json!("x".repeat(length));
    refused(account.call("PUT", &path, knowledge).await)
}

/// Makes the stored knowledge exactly as large as a server keeps it.
async fn fill_knowledge(app: &TestApp, account: &Account, id: i64) {
    assert_eq!(describe(account, id, 1).await.0, 200);
    let rest = knowledge_bytes(app, id) - 1;
    assert_eq!(describe(account, id, KNOWLEDGE_BYTES - rest).await.0, 200);
    assert_eq!(knowledge_bytes(app, id), KNOWLEDGE_BYTES);
}

#[tokio::test]
async fn schema_knowledge_saved_by_hand_has_the_same_limit_as_after_an_upload() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.connected().await;
    fill_knowledge(&app, &owner, id).await;
    assert_eq!(describe(&owner, id, KNOWLEDGE_BYTES).await, (422, "DEMO_LIMIT".into()));
    assert_eq!(knowledge_bytes(&app, id), KNOWLEDGE_BYTES);
}

#[tokio::test]
async fn a_view_may_not_make_the_knowledge_too_large_and_can_still_be_deleted() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.connected().await;
    app.db.state.lock().unwrap().allow_sql = true;
    let path = format!("/api/workspaces/{id}/views/v_orders");
    let view = |version: Value| json!({ "version": version, "sql": "SELECT o_id FROM ord_hdr", "meaning": "Orders" });
    let knowledge = format!("/api/workspaces/{id}/knowledge");
    let version = owner.ok("GET", &knowledge, Value::Null).await["version"].clone();
    let saved = owner.ok("PUT", &path, view(version)).await;

    fill_knowledge(&app, &owner, id).await;
    let version = owner.ok("GET", &knowledge, Value::Null).await["version"].clone();
    let other = format!("/api/workspaces/{id}/views/v_more");
    assert_eq!(refused(owner.call("PUT", &other, view(version.clone())).await), (422, "DEMO_LIMIT".into()), "{saved}");

    // Also a document that is over the limit already can be made smaller.
    let db = app.store.connect().unwrap();
    db.execute("UPDATE knowledge SET doc_json=json_set(doc_json, '$.description', hex(zeroblob(1000)))", []).unwrap();
    owner.ok("DELETE", &format!("{path}?version={version}"), Value::Null).await;
}

#[tokio::test]
async fn schema_knowledge_counts_in_the_5_mb_of_an_account() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.connected().await;
    let used = knowledge_bytes(&app, id);
    let fill = (5 * 1024 * 1024 - used - 1000) as i64;
    app.store
        .connect()
        .unwrap()
        .execute(
            "INSERT INTO sources(workspace_id, file_name, type, content, report_json, created_at)
             VALUES(?1, 'a', '', zeroblob(?2), '', '')",
            (id, fill),
        )
        .unwrap();
    assert_eq!(describe(&owner, id, 2000).await, (422, "DEMO_LIMIT".into()));
    assert_eq!(describe(&owner, id, 500).await.0, 200);
    assert_eq!(owner.upload(id, "a.txt", &[b'x'; 600]).await, (422, "DEMO_LIMIT".into()));
}

#[tokio::test]
async fn chats_of_an_account_stop_growing_and_its_history_keeps_the_newest_1000_lines() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.connected().await;
    let example = json!({ "question": "How many orders are there?", "sql": "SELECT count(*) FROM ord_hdr" });
    app.db.state.lock().unwrap().allow_sql = true;
    let examples = format!("/api/workspaces/{id}/examples");
    owner.ok("POST", &examples, example.clone()).await;
    let ask = format!("/api/workspaces/{id}/ask");
    let question = json!({ "question": "How many orders are there?" });
    owner.ok("POST", &ask, question.clone()).await;

    let db = app.store.connect().unwrap();
    let many = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000)";
    db.execute(
        &format!(
            "{many} INSERT INTO messages(conversation_id, role, created_at)
             SELECT (SELECT MIN(id) FROM conversations), 'turn', '' FROM n"
        ),
        [],
    )
    .unwrap();
    assert_eq!(refused(owner.call("POST", &ask, question).await), (422, "DEMO_LIMIT".into()));

    let first: i64 = db.query_row("SELECT MIN(id) FROM audit_log", [], |r| r.get(0)).unwrap();
    db.execute(
        &format!("{many} INSERT INTO audit_log(user_id, workspace_id, at, sql, verdict) SELECT 1, ?1, '', '', 'allowed' FROM n"),
        [id],
    )
    .unwrap();
    db.execute("INSERT INTO audit_log(user_id, workspace_id, at, sql, verdict) VALUES(2, 99, '', '', 'allowed')", []).unwrap();
    let sent = app.db.state.lock().unwrap().executed.len();
    owner.ok("POST", &examples, example).await;
    assert_eq!(app.db.state.lock().unwrap().executed.len(), sent + 1, "a full history stops no query");
    let count = |sql: &str| db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(count("SELECT COUNT(*) FROM audit_log WHERE user_id=1"), 1000);
    assert!(count("SELECT MIN(id) FROM audit_log WHERE user_id=1") > first, "the oldest lines went");
    assert_eq!(count("SELECT COUNT(*) FROM audit_log WHERE user_id=2"), 1, "another account keeps its lines");
}

// ----- What is kept of deleted workspaces -----

#[tokio::test]
async fn a_server_keeps_the_name_of_a_deleted_workspace_only_while_it_has_history_lines() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let db = app.store.connect().unwrap();
    let names = || db.query_row("SELECT COUNT(*) FROM deleted_workspaces", [], |r| r.get::<_, i64>(0)).unwrap();
    app.db.state.lock().unwrap().allow_sql = true;
    let example = json!({ "question": "How many orders are there?", "sql": "SELECT count(*) FROM ord_hdr" });

    for _ in 0..3 {
        let empty = owner.workspace().await;
        owner.ok("DELETE", &format!("/api/workspaces/{empty}"), Value::Null).await;
    }
    assert_eq!(names(), 0, "nothing would ever show these");

    let used = owner.connected().await;
    owner.ok("POST", &format!("/api/workspaces/{used}/examples"), example.clone()).await;
    owner.ok("DELETE", &format!("/api/workspaces/{used}"), Value::Null).await;
    assert_eq!(names(), 1);

    let id = owner.connected().await;
    let many = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 999)";
    db.execute(
        &format!("{many} INSERT INTO audit_log(user_id, workspace_id, at, sql, verdict) SELECT 1, ?1, '', '', 'allowed' FROM n"),
        [id],
    )
    .unwrap();
    owner.ok("POST", &format!("/api/workspaces/{id}/examples"), example).await;
    assert_eq!(names(), 0, "its last line is gone");
}

// ----- One upload place for all other accounts -----

#[tokio::test]
async fn a_stalled_upload_frees_the_shared_place_after_60_seconds() {
    let (app, router) = public();
    Account::owner(&router).await.connected().await;
    let first = Account::visitor(&router, "a@example.com").await;
    let second = Account::visitor(&router, "b@example.com").await;
    let (id, other) = (first.connected().await, second.connected().await);

    let read = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = read.clone();
    let body = Body::from_stream(futures_util::stream::poll_fn(move |_| {
        seen.store(true, Ordering::SeqCst);
        std::task::Poll::<Option<Result<Vec<u8>, std::convert::Infallible>>>::Pending
    }));
    let mut stalled = request(
        "POST",
        &format!("/api/workspaces/{id}/sources"),
        &[("cookie", &first.cookie), ("x-dbsc-key", &first.key)],
        Vec::new(),
    );
    stalled.headers_mut().insert("content-type", "multipart/form-data; boundary=b".parse().unwrap());
    *stalled.body_mut() = body;
    let stalled = tokio::spawn({
        let router = router.clone();
        async move { answered(&router, stalled).await }
    });
    while !read.load(Ordering::SeqCst) {
        tokio::task::yield_now().await;
    }

    let head = "--b\r\ncontent-disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\n\r\nMore.\r\n--b--\r\n";
    let path = format!("/api/workspaces/{other}/sources");
    let (status, answer) = second.send("POST", &path, "multipart/form-data; boundary=b", head.into()).await;
    assert_eq!(status, 409);
    assert_eq!(
        answer["error"]["message"],
        "Another file is being read, and this demo reads one at a time. Try again in a minute."
    );

    app.ahead.store(60, Ordering::SeqCst);
    let waited = tokio::time::timeout(Duration::from_secs(10), stalled).await.expect("given up").unwrap();
    assert_eq!(waited.0, 408);
    assert_eq!(second.upload(other, "a.txt", b"More.").await.0, 200);
}

// ----- H-7: the time a statement may take -----

#[tokio::test]
async fn a_statement_gets_at_most_30_seconds_on_a_server() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.connected().await;
    let path = format!("/api/workspaces/{id}/settings");
    let settings = |seconds: i64| json!({ "maxRows": 500, "timeoutSeconds": seconds });
    assert_eq!(refused(owner.call("PUT", &path, settings(31)).await), (400, "INVALID".into()));
    owner.ok("PUT", &path, settings(30)).await;

    // A longer time stored before, for example on one computer, is cut when it is used.
    let stored = r#"{"timeoutSeconds":300}"#;
    app.store.connect().unwrap().execute("UPDATE workspaces SET settings_json=?1 WHERE id=?2", (stored, id)).unwrap();
    app.db.state.lock().unwrap().allow_sql = true;
    let example = json!({ "question": "How many orders are there?", "sql": "SELECT count(*) FROM ord_hdr" });
    owner.ok("POST", &format!("/api/workspaces/{id}/examples"), example).await;
    assert_eq!(app.db.state.lock().unwrap().limits[0].timeout_seconds, 30);
}

#[tokio::test]
async fn on_one_computer_a_statement_may_still_take_300_seconds() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    let body = json!({ "maxRows": 500, "timeoutSeconds": 300 });
    client.put(&format!("/api/workspaces/{id}/settings"), &body).await.ok();
}

// ----- H-12: which database and user another account may name -----

#[tokio::test]
async fn another_account_may_use_only_a_connection_the_owner_uses() {
    let (app, router) = public();
    Account::owner(&router).await.connected().await;
    let visitor = Account::visitor(&router, "v@example.com").await;
    let id = visitor.workspace().await;
    let path = format!("/api/workspaces/{id}/connection");
    let asked = app.db.state.lock().unwrap().secrets.len();
    for (field, value) in [
        ("host", json!("10.0.0.5")),
        ("port", json!(5432)),
        ("database", json!("postgres")),
        ("database", json!("SHOP")),
        ("username", json!("postgres")),
        ("username", json!("DBSC_RO")),
    ] {
        let mut other = connection();
        other[field] = value;
        assert_eq!(refused(visitor.call("PUT", &path, other).await), (403, "FORBIDDEN".into()), "{field}");
    }
    assert_eq!(app.db.state.lock().unwrap().secrets.len(), asked, "nothing reaches a server");
    visitor.ok("PUT", &path, connection()).await;

    // Once the owner uses it no longer, neither does the other account.
    app.store.connect().unwrap().execute("UPDATE connections SET username='gone' WHERE workspace_id<>?1", [id]).unwrap();
    let introspect = format!("/api/workspaces/{id}/introspect");
    assert_eq!(refused(visitor.call("POST", &introspect, Value::Null).await), (403, "FORBIDDEN".into()));
}

#[tokio::test]
async fn on_one_computer_another_account_may_name_another_database_of_the_same_server() {
    let app = TestApp::new();
    app.connected("a@example.com").await;
    let other = app.signed_in("b@example.com").await;
    let id = other.new_workspace().await;
    let mut body = connection();
    (body["database"], body["username"]) = (json!("reports"), json!("reader"));
    other.put(&format!("/api/workspaces/{id}/connection"), &body).await.ok();
}

// ----- H-10: what the page and the app say on a server -----

#[tokio::test]
async fn a_server_says_so_and_never_speaks_of_this_computer() {
    let (_app, router) = public();
    let mode = answered(&router, request("GET", "/api/auth/registration", &[], Vec::new())).await.2;
    assert_eq!(mode, json!({ "open": false, "public": true }));
    let body = json!({ "email": "new@example.com", "password": PASSWORD }).to_string().into_bytes();
    let closed = answered(&router, request("POST", "/api/auth/register", &[], body)).await.2;
    assert_eq!(closed["error"]["message"], "New accounts are closed on this server. Sign in with an existing account.");
    let visitor = Account::visitor(&router, "v@example.com").await;
    let forbidden = visitor.call("GET", "/api/admin/accounts", Value::Null).await.1;
    assert_eq!(forbidden["error"]["message"], "Only the first account on this server can do this.");

    let local = TestApp::new();
    assert_eq!(local.client().get("/api/auth/registration").await.json(), json!({ "open": true }));
}

// ----- H-17: headers -----

#[tokio::test]
async fn no_page_sends_a_referrer_and_a_public_page_names_its_base_and_form_targets() {
    let (_app, router) = public();
    let local = TestApp::new();
    let (_, headers, _) = answered(&router, request("GET", "/", &[], Vec::new())).await;
    assert_eq!(headers["referrer-policy"], "no-referrer");
    assert_eq!(
        headers["content-security-policy"],
        "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
    );
    assert_eq!(local.client().get("/").await.header("referrer-policy"), "no-referrer");
}

// ----- A schema file without a connection: the owner alone (ADR 0006, 9) -----

const SCHEMA: &str = "CREATE TABLE ord_hdr (o_id int PRIMARY KEY, sts char(1));\n";
const FORM: &str = "multipart/form-data; boundary=b";
const SCHEMA_CAP: usize = 128 * 1024;

fn form(content: &[u8]) -> Vec<u8> {
    let head = b"--b\r\ncontent-disposition: form-data; name=\"file\"; filename=\"shop.sql\"\r\n\r\n";
    [&head[..], content, b"\r\n--b--\r\n"].concat()
}

fn schema_path(id: i64) -> String {
    format!("/api/workspaces/{id}/schema?dialect=postgres")
}

/// `SCHEMA` and statements that say nothing about it, `size` bytes in all.
fn padded(size: usize) -> Vec<u8> {
    let mut file = SCHEMA.as_bytes().to_vec();
    let row = format!("SET client_encoding = 'UTF8'; -- {}\n", "x".repeat(2000));
    while file.len() + row.len() <= size {
        file.extend_from_slice(row.as_bytes());
    }
    file.resize(size, b' ');
    file
}

impl Account {
    async fn schema(&self, workspace: i64, content: &[u8]) -> (StatusCode, Value) {
        self.send("PUT", &schema_path(workspace), FORM, form(content)).await
    }

    /// A schema upload whose body never arrives, and whether anything asked for it.
    fn stalled_schema(&self, workspace: i64) -> (Request<Body>, Arc<std::sync::atomic::AtomicBool>) {
        let read = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen = read.clone();
        let mut stalled =
            request("PUT", &schema_path(workspace), &[("cookie", &self.cookie), ("x-dbsc-key", &self.key)], Vec::new());
        stalled.headers_mut().insert("content-type", FORM.parse().unwrap());
        *stalled.body_mut() = Body::from_stream(futures_util::stream::poll_fn(move |_| {
            seen.store(true, Ordering::SeqCst);
            std::task::Poll::<Option<Result<Vec<u8>, std::convert::Infallible>>>::Pending
        }));
        (stalled, read)
    }
}

fn rows(app: &TestApp, sql: &str) -> i64 {
    app.store.connect().unwrap().query_row(sql, [], |r| r.get(0)).unwrap()
}

#[tokio::test]
async fn on_a_server_the_owner_gets_sql_that_is_not_run_from_a_schema_file() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.workspace().await;
    let (status, report) = owner.schema(id, SCHEMA.as_bytes()).await;
    assert_eq!(status, 200, "{report}");
    let path = format!("/api/workspaces/{id}");
    let workspace = owner.ok("GET", &path, Value::Null).await;
    assert_eq!((&workspace["schemaSource"], &workspace["hasConnection"]), (&json!("file"), &json!(false)));

    app.db.state.lock().unwrap().allow_sql = true;
    let sql = "SELECT COUNT(*) FROM ord_hdr";
    let ask = format!("{path}/ask");
    // The questions count in the hour's share like any other.
    let mut last = Value::Null;
    for n in 0..30 {
        app.model.push(sql_reply(sql));
        let answer = owner.ok("POST", &ask, json!({ "question": format!("How many orders, take {n}?") })).await;
        assert_eq!(answer["status"], "not_run", "{answer}");
        last = answer["messageId"].clone();
    }
    let more = owner.call("POST", &ask, json!({ "question": "And one more?" })).await;
    assert_eq!(refused(more), (429, "TOO_MANY".into()));

    let run = json!({ "messageId": last, "sql": sql });
    assert_eq!(refused(owner.call("POST", &format!("{path}/run"), run).await), (422, "NO_CONNECTION".into()));
    let example = json!({ "question": "How many orders?", "sql": sql });
    assert_eq!(refused(owner.call("POST", &format!("{path}/examples"), example).await), (422, "NO_CONNECTION".into()));
    assert!(app.db.state.lock().unwrap().executed.is_empty());

    // Nobody else sees it.
    let visitor = Account::visitor(&router, "v@example.com").await;
    assert_eq!(visitor.ok("GET", "/api/workspaces", Value::Null).await, json!([]));
    assert_eq!(visitor.call("GET", &path, Value::Null).await.0, 404);
    assert_eq!(visitor.call("POST", &ask, json!({ "question": "How many orders?" })).await.0, 404);
    assert_eq!(visitor.schema(id, SCHEMA.as_bytes()).await.0, 404);
}

#[tokio::test]
async fn on_a_server_no_other_account_gives_a_schema_file_and_its_body_is_not_read() {
    let (app, router) = public();
    let visitor = Account::visitor(&router, "v@example.com").await;
    let id = visitor.workspace().await;
    let path = schema_path(id);
    for (content_type, body) in [
        (FORM, form(SCHEMA.as_bytes())),
        (FORM, b"not a form".to_vec()),
        (FORM, vec![b'x'; 3 * 1024 * 1024]),
        ("application/json", b"{".to_vec()),
    ] {
        let answer = visitor.send("PUT", &path, content_type, body).await;
        assert_eq!(refused(answer), (422, "DEMO_LIMIT".into()), "{content_type}");
    }
    let (stalled, read) = visitor.stalled_schema(id);
    let answer = tokio::time::timeout(Duration::from_secs(5), answered(&router, stalled)).await.expect("no body is awaited");
    assert_eq!((answer.0.as_u16(), &answer.2["error"]["code"]), (422, &json!("DEMO_LIMIT")));
    assert!(!read.load(Ordering::SeqCst), "the body was asked for");
    assert_eq!(rows(&app, "SELECT COUNT(*) FROM catalog"), 0);

    // Without a sign-in.
    let signed_out = request("PUT", &path, &[], form(SCHEMA.as_bytes()));
    assert_eq!(answered(&router, signed_out).await.0, 401);
}

#[tokio::test]
async fn on_a_server_a_schema_file_is_at_most_128_kb() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.workspace().await;
    for size in [SCHEMA_CAP + 1, 600 * 1024, 2 * 1024 * 1024] {
        let (status, answer) = owner.schema(id, &padded(size)).await;
        assert_eq!((status.as_u16(), &answer["error"]["code"]), (413, &json!("TOO_LARGE")), "{size}: {answer}");
        assert_eq!(answer["error"]["message"], "The file is larger than 128 KB, the limit of this demo.", "{size}");
    }
    assert_eq!(rows(&app, "SELECT COUNT(*) FROM catalog"), 0);
    let (status, answer) = owner.schema(id, &padded(SCHEMA_CAP)).await;
    assert_eq!(status, 200, "{answer}");
}

#[tokio::test]
async fn a_schema_file_may_not_make_the_knowledge_of_a_server_too_large() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.workspace().await;
    let columns = (0..100).map(|c| format!("c{c} int")).collect::<Vec<_>>().join(",");
    let file: String = (0..150).map(|t| format!("CREATE TABLE t{t} ({columns});\n")).collect();
    assert!(file.len() < SCHEMA_CAP);
    assert_eq!(refused(owner.schema(id, file.as_bytes()).await), (422, "DEMO_LIMIT".into()));
    assert_eq!(rows(&app, "SELECT COUNT(*) FROM catalog"), 0, "the catalog is written with the knowledge or not at all");
    assert_eq!(rows(&app, "SELECT COUNT(*) FROM knowledge"), 0);
}

#[tokio::test]
async fn on_a_server_added_tables_count_with_the_stored_ones() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let id = owner.workspace().await;
    let columns = (0..100).map(|c| format!("c{c} int")).collect::<Vec<_>>().join(",");
    let file = |from: usize| (from..from + 60).map(|t| format!("CREATE TABLE t{t} ({columns});\n")).collect::<String>();
    assert_eq!(owner.schema(id, file(0).as_bytes()).await.0, 200);
    let stored = knowledge_bytes(&app, id);

    let add = format!("{}&mode=add", schema_path(id));
    let answer = owner.send("PUT", &add, FORM, form(file(60).as_bytes())).await;

    assert_eq!(refused(answer), (422, "DEMO_LIMIT".into()));
    assert_eq!(knowledge_bytes(&app, id), stored);
    assert_eq!(rows(&app, "SELECT json_array_length(doc_json, '$.tables') FROM catalog"), 60);
}

#[tokio::test]
async fn on_a_server_a_visitor_cannot_delete_a_prepared_workspace() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let visitor = Account::visitor(&router, "v@example.com").await;
    let (prepared, own) = (visitor.workspace().await, visitor.workspace().await);
    let mark = |id: i64| format!("/api/admin/workspaces/{id}/prepared");

    // The owner alone marks.
    assert_eq!(visitor.call("PUT", &mark(own), Value::Null).await.0, 403);
    assert_eq!(owner.ok("PUT", &mark(prepared), Value::Null).await, json!({ "changed": true }));
    assert_eq!(owner.ok("PUT", &mark(prepared), Value::Null).await, json!({ "changed": false }));
    assert_eq!(owner.call("PUT", &mark(999), Value::Null).await.0, 404);

    let path = format!("/api/workspaces/{prepared}");
    assert_eq!(visitor.ok("GET", &path, Value::Null).await["canDelete"], false);
    let list = visitor.ok("GET", "/api/workspaces", Value::Null).await;
    let flags: Vec<_> = list.as_array().unwrap().iter().map(|w| (w["id"].as_i64().unwrap(), w.get("canDelete"))).collect();
    assert!(flags.contains(&(prepared, Some(&json!(false)))) && flags.contains(&(own, None)), "{list}");
    let answer = visitor.call("DELETE", &path, Value::Null).await;
    assert_eq!(answer.1["error"]["message"], "This workspace was prepared for the demo and cannot be deleted.");
    assert_eq!(refused(answer), (422, "DEMO_LIMIT".into()));
    assert_eq!(rows(&app, "SELECT COUNT(*) FROM workspaces"), 2);
    assert_eq!(visitor.call("DELETE", &format!("/api/workspaces/{own}"), Value::Null).await.0, 204);

    // The owner's own is the owner's to delete, marked or not.
    let mine = owner.workspace().await;
    owner.ok("PUT", &mark(mine), Value::Null).await;
    assert!(owner.ok("GET", &format!("/api/workspaces/{mine}"), Value::Null).await.get("canDelete").is_none());
    assert_eq!(owner.call("DELETE", &format!("/api/workspaces/{mine}"), Value::Null).await.0, 204);
}

#[tokio::test]
async fn on_a_server_a_visitor_cannot_remove_the_connection_of_a_prepared_workspace() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    // The owner's connection is what lets a visitor save the same one.
    let mine = owner.connected().await;
    let visitor = Account::visitor(&router, "v@example.com").await;
    let (prepared, own) = (visitor.connected().await, visitor.connected().await);
    for id in [mine, prepared] {
        owner.ok("PUT", &format!("/api/admin/workspaces/{id}/prepared"), Value::Null).await;
    }
    let path = |id: i64| format!("/api/workspaces/{id}/connection");
    let stored = || rows(&app, &format!("SELECT COUNT(*) FROM connections WHERE workspace_id={prepared}"));

    let answer = visitor.call("DELETE", &path(prepared), Value::Null).await;
    assert_eq!(answer.1["error"]["message"], "This workspace was prepared for the demo and its connection cannot be removed.");
    assert_eq!(refused(answer), (422, "DEMO_LIMIT".into()));
    assert_eq!(stored(), 1);

    // A save that does not get into the database (a wrong password) replaces nothing, and the schema stays read.
    app.db.state.lock().unwrap().unreachable = true;
    assert!(!visitor.call("PUT", &path(prepared), connection()).await.0.is_success());
    app.db.state.lock().unwrap().unreachable = false;
    assert_eq!(visitor.ok("GET", &path(prepared), Value::Null).await["schemaRead"], true);
    // One that does get in is saved: how an account takes a new database password.
    visitor.ok("PUT", &path(prepared), connection()).await;

    assert_eq!(visitor.call("DELETE", &path(own), Value::Null).await.0, 204);
    assert_eq!(owner.call("DELETE", &path(mine), Value::Null).await.0, 204);
}

#[tokio::test]
async fn on_one_computer_a_prepared_mark_changes_nothing() {
    let app = TestApp::new();
    let client = app.signed_in("owner@example.com").await;
    let wid = client.new_workspace().await;
    client.put(&format!("/api/admin/workspaces/{wid}/prepared"), &Value::Null).await.ok();
    let other = app.signed_in("other@example.com").await;
    let theirs = other.new_workspace().await;
    client.put(&format!("/api/admin/workspaces/{theirs}/prepared"), &Value::Null).await.ok();
    assert!(other.get(&format!("/api/workspaces/{theirs}")).await.ok().get("canDelete").is_none());
    for (account, id) in [(&client, wid), (&other, theirs)] {
        account.put(&format!("/api/workspaces/{id}/connection"), &connection()).await.ok();
    }
    assert_eq!(other.delete(&format!("/api/workspaces/{theirs}/connection")).await.status, 204);
    assert_eq!(other.delete(&format!("/api/workspaces/{theirs}")).await.status, 204);
}

#[tokio::test]
async fn a_server_reads_one_schema_file_at_a_time() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let (id, other) = (owner.workspace().await, owner.workspace().await);
    let (stalled, read) = owner.stalled_schema(id);
    let stalled = tokio::spawn({
        let router = router.clone();
        async move { answered(&router, stalled).await }
    });
    while !read.load(Ordering::SeqCst) {
        tokio::task::yield_now().await;
    }
    // Also from another sign-in of the owner.
    let again = Account::owner(&router).await;
    for account in [&owner, &again] {
        let (status, answer) = account.schema(other, SCHEMA.as_bytes()).await;
        assert_eq!(status, 409, "{answer}");
        assert_eq!(
            answer["error"]["message"],
            "Another file is being read, and this demo reads one at a time. Try again in a minute."
        );
    }
    app.ahead.store(60, Ordering::SeqCst);
    let waited = tokio::time::timeout(Duration::from_secs(10), stalled).await.expect("given up").unwrap();
    assert_eq!(waited.0, 408);
    assert_eq!(owner.schema(other, SCHEMA.as_bytes()).await.0, 200);
}

#[tokio::test]
async fn a_server_makes_no_sample_workspace_for_anyone() {
    let (app, router) = public();
    let owner = Account::owner(&router).await;
    let visitor = Account::visitor(&router, "visitor@example.com").await;
    for account in [&owner, &visitor] {
        let (status, answer) = account.call("POST", "/api/workspaces/sample", json!({})).await;
        assert_eq!((status.as_u16(), &answer["error"]["code"]), (422, &json!("DEMO_LIMIT")), "{answer}");
        assert_eq!(answer["error"]["message"], "This demo does not make sample workspaces.");
    }
    let made: i64 = app.store.connect().unwrap().query_row("SELECT COUNT(*) FROM workspaces", [], |r| r.get(0)).unwrap();
    assert_eq!(made, 0);
}
