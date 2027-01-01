//! The fixes after the security review of the admin part.

mod common;

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use common::*;
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;

fn status_code(reply: &Reply) -> (u16, String) {
    (reply.status.as_u16(), reply.code())
}

fn unauthorized() -> (u16, String) {
    (401, "UNAUTHORIZED".into())
}

async fn soon(asked: JoinHandle<Reply>) -> Reply {
    tokio::time::timeout(Duration::from_secs(10), asked).await.expect("never answered").unwrap()
}

async fn settle(done: impl Fn() -> bool) {
    for _ in 0..400 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("never happened");
}

/// A request whose headers are in and whose body comes only when the test adds a permit. Returns once the app reads
/// the body, so after everything it looks at before that.
async fn held_body(client: &Client, method: &str, path: &str, body: &Value) -> (JoinHandle<Reply>, Arc<Semaphore>) {
    held(client, method, path, "application/json", body.to_string().into_bytes()).await
}

/// `held_body` with a body of any type.
async fn held(
    client: &Client,
    method: &str,
    path: &str,
    content_type: &str,
    bytes: Vec<u8>,
) -> (JoinHandle<Reply>, Arc<Semaphore>) {
    let (release, read) = (Arc::new(Semaphore::new(0)), Arc::new(AtomicBool::new(false)));
    let (gate, seen) = (release.clone(), read.clone());
    let stream = futures_util::stream::once(async move {
        seen.store(true, Ordering::SeqCst);
        gate.acquire().await.unwrap().forget();
        Ok::<_, Infallible>(bytes)
    });
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "127.0.0.1:5080")
        .header("x-requested-with", "dbsc")
        .header("content-type", content_type)
        .body(Body::from_stream(stream))
        .unwrap();
    let client = client.clone();
    let running = tokio::spawn(async move { client.raw(request).await });
    settle(|| read.load(Ordering::SeqCst)).await;
    (running, release)
}

async fn turn(owner: &Client, id: i64, off: bool) {
    owner.put(&format!("/api/admin/accounts/{id}"), &json!({ "disabled": off })).await.ok();
}

async fn id_of(owner: &Client, email: &str) -> i64 {
    let all = owner.get("/api/admin/accounts").await.ok();
    all.as_array().unwrap().iter().find(|a| a["email"] == email).unwrap()["id"].as_i64().unwrap()
}

async fn sign_in_again(client: &Client, email: &str) {
    client.post("/api/auth/login", &json!({ "email": email, "password": "correct-horse-battery" })).await.ok();
}

fn executed(app: &TestApp) -> usize {
    app.db.state.lock().unwrap().executed.len()
}

/// The first account, and another one with a connected workspace and one answered question.
struct Two {
    app: TestApp,
    owner: Client,
    mine: i64,
    other: Client,
    id: i64,
    theirs: i64,
    message: Value,
}

async fn two() -> Two {
    let app = TestApp::new();
    app.db.state.lock().unwrap().allow_sql = true;
    let (owner, mine) = app.connected("a@example.com").await;
    let (other, theirs) = app.connected("b@example.com").await;
    let id = id_of(&owner, "b@example.com").await;
    app.model.push(sql_reply("SELECT 1"));
    let answer = other.post(&format!("/api/workspaces/{theirs}/ask"), &json!({ "question": "all orders" })).await.ok();
    Two { message: answer["messageId"].clone(), app, owner, mine, other, id, theirs }
}

// A-1: a sign-in that has ended finishes nothing.

#[tokio::test]
async fn a1_a_run_started_before_turn_off_runs_nothing() {
    let t = two().await;
    let base = format!("/api/workspaces/{}", t.theirs);
    let version = t.other.get(&format!("{base}/knowledge")).await.ok()["version"].clone();
    let routes = [
        ("POST", format!("{base}/run"), json!({ "messageId": t.message, "sql": "SELECT 2" })),
        ("POST", format!("{base}/examples"), json!({ "messageId": t.message })),
        (
            "PUT",
            format!("{base}/views/v_orders"),
            json!({ "version": version, "meaning": "m", "sql": "SELECT 1", "notes": [], "confirmed": false }),
        ),
    ];
    let before = executed(&t.app);
    for (method, path, body) in routes {
        let (running, release) = held_body(&t.other, method, &path, &body).await;
        turn(&t.owner, t.id, true).await;
        release.add_permits(1);
        let refused = soon(running).await;
        assert_eq!(status_code(&refused), unauthorized(), "{path}: {}", refused.text());
        assert_eq!(executed(&t.app), before, "{path}: nothing was sent");
        turn(&t.owner, t.id, false).await;
        sign_in_again(&t.other, "b@example.com").await;
    }
}

/// The question is with the model while `end` happens to the sign-in of the person who asked.
async fn ended_while_the_model_works(end: impl AsyncFnOnce(&Two)) {
    let t = two().await;
    let holds = Arc::new(Semaphore::new(0));
    t.app.model.state.lock().unwrap().holds = Some(holds.clone());
    t.app.model.push(sql_reply("SELECT 2"));
    let (asking, url) = (t.other.clone(), format!("/api/workspaces/{}/ask", t.theirs));
    let (before, calls) = (executed(&t.app), t.app.model.calls());
    let running = tokio::spawn(async move { asking.post(&url, &json!({ "question": "again" })).await });
    settle(|| t.app.model.calls() > calls).await;

    end(&t).await;
    holds.add_permits(1);
    let refused = soon(running).await;
    assert_eq!(status_code(&refused), unauthorized(), "{}", refused.text());
    assert_eq!(executed(&t.app), before, "nothing was sent");
}

#[tokio::test]
async fn a1_a_waiting_question_after_a_new_password_runs_nothing() {
    ended_while_the_model_works(async |t| {
        let url = format!("/api/admin/accounts/{}/password", t.id);
        t.owner.send("POST", &url, None, Vec::new()).await.ok();
    })
    .await;
}

#[tokio::test]
async fn a1_a_waiting_question_after_sign_out_runs_nothing() {
    ended_while_the_model_works(async |t| {
        t.other.send("POST", "/api/auth/logout", None, Vec::new()).await.ok();
    })
    .await;
}

#[tokio::test]
async fn a1_a_slow_body_is_cut_off() {
    let t = two().await;
    let run = format!("/api/workspaces/{}/run", t.theirs);
    // With a sign-in and without one.
    for (client, path) in [(t.other.clone(), run.as_str()), (t.app.client(), "/api/auth/login")] {
        let (running, _never) = held_body(&client, "POST", path, &json!({})).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!running.is_finished(), "{path}: the time has not passed");
        t.app.ahead.fetch_add(21, Ordering::SeqCst);
        let refused = soon(running).await;
        assert_eq!(status_code(&refused), (408, "REQUEST_TIMEOUT".into()), "{path}: {}", refused.text());
    }
}

// R-1: a body held back until the sign-in has ended changes nothing.

#[tokio::test]
async fn r1_a_held_json_body_changes_nothing_after_turn_off() {
    let t = two().await;
    let url = format!("/api/workspaces/{}/connection", t.theirs);
    let before = t.other.get(&url).await.ok();
    let reached = t.app.db.state.lock().unwrap().secrets.len();
    let mut other_database = connection();
    other_database["database"] = "elsewhere".into();

    let (running, release) = held_body(&t.other, "PUT", &url, &other_database).await;
    turn(&t.owner, t.id, true).await;
    release.add_permits(1);
    let refused = soon(running).await;
    assert_eq!(status_code(&refused), unauthorized(), "{}", refused.text());
    assert_eq!(t.app.db.state.lock().unwrap().secrets.len(), reached, "no connection was opened");

    turn(&t.owner, t.id, false).await;
    sign_in_again(&t.other, "b@example.com").await;
    assert_eq!(t.other.get(&url).await.ok(), before, "nothing was saved and the schema that was read is kept");
}

/// A form with one file that the workspace of `two` takes.
const FILE_FORM: &[u8] = b"--XbX\r\nContent-Disposition: form-data; name=\"file\"; filename=\"d.sql\"\r\n\r\n\
    COMMENT ON TABLE ord_hdr IS 'Orders';\r\n--XbX--\r\n";

const FORM_TYPE: &str = "multipart/form-data; boundary=XbX";

#[tokio::test]
async fn r1_a_held_upload_is_not_stored_after_sign_out() {
    let t = two().await;
    let base = format!("/api/workspaces/{}", t.theirs);
    let before = t.other.get(&format!("{base}/knowledge")).await.ok();

    let (running, release) = held(&t.other, "POST", &format!("{base}/sources"), FORM_TYPE, FILE_FORM.to_vec()).await;
    // A second browser tab: the same cookie and key.
    t.other.clone().send("POST", "/api/auth/logout", None, Vec::new()).await.ok();
    release.add_permits(1);
    let refused = soon(running).await;
    assert_eq!(status_code(&refused), unauthorized(), "{}", refused.text());

    sign_in_again(&t.other, "b@example.com").await;
    assert_eq!(t.other.get(&format!("{base}/sources")).await.ok(), json!([]), "no file was stored");
    assert_eq!(t.other.get(&format!("{base}/knowledge")).await.ok(), before);
}

#[tokio::test]
async fn r1_a_held_body_of_an_active_account_still_works() {
    let t = two().await;
    let base = format!("/api/workspaces/{}", t.theirs);
    let (running, release) = held_body(&t.other, "PUT", &format!("{base}/connection"), &connection()).await;
    release.add_permits(1);
    soon(running).await.ok();
    t.other.send("POST", &format!("{base}/introspect"), None, Vec::new()).await.ok();

    let (running, release) = held(&t.other, "POST", &format!("{base}/sources"), FORM_TYPE, FILE_FORM.to_vec()).await;
    release.add_permits(1);
    soon(running).await.ok();
    assert_eq!(t.other.get(&format!("{base}/sources")).await.ok().as_array().unwrap().len(), 1);
}

// A-8: no model turn for a sign-in that has ended.

#[tokio::test]
async fn a8_no_model_call_for_an_account_that_was_turned_off_while_waiting() {
    let t = two().await;
    let holds = Arc::new(Semaphore::new(0));
    t.app.model.state.lock().unwrap().holds = Some(holds.clone());
    t.app.model.push(sql_reply("SELECT 2"));
    t.app.model.push(sql_reply("SELECT 3"));
    let ask = |client: &Client, workspace: i64| {
        let (client, url) = (client.clone(), format!("/api/workspaces/{workspace}/ask"));
        tokio::spawn(async move { client.post(&url, &json!({ "question": "again" })).await })
    };
    let calls = t.app.model.calls();
    let first = ask(&t.owner, t.mine);
    settle(|| t.app.model.calls() > calls).await;
    let second = ask(&t.other, t.theirs);
    until(&t.other, &format!("/api/workspaces/{}/progress", t.theirs), |p| p["stage"] == "waiting").await;

    turn(&t.owner, t.id, true).await;
    holds.add_permits(2);
    assert_eq!(soon(first).await.ok()["status"], "answered");
    let refused = soon(second).await;
    assert_eq!(status_code(&refused), unauthorized(), "{}", refused.text());
    assert_eq!(t.app.model.calls(), calls + 1, "only the first account's question reached the model");
}

// A-7: a workspace does not go while a statement of its account still works on the database.

#[tokio::test]
async fn a7_delete_waits_for_a_statement_that_still_runs() {
    let t = two().await;
    let server = Arc::new(Semaphore::new(0));
    t.app.db.state.lock().unwrap().server = Some(server.clone());
    let spare = t.other.new_workspace().await;
    let (running, url) = (executed(&t.app), format!("/api/workspaces/{}/run", t.theirs));
    let (asking, body) = (t.other.clone(), json!({ "messageId": t.message, "sql": "SELECT 2" }));
    let dropped = tokio::spawn(async move { asking.post(&url, &body).await });
    t.app.db.until_executed(running + 1).await;
    dropped.abort();
    let _ = dropped.await;

    for wid in [t.theirs, spare] {
        let refused = t.other.delete(&format!("/api/workspaces/{wid}")).await;
        assert_eq!(refused.status, 409, "{}", refused.text());
        assert_eq!(refused.code(), "BUSY");
    }
    // Another account is not held up.
    assert_eq!(t.owner.delete(&format!("/api/workspaces/{}", t.mine)).await.status, 204);

    server.add_permits(1);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(t.other.delete(&format!("/api/workspaces/{}", t.theirs)).await.status, 204);
}

// A-2: the sign-in does not tell whether an email has an account.

#[tokio::test]
async fn a2_an_unknown_email_is_limited_like_a_known_one() {
    let app = TestApp::new();
    app.signed_in("a@example.com").await;
    let client = app.client();
    let attempt = async |email: &str| {
        let reply = client.post("/api/auth/login", &json!({ "email": email, "password": "wrong-password-here" })).await;
        (reply.status.as_u16(), reply.text())
    };

    for n in 1..=6 {
        // The two are counted apart, and however the address is written it is one.
        let known = attempt("a@example.com").await;
        let unknown = attempt(if n % 2 == 0 { "No.One@example.com" } else { "no.one@example.com" }).await;
        assert_eq!(unknown, known, "try {n}");
        assert_eq!(known.0, if n <= 5 { 401 } else { 429 }, "try {n}");
    }
    app.ahead.fetch_add(15 * 60 + 1, Ordering::SeqCst);
    assert_eq!(attempt("no.one@example.com").await.0, 401);
}

// A-4: the app is served as 127.0.0.1 only. Another program may hold `localhost` (its IPv6 address) on the same port.

fn named(method: &str, path: &str, host: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(path)
        .header("host", host)
        .header("x-requested-with", "dbsc")
        .body(Body::empty())
        .unwrap()
}

#[tokio::test]
async fn a4_localhost_is_redirected_and_gets_no_cookie() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    for (path, host) in [("/", "localhost:5080"), ("/index.html?x=1", "LocalHost:5080"), ("/app.js", "localhost:5080")] {
        let reply = client.raw(named("GET", path, host)).await;
        assert_eq!(reply.status, 307, "{host} {path}");
        assert_eq!(reply.header("location"), format!("http://127.0.0.1:5080{path}"));
        assert!(reply.header("set-cookie").is_empty() && reply.body.is_empty(), "{path}");
    }
}

#[tokio::test]
async fn a4_the_api_does_not_answer_to_localhost() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let refused = async |method: &str, path: &str, host: &str| {
        let reply = client.raw(named(method, path, host)).await;
        assert_eq!(reply.status, 400, "{method} {host} {path}: {}", reply.text());
        assert!(reply.header("set-cookie").is_empty() && reply.header("location").is_empty(), "{path}");
    };
    for path in ["/api/auth/me", "/API/auth/me", "/api/health/ready", "/api"] {
        refused("GET", path, "localhost:5080").await;
    }
    refused("POST", "/api/auth/logout", "localhost:5080").await;
    refused("POST", "/", "localhost:5080").await;
    // Only the port it listens on.
    for host in ["localhost", "localhost:5081", "127.0.0.1", "127.0.0.1:5081", ""] {
        refused("GET", "/", host).await;
        refused("GET", "/api/auth/me", host).await;
    }
    assert_eq!(client.raw(named("GET", "/api/auth/me", "127.0.0.1:5080")).await.status, 200, "and it is still signed in");
}

// A-5: hosts are compared by their ASCII letters only.

#[tokio::test]
async fn a5_a_look_alike_letter_is_another_server() {
    let app = TestApp::new();
    let owner = app.signed_in("a@example.com").await;
    let other = app.signed_in("b@example.com").await;
    let (mine, theirs) = (owner.new_workspace().await, other.new_workspace().await);
    let point = async |client: &Client, id: i64, host: &str| {
        let mut body = connection();
        body["host"] = host.into();
        client.put(&format!("/api/workspaces/{id}/connection"), &body).await
    };
    point(&owner, mine, "desk.example.com").await.ok();
    let reached = app.db.state.lock().unwrap().secrets.len();

    // U+212A, the Kelvin sign: its Unicode lower case is the letter k.
    let refused = point(&other, theirs, "des\u{212A}.example.com").await;
    assert_eq!(status_code(&refused), (403, "FORBIDDEN".into()), "{}", refused.text());
    assert_eq!(app.db.state.lock().unwrap().secrets.len(), reached, "no server was reached");
    point(&other, theirs, "DESK.Example.com").await.ok();
}

// A-10: no answer of the API is stored by the browser.

#[tokio::test]
async fn a10_api_answers_are_not_stored() {
    let t = two().await;
    let added = t.owner.post("/api/admin/accounts", &json!({ "email": "c@example.com" })).await;
    let replies = [
        ("a new password", added),
        ("a list", t.owner.get("/api/workspaces").await),
        ("no sign-in", t.app.client().get("/api/auth/me").await),
        ("no route", t.owner.get("/API/nothing").await),
        ("no header", t.app.client().raw(named("GET", "/api/health/ready", "127.0.0.1:5080")).await),
        ("another name", t.app.client().raw(named("GET", "/api/auth/me", "localhost:5080")).await),
    ];
    for (what, reply) in replies {
        assert_eq!(reply.header("cache-control"), "no-store", "{what}: {}", reply.status);
    }
}

// Rules of PLAN.md 12.3 that had no test (the review's table).

/// S5: another origin is told nothing it could use, also when it asks first.
#[tokio::test]
async fn s5_no_answer_carries_a_cors_header() {
    let t = two().await;
    let from_elsewhere = |method: &str, path: &str| {
        let mut request = named(method, path, "127.0.0.1:5080");
        request.headers_mut().insert("origin", "http://127.0.0.1:9999".parse().unwrap());
        request.headers_mut().insert("access-control-request-headers", "x-requested-with,x-dbsc-key".parse().unwrap());
        request.headers_mut().insert("access-control-request-method", "POST".parse().unwrap());
        request
    };
    for path in ["/", "/app.js", "/api/health/ready", "/api/auth/me", "/api/auth/login", "/api/admin/accounts"] {
        for method in ["GET", "POST", "OPTIONS"] {
            for client in [t.owner.clone(), t.app.client()] {
                let reply = client.raw(from_elsewhere(method, path)).await;
                let cors = reply.headers.keys().find(|name| name.as_str().starts_with("access-control-"));
                assert_eq!(cors, None, "{method} {path}");
            }
        }
    }
}

/// S19: the history of a deleted workspace is read only.
#[tokio::test]
async fn s19_no_route_changes_or_deletes_a_line_of_a_deleted_workspace() {
    let t = two().await;
    assert_eq!(t.other.delete(&format!("/api/workspaces/{}", t.theirs)).await.status, 204);
    let lines = format!("/api/deleted-workspaces/{}/audit", t.theirs);
    let before = t.other.get(&lines).await.ok();
    assert_eq!(before.as_array().unwrap().len(), 1);

    for client in [&t.other, &t.owner] {
        for path in ["/api/deleted-workspaces", &lines] {
            for method in ["POST", "PUT", "PATCH", "DELETE"] {
                let reply = client.send(method, path, Some("application/json"), b"{}".to_vec()).await;
                assert_eq!(reply.status, 405, "{method} {path}");
            }
        }
    }
    // Nor the routes of a workspace that is gone.
    let gone = format!("/api/workspaces/{}", t.theirs);
    assert_eq!(t.other.delete(&gone).await.status, 404);
    assert_eq!(t.other.get(&lines).await.ok(), before);
}
