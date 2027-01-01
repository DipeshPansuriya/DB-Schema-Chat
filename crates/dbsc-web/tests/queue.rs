//! One question at the model at a time (PLAN.md 11.3, step 6): who waits, who does not, and what progress says.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use dbsc_core::rusqlite::params;
use dbsc_core::{ColumnInfo, KnowledgeModel, TableInfo};
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;

type Account = (Client, i64);

/// Two accounts, each with its own connected workspace.
async fn two(app: &TestApp) -> (Account, Account) {
    app.db.state.lock().unwrap().allow_sql = true;
    (app.connected("a@example.com").await, app.connected("b@example.com").await)
}

fn ask_url(id: i64) -> String {
    format!("/api/workspaces/{id}/ask")
}

fn progress_url(id: i64) -> String {
    format!("/api/workspaces/{id}/progress")
}

/// A question that goes on while the test does something else.
fn asking((client, id): &Account, question: &str) -> JoinHandle<Value> {
    let (client, url, body) = (client.clone(), ask_url(*id), json!({ "question": question }));
    tokio::spawn(async move { client.post(&url, &body).await.ok() })
}

/// Fails in place of hanging when something that should not wait does.
async fn soon<T>(what: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(10), what).await.expect("it waited")
}

async fn progress((client, id): &Account) -> Value {
    client.get(&progress_url(*id)).await.ok()
}

async fn stage((client, id): &Account, stage: &str) -> Value {
    until(client, &progress_url(*id), |p| p["stage"] == stage).await
}

/// The next call of the model never ends; returns once this question is inside it.
async fn writing(app: &TestApp, account: &Account, question: &str) -> JoinHandle<Value> {
    app.model.state.lock().unwrap().hang = true;
    let asked = asking(account, question);
    until(&account.0, &progress_url(account.1), |p| p["stage"] == "model" && p["chars"] == 42).await;
    asked
}

/// Returns once the request is gone, as when the browser drops it.
async fn cancel(asked: JoinHandle<Value>) {
    asked.abort();
    assert!(asked.await.is_err(), "it had already ended");
}

#[tokio::test]
async fn a_second_question_waits_and_can_cancel() {
    let app = TestApp::new();
    let (a, b) = two(&app).await;
    let c = app.connected("c@example.com").await;
    let first = writing(&app, &a, "first").await;

    let second = asking(&b, "second");
    let waiting = stage(&b, "waiting").await;
    let third = asking(&c, "third");
    stage(&c, "waiting").await;

    assert_eq!(
        (waiting["running"].as_bool(), waiting["chars"].as_u64(), waiting["attempt"].as_u64()),
        (Some(true), Some(0), Some(1))
    );
    let keys: Vec<_> = waiting.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["running", "stage", "chars", "seconds", "attempt", "typicalSeconds"]);
    assert_eq!(app.model.calls(), 1);

    cancel(second).await;
    assert_eq!(progress(&b).await["running"], false);
    // A wait long enough to be seen if it were counted as the model's time.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(app.model.calls(), 1);
    app.model.push(sql_reply("SELECT 3"));
    cancel(first).await;

    let answer = soon(third).await.unwrap();
    assert_eq!(answer["status"], "answered", "{answer}");
    assert!(answer["details"]["modelMs"].as_u64().unwrap() < 300, "{answer}");
    assert_eq!(app.model.calls(), 2);
    assert!(app.model.request(1).user.contains("third"), "nothing of the cancelled one reaches the model");
    // Its account can ask again.
    app.model.push(sql_reply("SELECT 2"));
    assert_eq!(soon(asking(&b, "again")).await.unwrap()["status"], "answered");
}

#[tokio::test]
async fn an_engine_on_another_host_also_answers_one_question_at_a_time() {
    let app = TestApp::new();
    app.model.state.lock().unwrap().remote = true;
    let (a, b) = two(&app).await;
    let first = writing(&app, &a, "first").await;

    let second = asking(&b, "second");
    stage(&b, "waiting").await;
    assert_eq!(app.model.calls(), 1);
    app.model.push(sql_reply("SELECT 2"));
    cancel(first).await;
    assert_eq!(soon(second).await.unwrap()["status"], "answered");
}

#[tokio::test]
async fn cancel_frees_the_model() {
    let app = TestApp::new();
    let (a, b) = two(&app).await;
    let first = writing(&app, &a, "first").await;
    let second = asking(&b, "second");
    stage(&b, "waiting").await;
    app.model.push(sql_reply("SELECT 2"));

    cancel(first).await;

    assert_eq!(soon(second).await.unwrap()["status"], "answered");
    assert!(app.model.cancelled.load(std::sync::atomic::Ordering::SeqCst), "the engine was stopped");
}

#[tokio::test]
async fn a_repair_waits_its_turn_again() {
    let app = TestApp::new();
    let (a, b) = two(&app).await;
    // Off until the owner asks for it.
    let mut options = a.0.get("/api/ai/options").await.ok()["options"].clone();
    options["maxRepairs"] = 1.into();
    a.0.put("/api/ai/options", &options).await.ok();
    let holds = Arc::new(Semaphore::new(0));
    app.model.state.lock().unwrap().holds = Some(holds.clone());
    app.db.state.lock().unwrap().errors.push_back(db_error("no such column", None, "42703", true));
    for n in 1..=3 {
        app.model.push(sql_reply(&format!("SELECT {n}")));
    }
    let first = asking(&a, "first");
    stage(&a, "model").await;
    let second = asking(&b, "second");
    stage(&b, "waiting").await;

    holds.add_permits(1);
    until(&a.0, &progress_url(a.1), |p| p["stage"] == "waiting" && p["attempt"] == 2).await;

    assert_eq!(app.model.calls(), 2);
    assert!(app.model.request(1).user.contains("second"), "first come, first served");
    holds.add_permits(2);
    assert_eq!(soon(second).await.unwrap()["sql"], "SELECT 2");
    let repaired = soon(first).await.unwrap();
    assert_eq!((repaired["sql"].as_str(), repaired["repairs"].as_i64()), (Some("SELECT 3"), Some(1)), "{repaired}");
}

#[tokio::test]
async fn the_database_run_does_not_hold_the_model() {
    let app = TestApp::new();
    let (a, b) = two(&app).await;
    app.model.push(sql_reply("SELECT 1"));
    app.model.push(sql_reply("SELECT 2"));
    let gate = app.db.hold();
    let first = asking(&a, "first");
    app.db.until_executed(1).await;

    let answer = soon(asking(&b, "second")).await.unwrap();

    assert_eq!(answer["status"], "answered", "{answer}");
    assert_eq!(progress(&a).await["stage"], "database");
    gate.add_permits(1);
    assert_eq!(soon(first).await.unwrap()["status"], "answered");
}

#[tokio::test]
async fn a_saved_query_skips_the_queue() {
    let app = TestApp::new();
    let (a, b) = two(&app).await;
    app.model.push(sql_reply("SELECT COUNT(*) FROM public.ord_hdr"));
    let turn = soon(asking(&b, "How many orders?")).await.unwrap();
    let examples = format!("/api/workspaces/{}/examples", b.1);
    let save = json!({ "messageId": turn["messageId"] });
    assert_eq!(b.0.post(&examples, &save).await.status, 201);
    let first = writing(&app, &a, "first").await;

    let saved = soon(asking(&b, "How many orders?")).await.unwrap();
    let run = json!({ "messageId": turn["messageId"], "sql": "SELECT 1" });
    let run = soon(b.0.post(&format!("/api/workspaces/{}/run", b.1), &run)).await.ok();
    let kept = soon(b.0.post(&examples, &save)).await;
    let load = soon(b.0.post("/api/ai/load", &json!({}))).await;

    assert_eq!((saved["status"].as_str(), saved["model"].as_str()), (Some("answered"), Some("saved")), "{saved}");
    assert_eq!(run["status"], "answered");
    assert_eq!((kept.status.as_u16(), load.status.as_u16()), (201, 202));
    assert_eq!(app.model.calls(), 2);
    cancel(first).await;
}

/// Account B's question waits while account A's holds the model; then `change` is what B's owner does, and the model
/// answers both. Returns B's answer. Progress and the model's requests are as for any waiting question.
async fn changed_while_waiting(app: &TestApp, change: impl AsyncFnOnce(&Account)) -> Reply {
    let (a, b) = two(app).await;
    let holds = Arc::new(Semaphore::new(0));
    app.model.state.lock().unwrap().holds = Some(holds.clone());
    app.model.push(sql_reply("SELECT 1"));
    app.model.push(sql_reply("SELECT 2"));
    let first = asking(&a, "first");
    stage(&a, "model").await;
    let (client, url) = (b.0.clone(), ask_url(b.1));
    let second = tokio::spawn(async move { client.post(&url, &json!({ "question": "second" })).await });
    stage(&b, "waiting").await;

    change(&b).await;
    holds.add_permits(2);

    assert_eq!(soon(first).await.unwrap()["status"], "answered", "another workspace's change stops nothing");
    soon(second).await.unwrap()
}

fn ran(app: &TestApp) -> Vec<String> {
    app.db.state.lock().unwrap().executed.clone()
}

fn refused_as_changed(app: &TestApp, answer: &Reply) {
    assert_eq!((answer.status.as_u16(), answer.code().as_str()), (409, "STALE"));
    assert_eq!(
        answer.json()["error"]["message"],
        "The workspace changed while the question was being answered, so nothing was run. Ask it again."
    );
    assert_eq!(ran(app), ["SELECT 1"]);
}

#[tokio::test]
async fn a_table_hidden_while_the_ai_writes_is_not_read() {
    let app = TestApp::new();

    let answer = changed_while_waiting(&app, async |(client, id)| {
        let url = format!("/api/workspaces/{id}/knowledge");
        let mut knowledge = client.get(&url).await.ok();
        knowledge["doc"]["tables"][0]["excluded"] = true.into();
        client.put(&url, &knowledge).await.ok();
    })
    .await;

    refused_as_changed(&app, &answer);
}

#[tokio::test]
async fn a_workspace_deleted_while_the_ai_writes_runs_nothing() {
    let app = TestApp::new();

    let answer = changed_while_waiting(&app, async |(client, id)| {
        assert_eq!(client.delete(&format!("/api/workspaces/{id}")).await.status, 409);
        vanish(&app, *id);
    })
    .await;

    assert_eq!(answer.status, 404, "{}", answer.text());
    assert_eq!(ran(&app), ["SELECT 1"]);
}

#[tokio::test]
async fn settings_changed_while_the_ai_writes_stop_the_run() {
    let app = TestApp::new();

    let answer = changed_while_waiting(&app, async |(client, id)| {
        client.put(&format!("/api/workspaces/{id}/settings"), &json!({ "maxRows": 1 })).await.ok();
    })
    .await;

    refused_as_changed(&app, &answer);
}

#[tokio::test]
async fn a_connection_saved_while_the_ai_writes_stops_the_run() {
    let app = TestApp::new();

    let answer = changed_while_waiting(&app, async |(client, id)| {
        let mut other = connection();
        other["database"] = "warehouse".into();
        client.put(&format!("/api/workspaces/{id}/connection"), &other).await.ok();
        client.send("POST", &format!("/api/workspaces/{id}/introspect"), None, Vec::new()).await.ok();
    })
    .await;

    refused_as_changed(&app, &answer);
}

/// Too large to send whole, so that a question naming nothing is asked back.
fn large_schema() -> KnowledgeModel {
    let table = |name: String| TableInfo {
        schema: "public".into(),
        name,
        columns: (0..150)
            .map(|i| ColumnInfo { name: format!("c{i}"), type_name: "integer".into(), ..Default::default() })
            .collect(),
        ..Default::default()
    };
    KnowledgeModel {
        dialect: "postgres".into(),
        tables: (0..6).map(|i| table(format!("parcel_{i}"))).collect(),
        ..Default::default()
    }
}

#[tokio::test]
async fn asking_back_skips_the_queue() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().schema = Some(large_schema());
    let (a, b) = two(&app).await;
    // Connected, but the schema was never read.
    let unread = app.signed_in("c@example.com").await;
    let empty = unread.new_workspace().await;
    unread.put(&format!("/api/workspaces/{empty}/connection"), &connection()).await.ok();
    let first = writing(&app, &a, "parcel").await;

    let answer = soon(asking(&b, "qqq")).await.unwrap();
    let refused = soon(unread.post(&ask_url(empty), &json!({ "question": "parcel" }))).await;

    assert_eq!((answer["status"].as_str(), answer["question"].as_str()), (Some("clarify"), Some("What is this about?")));
    assert_eq!(refused.code(), "NO_SCHEMA");
    assert_eq!(app.model.calls(), 1);
    cancel(first).await;
}

/// A stored turn, behind the routes.
fn turn(app: &TestApp, wid: i64, model: &str, status: &str, details: Value) {
    let db = app.store.connect().unwrap();
    let cid: i64 = db
        .query_row("INSERT INTO conversations(workspace_id, title, created_at) VALUES(?1, 't', '') RETURNING id", [wid], |r| {
            r.get(0)
        })
        .unwrap();
    db.execute(
        "INSERT INTO messages(conversation_id, role, question, status, sql, explanation, assumptions_json, options_json, model, created_at, details_json)
         VALUES(?1, 'turn', 'q', ?2, '', '', '[]', '[]', ?3, '', ?4)",
        params![cid, status, model, details.to_string()],
    )
    .unwrap();
}

fn took(model_ms: u64, db_ms: u64) -> Value {
    json!({ "modelMs": model_ms, "dbMs": db_ms })
}

/// What progress says while a question of `account` is at the model.
async fn typical(app: &TestApp, account: &Account) -> u64 {
    let asked = writing(app, account, "how long").await;
    let seconds = progress(account).await["typicalSeconds"].as_u64().unwrap();
    cancel(asked).await;
    seconds
}

#[tokio::test]
async fn the_typical_time_needs_three_answers_and_is_the_middle_one() {
    let app = TestApp::new();
    let (a, b) = two(&app).await;
    let tag = dbsc_ai::catalog::models()[0].ollama.tag.clone();
    assert_eq!(typical(&app, &a).await, 0);

    turn(&app, a.1, &tag, "answered", took(4000, 500));
    turn(&app, a.1, &tag, "answered", json!({ "modelMs": 1000, "dbMs": null }));
    // None of these is an answer of the chosen model with its time.
    turn(&app, a.1, "saved", "answered", Value::Null);
    turn(&app, a.1, "another:model", "answered", took(60_000, 0));
    turn(&app, a.1, &tag, "failed", took(60_000, 0));
    turn(&app, a.1, &tag, "answered", Value::Null);
    assert_eq!(typical(&app, &a).await, 0);

    // The third one is of another workspace. Sorted 1000, 2001, 4500: the middle one, rounded up.
    turn(&app, b.1, &tag, "answered", took(2000, 1));
    assert_eq!(typical(&app, &a).await, 3);

    // Of four, the one at position 2.
    turn(&app, a.1, &tag, "answered", took(9000, 0));
    assert_eq!(typical(&app, &a).await, 5);

    // Only the last 10 count; one that waits is told the same.
    for _ in 0..10 {
        turn(&app, b.1, &tag, "answered", took(7000, 0));
    }
    let first = writing(&app, &a, "first").await;
    let second = asking(&b, "second");
    assert_eq!(stage(&b, "waiting").await["typicalSeconds"], 7);
    cancel(second).await;
    cancel(first).await;
}
