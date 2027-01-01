//! The admin part (PLAN.md 12.3, F2, F3 and F6): accounts, my password and the server settings.

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::*;
use dbsc_core::Store;
use dbsc_core::rusqlite::Connection;
use serde_json::{Value, json};
use tokio::sync::Semaphore;

const PASSWORD: &str = "correct-horse-battery";
const NEXT: &str = "a-second-good-password";
const ACCOUNTS: &str = "/api/admin/accounts";

async fn sign_in(client: &Client, email: &str, password: &str) -> Reply {
    client.post("/api/auth/login", &json!({ "email": email, "password": password })).await
}

async fn change(client: &Client, current: &str, next: &str) -> Reply {
    client.post("/api/auth/password", &json!({ "current": current, "next": next })).await
}

async fn add(owner: &Client, email: &str) -> Reply {
    owner.post(ACCOUNTS, &json!({ "email": email })).await
}

async fn turn(owner: &Client, id: i64, off: bool) -> Reply {
    owner.put(&format!("{ACCOUNTS}/{id}"), &json!({ "disabled": off })).await
}

async fn reset(owner: &Client, id: i64) -> Reply {
    owner.send("POST", &format!("{ACCOUNTS}/{id}/password"), None, Vec::new()).await
}

async fn account(owner: &Client, email: &str) -> Value {
    let all = owner.get(ACCOUNTS).await.ok();
    all.as_array().unwrap().iter().find(|a| a["email"] == email).unwrap_or_else(|| panic!("no {email}: {all}")).clone()
}

async fn id_of(owner: &Client, email: &str) -> i64 {
    account(owner, email).await["id"].as_i64().unwrap()
}

fn status_code(reply: &Reply) -> (u16, String) {
    (reply.status.as_u16(), reply.code())
}

async fn me(client: &Client) -> u16 {
    client.get("/api/auth/me").await.status.as_u16()
}

/// Every route of the installer, asked by `client`.
async fn every_admin_route(client: &Client, id: i64) -> Vec<Reply> {
    vec![
        client.get(ACCOUNTS).await,
        add(client, "new@example.com").await,
        turn(client, id, true).await,
        reset(client, id).await,
        client.get("/api/admin/server").await,
    ]
}

#[tokio::test]
async fn adm_accounts_only_the_owner_reaches_them() {
    let app = TestApp::new();
    let owner = app.signed_in("a@example.com").await;
    let other = app.signed_in("b@example.com").await;
    let id = id_of(&owner, "b@example.com").await;

    assert_eq!(owner.get("/api/auth/me").await.ok(), json!({ "email": "a@example.com", "isOwner": true }));
    assert_eq!(other.get("/api/auth/me").await.ok(), json!({ "email": "b@example.com", "isOwner": false }));

    let refused = json!({ "error": { "code": "FORBIDDEN", "message": "Only the first account on this computer can do this." } });
    // An unknown id gets the same answer: it says nothing to another account.
    for id in [id, 1, 999] {
        for reply in every_admin_route(&other, id).await {
            assert_eq!((reply.status.as_u16(), reply.json()), (403, refused.clone()));
        }
    }
    for reply in every_admin_route(&app.client(), id).await {
        assert_eq!(status_code(&reply), (401, "UNAUTHORIZED".into()));
    }
    assert_eq!(me(&other).await, 200, "nothing was done to the account");
    assert_eq!(owner.get(ACCOUNTS).await.ok().as_array().unwrap().len(), 2, "and none was added");
}

#[tokio::test]
async fn adm_add_works_while_registration_is_closed() {
    let app = TestApp::closed();
    let owner = app.signed_in("a@example.com").await;
    owner.new_workspace().await;
    assert_eq!(app.client().get("/api/auth/registration").await.ok(), json!({ "open": false }));

    let added = add(&owner, " B@example.com ").await;
    assert_eq!(added.status, 201, "{}", added.text());
    let added = added.ok();
    assert_eq!(added["email"], "B@example.com");

    let all = owner.get(ACCOUNTS).await.ok();
    let created: Vec<&str> = all.as_array().unwrap().iter().map(|a| a["createdAt"].as_str().unwrap()).collect();
    assert!(created.iter().all(|at| at.ends_with('Z')), "{created:?}");
    assert_eq!(
        all,
        json!([
            { "id": 1, "email": "a@example.com", "createdAt": created[0], "workspaces": 1, "disabled": false, "isOwner": true },
            { "id": added["id"], "email": "B@example.com", "createdAt": created[1], "workspaces": 0, "disabled": false,
              "isOwner": false },
        ])
    );

    assert_eq!(status_code(&add(&owner, "b@EXAMPLE.com").await), (409, "EMAIL_TAKEN".into()));
    for bad in ["", "not-an-email", "a b@example.com"] {
        assert_eq!(status_code(&add(&owner, bad).await), (400, "INVALID".into()), "{bad}");
    }
}

#[tokio::test]
async fn adm_the_new_password_signs_in_and_is_shown_once() {
    let app = TestApp::closed();
    let owner = app.signed_in("a@example.com").await;
    let first = add(&owner, "b@example.com").await.ok()["password"].as_str().unwrap().to_string();
    let second = add(&owner, "c@example.com").await.ok()["password"].as_str().unwrap().to_string();
    assert!(first.len() >= 16 && first != second, "made by the app, new each time");

    let list = owner.get(ACCOUNTS).await.text();
    assert!(!list.contains(&first) && !list.to_ascii_lowercase().contains("password"), "{list}");
    assert!(!add(&owner, "b@example.com").await.text().contains(&first));
    let db = app.store.connect().unwrap();
    let stored: String = db.query_row("SELECT password_hash FROM users WHERE email='b@example.com'", [], |r| r.get(0)).unwrap();
    assert!(!stored.contains(&first), "only its hash is kept");

    let other = app.client();
    sign_in(&other, "b@example.com", &first).await.ok();
    assert_eq!(other.get("/api/auth/me").await.ok()["isOwner"], false);
}

#[tokio::test]
async fn adm_turn_off_ends_sign_ins_and_blocks_new_ones() {
    let app = TestApp::new();
    let owner = app.signed_in("a@example.com").await;
    let other = app.signed_in("b@example.com").await;
    let id = id_of(&owner, "b@example.com").await;

    let answer = turn(&owner, id, true).await.ok();
    assert_eq!(answer, account(&owner, "b@example.com").await);
    assert_eq!(answer["disabled"], true);
    assert_eq!(me(&other).await, 401);
    assert_eq!(me(&owner).await, 200);

    let off = sign_in(&other, "b@example.com", PASSWORD).await;
    assert_eq!(off.status, 403);
    assert_eq!(off.json(), json!({ "error": { "code": "ACCOUNT_OFF", "message": "This account is turned off." } }));
    assert!(off.header("set-cookie").is_empty());
    // A wrong password looks like any failed sign-in, and counts as one.
    for _ in 0..5 {
        assert_eq!(status_code(&sign_in(&other, "b@example.com", "wrong-password-here").await), (401, "BAD_LOGIN".into()));
    }
    assert_eq!(sign_in(&other, "b@example.com", PASSWORD).await.status, 429);

    for unknown in ["999", "x"] {
        let reply = owner.put(&format!("{ACCOUNTS}/{unknown}"), &json!({ "disabled": true })).await;
        assert_eq!(status_code(&reply), (404, "NOT_FOUND".into()), "{unknown}");
    }
}

#[tokio::test]
async fn adm_turn_on_keeps_the_workspaces() {
    let app = TestApp::new();
    let (owner, _) = app.connected("a@example.com").await;
    let (other, workspace) = app.connected("b@example.com").await;
    let before = other.get("/api/workspaces").await.ok();
    let id = id_of(&owner, "b@example.com").await;

    turn(&owner, id, true).await.ok();
    assert_eq!(account(&owner, "b@example.com").await["workspaces"], 1);
    assert_eq!(turn(&owner, id, false).await.ok()["disabled"], false);
    assert_eq!(me(&other).await, 401, "turning on does not bring an ended sign-in back");

    sign_in(&other, "b@example.com", PASSWORD).await.ok();
    assert_eq!(other.get("/api/workspaces").await.ok(), before);
    let connection = other.get(&format!("/api/workspaces/{workspace}/connection")).await.ok();
    assert_eq!(connection["database"], "shop");
}

#[tokio::test]
async fn adm_the_owner_cannot_be_turned_off_or_reset() {
    let app = TestApp::new();
    let owner = app.signed_in("a@example.com").await;

    for reply in [turn(&owner, 1, true).await, turn(&owner, 1, false).await, reset(&owner, 1).await] {
        assert_eq!(status_code(&reply), (403, "FORBIDDEN".into()));
        assert!(!reply.text().contains("\"password\""));
    }

    assert_eq!(me(&owner).await, 200);
    sign_in(&app.client(), "a@example.com", PASSWORD).await.ok();
    assert_eq!(account(&owner, "a@example.com").await["disabled"], false);
}

#[tokio::test]
async fn adm_reset_ends_old_sign_ins_and_the_old_password() {
    let app = TestApp::new();
    let owner = app.signed_in("a@example.com").await;
    let other = app.signed_in("b@example.com").await;
    let id = id_of(&owner, "b@example.com").await;
    // Locked out by failed tries: a reset takes the count away (S10).
    for _ in 0..5 {
        sign_in(&app.client(), "b@example.com", "wrong-password-here").await;
    }
    assert_eq!(sign_in(&app.client(), "b@example.com", PASSWORD).await.status, 429);

    let answer = reset(&owner, id).await.ok();
    let password = answer["password"].as_str().unwrap().to_string();
    assert_eq!(answer, json!({ "password": password }));
    assert!(password.len() >= 16);

    assert_eq!(me(&other).await, 401);
    assert_eq!(status_code(&sign_in(&other, "b@example.com", PASSWORD).await), (401, "BAD_LOGIN".into()));
    sign_in(&other, "b@example.com", &password).await.ok();
    assert_eq!(me(&other).await, 200);
    assert_eq!(status_code(&reset(&owner, 999).await), (404, "NOT_FOUND".into()));
}

#[tokio::test]
async fn adm_a_waiting_question_of_a_turned_off_account_runs_nothing() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().allow_sql = true;
    let (owner, first_workspace) = app.connected("a@example.com").await;
    let (other, second_workspace) = app.connected("b@example.com").await;
    let id = id_of(&owner, "b@example.com").await;
    let holds = Arc::new(Semaphore::new(0));
    app.model.state.lock().unwrap().holds = Some(holds.clone());
    app.model.push(sql_reply("SELECT 1"));
    app.model.push(sql_reply("SELECT 2"));
    let ask = |client: &Client, workspace: i64, question: &str| {
        let (client, body) = (client.clone(), json!({ "question": question }));
        tokio::spawn(async move { client.post(&format!("/api/workspaces/{workspace}/ask"), &body).await })
    };

    let first = ask(&owner, first_workspace, "first");
    until(&owner, &format!("/api/workspaces/{first_workspace}/progress"), |p| p["stage"] == "model").await;
    let second = ask(&other, second_workspace, "second");
    until(&other, &format!("/api/workspaces/{second_workspace}/progress"), |p| p["stage"] == "waiting").await;
    turn(&owner, id, true).await.ok();
    holds.add_permits(2);

    let soon = async |asked: tokio::task::JoinHandle<Reply>| {
        tokio::time::timeout(Duration::from_secs(10), asked).await.expect("it waited").unwrap()
    };
    assert_eq!(soon(first).await.ok()["status"], "answered");
    let refused = soon(second).await;
    assert_eq!(status_code(&refused), (401, "UNAUTHORIZED".into()), "{}", refused.text());
    assert_eq!(app.db.state.lock().unwrap().executed, ["SELECT 1"]);
}

#[tokio::test]
async fn adm_an_old_store_gets_the_disabled_column() {
    let data = tempfile::tempdir().unwrap();
    let old = Connection::open(data.path().join("app.db")).unwrap();
    old.execute_batch(
        "CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT NOT NULL UNIQUE COLLATE NOCASE, password_hash TEXT NOT NULL,
                             created_at TEXT NOT NULL, session INTEGER NOT NULL DEFAULT 0);
         INSERT INTO users VALUES (1, 'a@example.com', 'hash', 'then', 3);",
    )
    .unwrap();
    drop(old);

    // Twice: the second start finds the column and leaves it.
    Store::open(data.path()).unwrap();
    let store = Store::open(data.path()).unwrap();

    let row: (String, i64, i64) = store
        .connect()
        .unwrap()
        .query_row("SELECT email, session, disabled FROM users", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap();
    assert_eq!(row, ("a@example.com".into(), 3, 0));
}

#[tokio::test]
async fn adm_change_password_needs_the_current_one() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    assert_eq!(status_code(&change(&app.client(), PASSWORD, NEXT).await), (401, "UNAUTHORIZED".into()));
    assert_eq!(status_code(&change(&client, "wrong-password-here", NEXT).await), (401, "BAD_LOGIN".into()));
    assert_eq!(status_code(&change(&client, "", NEXT).await), (401, "BAD_LOGIN".into()));
    for next in ["", "short", &"x".repeat(201)] {
        assert_eq!(status_code(&change(&client, PASSWORD, next).await), (400, "INVALID".into()), "{next}");
    }
    assert_eq!(me(&client).await, 200, "a refused change leaves the sign-in");
    sign_in(&app.client(), "a@example.com", PASSWORD).await.ok();

    let changed = change(&client, PASSWORD, NEXT).await;
    let key = client.key.lock().unwrap().clone();
    assert_eq!(changed.ok(), json!({ "email": "a@example.com", "key": key }));
    assert!(changed.header("set-cookie").starts_with("dbsc="));
    assert_eq!(me(&client).await, 200, "the new cookie and key go on");
    assert_eq!(status_code(&sign_in(&app.client(), "a@example.com", PASSWORD).await), (401, "BAD_LOGIN".into()));
    sign_in(&app.client(), "a@example.com", NEXT).await.ok();
}

#[tokio::test]
async fn adm_wrong_current_password_is_limited() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    for _ in 0..3 {
        assert_eq!(change(&client, "wrong-password-here", NEXT).await.status, 401);
    }
    // One count with the sign-in, however the address was written there.
    for _ in 0..2 {
        assert_eq!(sign_in(&app.client(), "A@example.com", "wrong-password-here").await.status, 401);
    }

    assert_eq!(status_code(&change(&client, PASSWORD, NEXT).await), (429, "TOO_MANY".into()));
    assert_eq!(status_code(&sign_in(&app.client(), "a@example.com", PASSWORD).await), (429, "TOO_MANY".into()));
    assert_eq!(me(&client).await, 200);

    app.ahead.store(15 * 60 + 1, Ordering::SeqCst);
    change(&client, PASSWORD, NEXT).await.ok();
}

#[tokio::test]
async fn adm_change_password_ends_other_sign_ins() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let other = app.client();
    sign_in(&other, "a@example.com", PASSWORD).await.ok();
    let kept = app.client();
    *kept.cookie.lock().unwrap() = client.cookie.lock().unwrap().clone();
    *kept.key.lock().unwrap() = client.key.lock().unwrap().clone();
    let colleague = app.signed_in("b@example.com").await;

    change(&client, PASSWORD, NEXT).await.ok();

    assert_eq!(me(&client).await, 200);
    assert_eq!(me(&other).await, 401);
    assert_eq!(me(&kept).await, 401, "a copy of the cookie and key from before stops too");
    assert_eq!(me(&colleague).await, 200);
}

#[tokio::test]
async fn adm_server_info_is_the_owners_and_holds_no_secret() {
    for (app, open) in [(TestApp::new(), true), (TestApp::closed(), false)] {
        let owner = app.signed_in("a@example.com").await;
        let reply = owner.get("/api/admin/server").await;
        assert_eq!(reply.ok(), json!({ "registrationOpen": open, "dataDir": app.data.path().to_str().unwrap() }));
        assert!(!reply.text().contains(&app.master_key));
    }
    let app = TestApp::new();
    app.signed_in("a@example.com").await;
    let other = app.signed_in("b@example.com").await;
    assert_eq!(status_code(&other.get("/api/admin/server").await), (403, "FORBIDDEN".into()));
}

// Delete a workspace (F4) and the history of deleted ones (F5).

const DELETED: &str = "/api/deleted-workspaces";

/// A connected workspace with one question asked, so that the history has a line.
async fn with_history(app: &TestApp, email: &str) -> (Client, i64) {
    let (client, id) = app.connected(email).await;
    ask_one(app, &client, id).await;
    (client, id)
}

async fn ask_one(app: &TestApp, client: &Client, id: i64) -> Value {
    app.model.push(sql_reply("SELECT * FROM public.ord_hdr"));
    client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "all orders" })).await.ok()
}

async fn remove(client: &Client, id: i64) -> Reply {
    client.delete(&format!("/api/workspaces/{id}")).await
}

fn count(app: &TestApp, sql: &str) -> i64 {
    app.store.connect().unwrap().query_row(sql, [], |r| r.get(0)).unwrap()
}

const OF_A_WORKSPACE: [&str; 8] =
    ["workspaces", "connections", "sources", "knowledge", "catalog", "conversations", "messages", "examples"];

#[tokio::test]
async fn adm_delete_removes_every_table_row_of_the_workspace() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    let turn = ask_one(&app, &client, id).await;
    let examples = format!("/api/workspaces/{id}/examples");
    client.post(&examples, &json!({ "messageId": turn["messageId"] })).await.ok();
    let dictionary = b"table,column,description\nord_hdr,o_id,order number\n";
    client.upload(&format!("/api/workspaces/{id}/sources"), "file", "d.csv", dictionary).await.ok();
    for table in OF_A_WORKSPACE {
        assert!(count(&app, &format!("SELECT COUNT(*) FROM {table}")) > 0, "{table} has a row to lose");
    }

    assert_eq!(remove(&client, id).await.status, 204);

    for table in OF_A_WORKSPACE {
        assert_eq!(count(&app, &format!("SELECT COUNT(*) FROM {table}")), 0, "{table}");
    }
}

#[tokio::test]
async fn adm_delete_keeps_the_history_lines_and_the_name() {
    let app = TestApp::new();
    let (client, id) = with_history(&app, "a@example.com").await;
    let lines = client.get(&format!("/api/workspaces/{id}/audit")).await.ok();
    assert_eq!(lines.as_array().unwrap().len(), 1);

    assert_eq!(remove(&client, id).await.status, 204);
    let listed = client.get(DELETED).await.ok();
    let at = listed[0]["deletedAt"].as_str().unwrap();
    assert!(at.ends_with('Z'), "{at}");
    assert_eq!(listed, json!([{ "id": id, "name": "Shop", "deletedAt": at, "queries": 1 }]));
    assert_eq!(client.get(&format!("{DELETED}/{id}/audit?take=100")).await.ok(), lines);

    // Newest first; a workspace that ran nothing is not listed.
    let silent = client.new_workspace().await;
    assert_eq!(remove(&client, silent).await.status, 204);
    let next = client.new_workspace().await;
    client.put(&format!("/api/workspaces/{next}/connection"), &connection()).await.ok();
    client.send("POST", &format!("/api/workspaces/{next}/introspect"), None, Vec::new()).await.ok();
    ask_one(&app, &client, next).await;
    ask_one(&app, &client, next).await;
    assert_eq!(remove(&client, next).await.status, 204);
    let listed = client.get(DELETED).await.ok();
    let ids: Vec<_> = listed.as_array().unwrap().iter().map(|w| (w["id"].as_i64().unwrap(), w["queries"].clone())).collect();
    assert_eq!(ids, [(next, json!(2)), (id, json!(1))]);
    assert_eq!(client.get(&format!("{DELETED}/{next}/audit?take=1")).await.ok().as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn adm_delete_is_refused_while_a_question_runs() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    let other = client.new_workspace().await;
    let holds = Arc::new(Semaphore::new(0));
    app.model.state.lock().unwrap().holds = Some(holds.clone());
    let asking = client.clone();
    app.model.push(sql_reply("SELECT 1"));
    let running =
        tokio::spawn(
            async move { asking.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "all orders" })).await },
        );
    while app.model.calls() == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    // One place per user: neither the workspace that is asked nor another one of theirs goes.
    for wid in [id, other] {
        assert_eq!(status_code(&remove(&client, wid).await), (409, "BUSY".into()));
    }
    assert_eq!(count(&app, "SELECT COUNT(*) FROM workspaces"), 2);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM connections"), 1);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM deleted_workspaces"), 0);

    holds.add_permits(1);
    running.await.unwrap().ok();
    assert_eq!(remove(&client, id).await.status, 204);
}

#[tokio::test]
async fn adm_delete_of_another_accounts_workspace_is_404() {
    let app = TestApp::new();
    let (owner, mine) = app.connected("a@example.com").await;
    let (other, theirs) = app.connected("b@example.com").await;

    for (client, wid) in [(&other, mine), (&owner, theirs), (&owner, 999)] {
        assert_eq!(status_code(&remove(client, wid).await), (404, "NOT_FOUND".into()));
    }
    assert_eq!(count(&app, "SELECT COUNT(*) FROM workspaces"), 2);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM connections"), 2);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM deleted_workspaces"), 0);
}

#[tokio::test]
async fn adm_deleted_history_shows_own_lines_only() {
    let app = TestApp::new();
    let (owner, mine) = with_history(&app, "a@example.com").await;
    let (other, theirs) = with_history(&app, "b@example.com").await;
    assert_eq!(remove(&owner, mine).await.status, 204);
    assert_eq!(remove(&other, theirs).await.status, 204);

    for (client, own, not_own) in [(&owner, mine, theirs), (&other, theirs, mine)] {
        let listed = client.get(DELETED).await.ok();
        assert_eq!(listed.as_array().unwrap().len(), 1, "{listed}");
        assert_eq!(listed[0]["id"], own);
        assert_eq!(client.get(&format!("{DELETED}/{own}/audit")).await.ok().as_array().unwrap().len(), 1);
        assert_eq!(client.get(&format!("{DELETED}/{not_own}/audit")).await.ok(), json!([]));
    }
    assert_eq!(app.client().get(DELETED).await.status, 401);
    assert_eq!(app.client().get(&format!("{DELETED}/{mine}/audit")).await.status, 401);
    // Read only (S19).
    assert_eq!(owner.delete(&format!("{DELETED}/{mine}/audit")).await.status, 405);
    assert_eq!(status_code(&owner.get(&format!("{DELETED}/x/audit")).await), (404, "NOT_FOUND".into()));
}

#[tokio::test]
async fn adm_deleted_history_of_a_live_workspace_is_empty() {
    let app = TestApp::new();
    let (client, id) = with_history(&app, "a@example.com").await;

    assert_eq!(client.get(DELETED).await.ok(), json!([]));
    assert_eq!(client.get(&format!("{DELETED}/{id}/audit")).await.ok(), json!([]));
}

#[tokio::test]
async fn adm_deleted_history_covers_one_deleted_before_names_were_kept() {
    let app = TestApp::new();
    let (client, id) = with_history(&app, "a@example.com").await;
    vanish(&app, id);

    assert_eq!(client.get(DELETED).await.ok(), json!([{ "id": id, "name": null, "deletedAt": null, "queries": 1 }]));
    assert_eq!(client.get(&format!("{DELETED}/{id}/audit")).await.ok().as_array().unwrap().len(), 1);
}

// Other accounts only reach servers the first account uses (F7, N5).

const NOT_YOURS: &str = "Ask the person who installed the app to connect this server first.";

/// The connection of the tests, at another host and port.
fn at(host: &str, port: i64) -> Value {
    let mut body = connection();
    (body["host"], body["port"]) = (host.into(), port.into());
    body
}

async fn point(client: &Client, id: i64, host: &str, port: i64) -> Reply {
    client.put(&format!("/api/workspaces/{id}/connection"), &at(host, port)).await
}

fn refused_server(reply: &Reply) {
    let body = json!({ "error": { "code": "FORBIDDEN", "message": NOT_YOURS } });
    assert_eq!((reply.status.as_u16(), reply.json()), (403, body));
}

/// How often the database server was reached with a password, and what it was asked to run.
fn reached(app: &TestApp) -> (usize, usize) {
    let state = app.db.state.lock().unwrap();
    (state.secrets.len(), state.executed.len())
}

async fn owner_at(app: &TestApp, host: &str, port: i64) -> (Client, i64) {
    let owner = app.signed_in("a@example.com").await;
    let id = owner.new_workspace().await;
    point(&owner, id, host, port).await.ok();
    (owner, id)
}

#[tokio::test]
async fn adm_n5_another_account_may_use_a_server_the_owner_uses() {
    let app = TestApp::new();
    owner_at(&app, "DB.Example.com", 5432).await;
    let other = app.signed_in("b@example.com").await;
    let id = other.new_workspace().await;

    point(&other, id, " db.example.COM ", 5432).await.ok();
    other.send("POST", &format!("/api/workspaces/{id}/introspect"), None, Vec::new()).await.ok();
    ask_one(&app, &other, id).await;
}

#[tokio::test]
async fn adm_n5_another_server_is_refused_before_any_connect() {
    let app = TestApp::new();
    let owner = app.signed_in("a@example.com").await;
    let other = app.signed_in("b@example.com").await;
    let id = other.new_workspace().await;
    refused_server(&point(&other, id, "127.0.0.1", 55432).await); // the owner uses no server yet

    let mine = owner.new_workspace().await;
    point(&owner, mine, "127.0.0.1", 55432).await.ok();
    let before = reached(&app);
    for (host, port) in [("localhost", 55432), ("127.0.0.1", 55433), ("127.0.0.1.", 55432), ("10.0.0.5", 55432)] {
        refused_server(&point(&other, id, host, port).await);
    }

    assert_eq!(reached(&app), before, "no server was reached");
    assert_eq!(count(&app, &format!("SELECT COUNT(*) FROM connections WHERE workspace_id={id}")), 0);
}

#[tokio::test]
async fn adm_n5_the_owner_is_not_limited() {
    let app = TestApp::new();
    let (owner, id) = owner_at(&app, "one.example.com", 5432).await;

    point(&owner, id, "two.example.com", 6000).await.ok();
    owner.send("POST", &format!("/api/workspaces/{id}/introspect"), None, Vec::new()).await.ok();
    ask_one(&app, &owner, id).await;
}

#[tokio::test]
async fn adm_n5_a_saved_connection_is_refused_once_the_owner_no_longer_uses_the_server() {
    let app = TestApp::new();
    let (owner, mine) = owner_at(&app, "127.0.0.1", 55432).await;
    let (other, id) = app.connected("b@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    let turn = ask_one(&app, &other, id).await;
    let base = format!("/api/workspaces/{id}");

    // Changed while the question waits for the model: nothing runs.
    let holds = Arc::new(Semaphore::new(0));
    app.model.state.lock().unwrap().holds = Some(holds.clone());
    app.model.push(sql_reply("SELECT 1"));
    let (asking, url, calls) = (other.clone(), format!("{base}/ask"), app.model.calls());
    let running = tokio::spawn(async move { asking.post(&url, &json!({ "question": "again" })).await });
    while app.model.calls() == calls {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    point(&owner, mine, "elsewhere.example.com", 55432).await.ok();
    let before = reached(&app);
    holds.add_permits(1);
    refused_server(&running.await.unwrap());

    let calls = app.model.calls();
    refused_server(&other.send("POST", &format!("{base}/introspect"), None, Vec::new()).await);
    refused_server(&other.post(&format!("{base}/ask"), &json!({ "question": "all orders" })).await);
    refused_server(&other.post(&format!("{base}/run"), &json!({ "messageId": turn["messageId"], "sql": "SELECT 1" })).await);
    refused_server(&other.post(&format!("{base}/examples"), &json!({ "messageId": turn["messageId"] })).await);
    let version = other.get(&format!("{base}/knowledge")).await.ok()["version"].clone();
    let view = json!({ "version": version, "meaning": "m", "sql": "SELECT 1", "notes": [], "confirmed": false });
    refused_server(&other.put(&format!("{base}/views/v_orders"), &view).await);

    assert_eq!(reached(&app), before, "no server was reached");
    assert_eq!(app.model.calls(), calls, "and no model was asked");
    point(&owner, mine, "127.0.0.1", 55432).await.ok();
    other.send("POST", &format!("{base}/introspect"), None, Vec::new()).await.ok();
}
