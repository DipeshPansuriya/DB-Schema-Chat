//! ADR 0004, M2 and N3: limits on runs, uploads, sign-ins and registration, and a sign-out that ends the cookie.

mod common;

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;

use axum::body::Body;
use axum::http::Request;
use common::*;
use serde_json::{Value, json};
use tokio::task::JoinHandle;

const PASSWORD: &str = "correct-horse-battery";

fn credentials(email: &str, password: &str) -> Value {
    json!({ "email": email, "password": password })
}

fn status_code(reply: &Reply) -> (u16, String) {
    (reply.status.as_u16(), reply.code())
}

fn busy() -> (u16, String) {
    (409, "BUSY".into())
}

/// Gives the other tasks of the test their turn until `done`.
async fn settle(done: impl Fn() -> bool) {
    for _ in 0..10_000 {
        if done() {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("never happened");
}

/// A connected user with one answered question, whose message can be run again.
async fn asked(app: &TestApp, email: &str) -> (Client, i64, i64) {
    app.db.state.lock().unwrap().allow_sql = true;
    let (client, id) = app.connected(email).await;
    app.model.push(sql_reply("select 1"));
    let answer = client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "How many?" })).await.ok();
    (client, id, answer["messageId"].as_i64().unwrap())
}

fn run(client: &Client, id: i64, message: i64) -> impl Future<Output = Reply> + Send + 'static {
    let client = client.clone();
    async move { client.post(&format!("/api/workspaces/{id}/run"), &json!({ "messageId": message, "sql": "select 1" })).await }
}

/// Starts a run that stays in the database.
async fn run_and_stay(app: &TestApp, client: &Client, id: i64, message: i64) -> JoinHandle<Reply> {
    let before = app.db.state.lock().unwrap().executed.len();
    app.db.state.lock().unwrap().hang = true;
    let running = tokio::spawn(run(client, id, message));
    settle(|| app.db.state.lock().unwrap().executed.len() > before).await;
    running
}

async fn stop(running: JoinHandle<Reply>) {
    running.abort();
    assert!(running.await.is_err(), "it was still running");
}

#[tokio::test]
async fn m2_run_is_busy_while_the_user_has_a_question() {
    let app = TestApp::new();
    let (client, id, message) = asked(&app, "a@example.com").await;
    app.model.state.lock().unwrap().hang = true;
    let asking = {
        let client = client.clone();
        tokio::spawn(async move { client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "And?" })).await })
    };
    settle(|| app.model.state.lock().unwrap().hanging).await;
    assert_eq!(status_code(&run(&client, id, message).await), busy());
    stop(asking).await;
    assert_eq!(run(&client, id, message).await.ok()["status"], "answered", "the claim went with the question");

    // The other way round: a run holds the same claim.
    let running = run_and_stay(&app, &client, id, message).await;
    assert_eq!(status_code(&run(&client, id, message).await), busy(), "a second run");
    let question = client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "And?" })).await;
    assert_eq!(status_code(&question), busy());
    stop(running).await;
}

#[tokio::test]
async fn m2_fifth_database_run_is_busy() {
    let app = TestApp::new();
    let mut users = Vec::new();
    for n in 1..=5 {
        users.push(asked(&app, &format!("u{n}@example.com")).await);
    }
    let mut running = Vec::new();
    for (client, id, message) in &users[..4] {
        running.push(run_and_stay(&app, client, *id, *message).await);
    }
    let (client, id, message) = &users[4];
    assert_eq!(status_code(&run(client, *id, *message).await), busy());
    app.model.push(sql_reply("select 1"));
    let question = client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "And?" })).await;
    assert_eq!(status_code(&question), busy(), "a question's run counts too");

    stop(running.pop().unwrap()).await;
    assert_eq!(run(client, *id, *message).await.ok()["status"], "answered", "a place became free");
    for one in running {
        stop(one).await;
    }
}

/// An upload whose body never ends. The flag is set once the app starts to read it.
fn endless_upload(client: &Client, id: i64) -> (JoinHandle<Reply>, Arc<AtomicBool>) {
    let read = Arc::new(AtomicBool::new(false));
    let seen = read.clone();
    let body = Body::from_stream(futures_util::stream::poll_fn(move |_| {
        seen.store(true, Ordering::SeqCst);
        Poll::<Option<Result<Vec<u8>, Infallible>>>::Pending
    }));
    let request = Request::builder()
        .method("POST")
        .uri(format!("/api/workspaces/{id}/sources"))
        .header("host", "127.0.0.1:5080")
        .header("x-requested-with", "dbsc")
        .header("content-type", "multipart/form-data; boundary=XbX")
        .body(body)
        .unwrap();
    let client = client.clone();
    (tokio::spawn(async move { client.raw(request).await }), read)
}

const DICTIONARY: &[u8] = b"table,column,meaning\nord_hdr,o_id,Order number\n";

// ---------------------------------------------------------------- L-4: a stalled upload

#[tokio::test]
async fn r3204_l4_a_stalled_upload_blocks_only_its_own_user() {
    let app = TestApp::new();
    let (first, id) = app.connected("a@example.com").await;
    let (second, other) = app.connected("b@example.com").await;
    let (running, read) = endless_upload(&first, id);
    settle(|| read.load(Ordering::SeqCst)).await;

    second.upload(&format!("/api/workspaces/{other}/sources"), "file", "d.csv", DICTIONARY).await.ok();
    // The same user's second upload is refused before its body is read: this one would otherwise not be answered.
    let (waiting, never_read) = endless_upload(&first, id);
    settle(|| waiting.is_finished()).await;
    assert_eq!(status_code(&waiting.await.unwrap()), busy());
    assert!(!never_read.load(Ordering::SeqCst));
    stop(running).await;
    first.upload(&format!("/api/workspaces/{id}/sources"), "file", "d.csv", DICTIONARY).await.ok();
}

#[tokio::test]
async fn r3204_l4_four_uploads_in_the_app_at_most() {
    let app = TestApp::new();
    let mut users = Vec::new();
    for n in 1..=5 {
        users.push(app.connected(&format!("u{n}@example.com")).await);
    }
    let mut running = Vec::new();
    for (client, id) in &users[..4] {
        let (upload, read) = endless_upload(client, *id);
        settle(|| read.load(Ordering::SeqCst) || upload.is_finished()).await;
        assert!(!upload.is_finished(), "four at once");
        running.push(upload);
    }
    let (client, id) = &users[4];
    let url = format!("/api/workspaces/{id}/sources");
    assert_eq!(status_code(&client.upload(&url, "file", "d.csv", DICTIONARY).await), busy());
    stop(running.pop().unwrap()).await;
    client.upload(&url, "file", "d.csv", DICTIONARY).await.ok();
    for one in running {
        stop(one).await;
    }
}

#[tokio::test]
async fn r3216_l8_one_upload_place_is_kept_for_the_first_account() {
    let app = TestApp::new();
    let mut users = Vec::new();
    for n in 1..=5 {
        users.push(app.connected(&format!("u{n}@example.com")).await);
    }
    let mut running = Vec::new();
    for (client, id) in &users[1..4] {
        let (upload, read) = endless_upload(client, *id);
        settle(|| read.load(Ordering::SeqCst) || upload.is_finished()).await;
        assert!(!upload.is_finished(), "three at once");
        running.push(upload);
    }
    let (client, id) = &users[4];
    let url = format!("/api/workspaces/{id}/sources");
    assert_eq!(status_code(&client.upload(&url, "file", "d.csv", DICTIONARY).await), busy(), "the others share three");
    let (owner, own) = &users[0];
    owner.upload(&format!("/api/workspaces/{own}/sources"), "file", "d.csv", DICTIONARY).await.ok();
    stop(running.pop().unwrap()).await;
    client.upload(&url, "file", "d.csv", DICTIONARY).await.ok();
    for one in running {
        stop(one).await;
    }
}

#[tokio::test]
async fn r3204_l4_a_body_that_does_not_arrive_in_60_seconds_is_given_up() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    let (stalled, read) = endless_upload(&client, id);
    settle(|| read.load(Ordering::SeqCst)).await;
    app.ahead.store(60, Ordering::SeqCst);
    // A real wait, ended by the test clock: far less than the 60 seconds.
    let reply = tokio::time::timeout(std::time::Duration::from_secs(10), stalled).await.expect("given up").unwrap();
    assert_eq!(status_code(&reply), (408, "UPLOAD_TIMEOUT".into()));
    assert_eq!(reply.json()["error"]["message"], "The file did not arrive within 60 seconds. Send it again.");
    client.upload(&format!("/api/workspaces/{id}/sources"), "file", "d.csv", DICTIONARY).await.ok();
}

#[tokio::test]
async fn m2_upload_claim_is_freed_after_a_bad_file() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    let url = format!("/api/workspaces/{id}/sources");
    let bad = client.upload(&url, "file", "x.exe", &[1]).await;
    assert_eq!(status_code(&bad), (422, "BAD_FILE".into()));
    assert_eq!(client.upload(&url, "file", "d.csv", b"").await.code(), "INVALID");
    let broken = client.send("POST", &url, Some("multipart/form-data; boundary=XbX"), b"not a form".to_vec()).await;
    assert_eq!(broken.code(), "BAD_REQUEST");
    client.upload(&url, "file", "d.csv", DICTIONARY).await.ok();

    // There is a claim to free, and after all of the above it is free to be taken.
    let (running, read) = endless_upload(&client, id);
    settle(|| read.load(Ordering::SeqCst) || running.is_finished()).await;
    assert_eq!(status_code(&client.upload(&url, "file", "d.csv", DICTIONARY).await), busy());
    stop(running).await;
}

async fn sign_in(client: &Client, email: &str, password: &str) -> Reply {
    client.post("/api/auth/login", &credentials(email, password)).await
}

#[tokio::test]
async fn m2_sixth_failed_sign_in_is_429_and_ends_after_15_minutes() {
    let app = TestApp::new();
    app.signed_in("a@example.com").await;
    let client = app.client();
    for n in 1..=5 {
        // The address is counted whatever its case, as it signs in whatever its case.
        let email = if n % 2 == 0 { "A@Example.com" } else { "a@example.com" };
        assert_eq!(status_code(&sign_in(&client, email, "wrong-password").await), (401, "BAD_LOGIN".into()), "{n}");
    }
    let sixth = sign_in(&client, "a@example.com", "wrong-password").await;
    assert_eq!(status_code(&sixth), (429, "TOO_MANY".into()));
    assert_eq!(sixth.json()["error"]["message"], "Too many failed sign-ins for this email. Try again in 15 minutes.");
    assert_eq!(sign_in(&client, "a@example.com", PASSWORD).await.status, 429, "the right password waits too");

    app.ahead.store(15 * 60 - 1, Ordering::SeqCst);
    assert_eq!(sign_in(&client, "a@example.com", PASSWORD).await.status, 429, "a second before the end");
    app.ahead.store(15 * 60, Ordering::SeqCst);
    assert_eq!(sign_in(&client, "a@example.com", PASSWORD).await.status, 200);
}

#[tokio::test]
async fn m2_only_failures_within_15_minutes_count_and_a_sign_in_clears_them() {
    let app = TestApp::new();
    app.signed_in("a@example.com").await;
    let client = app.client();
    let wrong = async |times: usize| {
        for _ in 0..times {
            assert_eq!(sign_in(&client, "a@example.com", "wrong-password").await.status, 401);
        }
    };
    wrong(4).await;
    assert_eq!(sign_in(&client, "a@example.com", PASSWORD).await.status, 200, "the fifth try was right");
    wrong(4).await;
    app.ahead.store(15 * 60, Ordering::SeqCst);
    wrong(4).await;
    assert_eq!(sign_in(&client, "a@example.com", PASSWORD).await.status, 200);
}

// ---------------------------------------------------------------- L-7: made-up emails take no account's room

/// A-2: counted like an account, so that the answer does not say there is none.
#[tokio::test]
async fn r3216_l7_an_unknown_email_is_limited_like_an_account() {
    let app = TestApp::new();
    let client = app.client();
    for n in 1..=8 {
        let reply = sign_in(&client, "nobody@example.com", "wrong-password").await;
        let expected = if n <= 5 { (401, "BAD_LOGIN".into()) } else { (429, "TOO_MANY".into()) };
        assert_eq!(status_code(&reply), expected, "{n}");
    }
}

#[tokio::test]
async fn r3216_l7_unknown_emails_cannot_fill_the_table() {
    let app = TestApp::new();
    app.signed_in("a@example.com").await;
    let client = app.client();
    for _ in 0..4 {
        assert_eq!(sign_in(&client, "a@example.com", "wrong-password").await.status, 401);
    }
    for n in 0..1010 {
        assert_eq!(sign_in(&client, &format!("{n}@example.com"), "wrong-password").await.status, 401, "{n}");
    }
    // An account that was never counted can still be tried, and the count of the first one is still there.
    app.signed_in("b@example.com").await;
    assert_eq!(sign_in(&client, "b@example.com", PASSWORD).await.status, 200);
    assert_eq!(sign_in(&client, "a@example.com", "wrong-password").await.status, 401);
    assert_eq!(sign_in(&client, "a@example.com", PASSWORD).await.status, 429);
}

#[tokio::test]
async fn r3216_l7_every_way_of_writing_an_account_shares_its_count() {
    let app = TestApp::new();
    app.signed_in("a@example.com").await;
    let client = app.client();
    for _ in 0..5 {
        assert_eq!(sign_in(&client, "a@example.com", "wrong-password").await.status, 401);
    }
    for email in ["A@EXAMPLE.COM", " a@example.com ", "a@example.com\u{0}", "a@example.com\u{0}x"] {
        let reply = sign_in(&client, email, PASSWORD).await;
        assert!(reply.status == 401 || reply.status == 429, "{email:?}: {}", reply.status);
    }
}

#[tokio::test]
async fn m2_registration_closed_after_the_first_account() {
    let app = TestApp::closed();
    let client = app.client();
    let open = async || client.get("/api/auth/registration").await.ok();
    let register = async |email: &str| client.post("/api/auth/register", &credentials(email, PASSWORD)).await;
    assert_eq!(open().await, json!({ "open": true }), "there is no account yet");
    assert_eq!(register("first@example.com").await.status, 201);
    assert_eq!(open().await, json!({ "open": false }));

    let refused = register("second@example.com").await;
    assert_eq!(status_code(&refused), (403, "REGISTRATION_CLOSED".into()));
    assert_eq!(refused.json()["error"]["message"], "New accounts are closed on this computer. Sign in with an existing account.");
    // The same answer for a taken address: it says nothing about who has an account.
    assert_eq!(register("first@example.com").await.code(), "REGISTRATION_CLOSED");
    assert_eq!(sign_in(&client, "second@example.com", PASSWORD).await.status, 401, "nothing was made");

    let allowed = TestApp::new();
    let client = allowed.client();
    allowed.signed_in("first@example.com").await;
    assert_eq!(client.get("/api/auth/registration").await.ok(), json!({ "open": true }));
}

#[tokio::test]
async fn m2_allow_registration_is_read_from_the_project_env_and_is_closed_by_default() {
    let root = tempfile::tempdir().unwrap();
    let with = |text: &str| {
        std::fs::write(root.path().join(".env"), text).unwrap();
        dbsc_web::Settings::load(Some(root.path())).allow_registration()
    };
    assert!(std::env::var("AllowRegistration").is_err(), "the test reads the file");
    for (text, open) in
        [("", false), ("AllowRegistration=", false), ("AllowRegistration=1", false), ("AllowRegistration=false", false)]
    {
        assert_eq!(with(text), open, "{text}");
    }
    assert!(with("AllowRegistration=true"));
    assert!(with("AllowRegistration=True"));
}

#[tokio::test]
async fn n3_old_cookie_is_401_after_logout() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let (kept, key) = (client.cookie.lock().unwrap().clone(), client.key.lock().unwrap().clone());
    let other = app.signed_in("b@example.com").await;
    assert_eq!(client.get("/api/auth/me").await.status, 200);
    assert_eq!(client.post("/api/auth/logout", &json!({})).await.status, 204);

    let replay = app.client();
    *replay.cookie.lock().unwrap() = kept;
    *replay.key.lock().unwrap() = key;
    let refused = replay.get("/api/auth/me").await;
    assert_eq!(status_code(&refused), (401, "UNAUTHORIZED".into()));
    assert_eq!(replay.get("/api/workspaces").await.status, 401);
    assert_eq!(other.get("/api/auth/me").await.status, 200, "another account stays signed in");

    sign_in(&client, "a@example.com", PASSWORD).await.ok();
    assert_eq!(client.get("/api/auth/me").await.status, 200, "a new sign-in works");
    assert_eq!(replay.get("/api/auth/me").await.status, 401, "and does not bring the old cookie back");
}
