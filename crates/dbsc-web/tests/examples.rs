//! Saved queries (PLAN.md 11.3, step 5, task 2): the three routes and the saved answer of the ask path. The fake
//! database parses no SQL: what the real guard refuses is tested in `dbsc-app/tests/saved_queries.rs`.

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use chrono::{Datelike, Months, NaiveDate};
use common::*;
use dbsc_core::rusqlite::params;
use dbsc_core::*;
use serde_json::{Value, json};

const SQL: &str = "SELECT COUNT(*) FROM public.ord_hdr";
const OTHER_SQL: &str = "SELECT COUNT(o_id) FROM public.ord_hdr";
const QUESTION: &str = "How many orders?";
const NO_LONGER: &str = "A saved query for this question no longer works.";
const AS_SAVED: &str = "The query is exactly as saved. Nothing in it was updated for today.";

fn filled_in(from: &str, to: &str, saved_on: &str) -> String {
    format!(
        "Dates filled in: {from} to {to}. Nothing else in the query was updated. \
         Check the SQL. Any other date value in it is as it was on {saved_on}."
    )
}

/// The day a listed row was saved, as an answer says it.
fn day(row: &Value) -> String {
    let at = chrono::DateTime::parse_from_rfc3339(row["createdAt"].as_str().unwrap()).unwrap();
    at.with_timezone(&chrono::Local).format("%-d %b %Y").to_string()
}

async fn ready() -> (TestApp, Client, i64) {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    (app, client, id)
}

fn url(id: i64) -> String {
    format!("/api/workspaces/{id}/examples")
}

async fn ask(client: &Client, id: i64, question: &str, conversation: Option<&Value>) -> Value {
    let body = json!({ "question": question, "conversationId": conversation });
    client.post(&format!("/api/workspaces/{id}/ask"), &body).await.ok()
}

/// A first turn answered by the model with `sql`.
async fn answered(app: &TestApp, client: &Client, id: i64, question: &str, sql: &str) -> Value {
    app.model.push(sql_reply(sql));
    let answer = ask(client, id, question, None).await;
    assert_eq!(answer["status"], "answered", "{answer}");
    answer
}

async fn save(client: &Client, id: i64, turn: &Value, sql: Option<&str>) -> Reply {
    let mut body = json!({ "messageId": turn["messageId"] });
    if let Some(sql) = sql {
        body["sql"] = sql.into();
    }
    client.post(&url(id), &body).await
}

/// A question answered and marked correct.
async fn saved(app: &TestApp, client: &Client, id: i64, question: &str, sql: &str) -> Value {
    let turn = answered(app, client, id, question, sql).await;
    let reply = save(client, id, &turn, None).await;
    assert_eq!(reply.status, 201, "{}", reply.text());
    reply.json()
}

async fn list(client: &Client, id: i64) -> Vec<Value> {
    client.get(&url(id)).await.ok().as_array().unwrap().clone()
}

async fn audit(client: &Client, id: i64) -> Vec<Value> {
    client.get(&format!("/api/workspaces/{id}/audit")).await.ok().as_array().unwrap().clone()
}

fn executed(app: &TestApp) -> Vec<String> {
    app.db.state.lock().unwrap().executed.clone()
}

/// A row put into the table behind the routes.
fn insert(app: &TestApp, wid: i64, question: &str, sql: &str) {
    app.store
        .connect()
        .unwrap()
        .execute(
            "INSERT INTO examples(workspace_id, question, sql, created_at) VALUES(?1, ?2, ?3, ?4)",
            params![wid, question, sql, "2026-12-01T00:00:00Z"],
        )
        .unwrap();
}

/// 422 `NOT_SAVEABLE`, and its reason.
fn refused(reply: &Reply) -> String {
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NOT_SAVEABLE"), "{}", reply.text());
    reply.json()["error"]["message"].as_str().unwrap().to_string()
}

/// The first day of the month `back` months before this one.
fn month_start(back: u32) -> NaiveDate {
    let today = chrono::Local::now().date_naive();
    today.with_day(1).unwrap().checked_sub_months(Months::new(back)).unwrap()
}

fn between(from: &str, next: &str) -> String {
    format!("SELECT COUNT(*) FROM public.ord_hdr WHERE o_dt >= '{from}' AND o_dt < '{next}'")
}

fn last_month_sql() -> String {
    between(&month_start(1).to_string(), &month_start(0).to_string())
}

/// What the requests were before saved queries existed: captured from the code at a478f21.
#[tokio::test]
async fn without_saved_questions_the_prompt_is_unchanged() {
    let (app, client, id) = ready().await;
    // In the second round another question is saved; it must change nothing either.
    for round in 0..2 {
        let before = app.model.calls();
        let first = answered(&app, &client, id, "How many orders last month?", "SELECT 1").await;
        app.model.push(sql_reply("SELECT 2"));
        ask(&client, id, "and by day?", Some(&first["conversationId"])).await;

        let today = chrono::Local::now().format("%Y-%m-%d");
        let users = [
            format!("Today is {today}.\nQuestion: How many orders last month?"),
            format!(
                "Today is {today}.\nEarlier question: How many orders last month?\nEarlier SQL: SELECT 1\nQuestion: and by day?"
            ),
        ];
        for (i, user) in users.iter().enumerate() {
            let request = app.model.request(before + i);
            let rules = dbsc_knowledge::prompts::rules("PostgreSQL", DbKind::Postgres.prompt_rules(), profile(), false);
            assert_eq!(request.system, [rules, "<schema>\ntable public.ord_hdr\n  o_id integer pk\n</schema>".to_string()]);
            assert_eq!(&request.user, user, "round {round}");
        }
        assert_eq!(app.model.calls(), before + 2);
        insert(&app, id, "Which customers are new?", "SELECT 3");
    }
}

#[tokio::test]
async fn a_saved_question_runs_without_the_model() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;

    let reply = save(&client, id, &turn, None).await;
    assert_eq!(reply.status, 201, "{}", reply.text());
    let row = reply.json();
    assert_eq!(row, json!({ "id": row["id"], "question": QUESTION, "period": null, "replaced": false }));
    assert!(!reply.text().contains("SECRET-ROW-VALUE"));

    let listed = list(&client, id).await;
    let expected = json!({ "id": row["id"], "question": QUESTION, "sql": SQL, "period": null,
        "createdAt": listed[0]["createdAt"], "problem": null });
    assert_eq!(listed, [expected]);
    assert!(listed[0]["createdAt"].as_str().unwrap().ends_with('Z'));

    let answer = ask(&client, id, "  how many ORDERS ", None).await;

    assert_eq!(app.model.calls(), 1);
    assert_eq!(answer["status"], "answered", "{answer}");
    assert_eq!((answer["model"].as_str(), answer["sql"].as_str()), (Some("saved"), Some(SQL)));
    assert_eq!(answer["explanation"], format!("Saved answer from {}. The question then was: {QUESTION}", day(&listed[0])));
    assert_eq!((&answer["assumptions"], &answer["details"], &answer["repairs"]), (&json!([AS_SAVED]), &Value::Null, &json!(0)));
    assert_eq!(answer["rows"], json!([["SECRET-ROW-VALUE"]]));
    assert_eq!(executed(&app), [SQL, SQL, SQL]);
    // The turn is stored like any other.
    let stored = client.get(&format!("/api/workspaces/{id}/conversations/{}", answer["conversationId"])).await.ok();
    assert_eq!(stored[0]["messageId"], answer["messageId"]);
    for field in ["status", "sql", "explanation", "assumptions", "model", "details"] {
        assert_eq!(stored[0][field], answer[field], "{field}");
    }

    // Also a later turn of a conversation.
    let again = ask(&client, id, QUESTION, Some(&answer["conversationId"])).await;
    assert_eq!((again["model"].as_str(), app.model.calls()), (Some("saved"), 1));

    assert_eq!(client.delete(&format!("{}/{}", url(id), row["id"])).await.status, 204);
    assert!(list(&client, id).await.is_empty());
    assert_eq!(client.delete(&format!("{}/{}", url(id), row["id"])).await.status, 404);
    assert_eq!(client.delete(&format!("{}/abc", url(id))).await.status, 404);
    app.model.push(sql_reply(SQL));
    ask(&client, id, QUESTION, None).await;
    assert_eq!(app.model.calls(), 2);
}

#[tokio::test]
async fn a_saved_question_is_asked_for_another_month() {
    let (app, client, id) = ready().await;
    let row = saved(&app, &client, id, "How many orders last month?", &last_month_sql()).await;
    assert_eq!(row["period"], "month");
    assert_eq!(list(&client, id).await[0]["sql"], between("{from}", "{next}"));

    let answer = ask(&client, id, "how many orders in March 2025", None).await;

    assert_eq!(app.model.calls(), 1);
    assert_eq!(answer["sql"], between("2025-03-01", "2025-04-01"));
    let then = day(&list(&client, id).await[0]);
    assert_eq!(answer["assumptions"], json!([filled_in("2025-03-01", "2025-03-31", &then)]));
    assert_eq!(answer["explanation"], format!("Saved answer from {then}. The question then was: How many orders last month?"));
}

#[tokio::test]
async fn a_saved_question_works_with_the_engine_off() {
    let (app, client, id) = ready().await;
    saved(&app, &client, id, QUESTION, SQL).await;
    app.model.state.lock().unwrap().running = false;

    let answer = ask(&client, id, QUESTION, None).await;
    assert_eq!((answer["status"].as_str(), answer["model"].as_str()), (Some("answered"), Some("saved")));

    let other = client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "Other?" })).await;
    assert_eq!((other.status.as_u16(), other.code().as_str()), (502, "ENGINE_NOT_RUNNING"));
}

#[tokio::test]
async fn a_later_turn_cannot_be_saved() {
    let (app, client, id) = ready().await;
    let first = answered(&app, &client, id, QUESTION, SQL).await;
    app.model.push(sql_reply(SQL));
    let second = ask(&client, id, "and by day?", Some(&first["conversationId"])).await;

    assert!(refused(&save(&client, id, &second, None).await).contains("first"));
    assert!(refused(&save(&client, id, &second, Some(SQL)).await).contains("first"));
    assert!(list(&client, id).await.is_empty());
    let missing = client.post(&url(id), &json!({ "messageId": 9999 })).await;
    assert_eq!(missing.status, 404);
    assert_eq!(client.post(&url(id), &json!([])).await.status, 400);
}

#[tokio::test]
async fn an_edited_sql_is_saved_after_it_ran() {
    let (app, client, id) = ready().await;
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("No."));
    app.model.push(sql_reply(SQL));
    let turn = ask(&client, id, QUESTION, None).await;
    assert_eq!(turn["status"], "blocked");
    // Without edited SQL, only an answered turn is saved.
    assert!(refused(&save(&client, id, &turn, None).await).contains("answered"));
    assert!(executed(&app).is_empty());

    let reply = save(&client, id, &turn, Some(&format!("  {OTHER_SQL}\n"))).await;

    assert_eq!(reply.status, 201, "{}", reply.text());
    assert_eq!(executed(&app), [OTHER_SQL]);
    assert_eq!(list(&client, id).await[0]["sql"], OTHER_SQL);
    assert_eq!(ask(&client, id, QUESTION, None).await["sql"], OTHER_SQL);
}

#[tokio::test]
async fn a_failed_edit_saves_nothing() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;

    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("Only one SELECT."));
    assert_eq!(refused(&save(&client, id, &turn, Some(OTHER_SQL)).await), "Only one SELECT.");
    app.db.state.lock().unwrap().errors.push_back(db_error("The database returned error 42703.", Some("no x"), "42703", true));
    assert!(refused(&save(&client, id, &turn, Some(OTHER_SQL)).await).contains("42703"));
    let long = format!("SELECT '{}'", "x".repeat(GuardLimits::default().max_sql_length));
    for sql in ["", "  ", long.as_str()] {
        refused(&save(&client, id, &turn, Some(sql)).await);
    }
    // Fixed dates behind a relative question: the SQL runs, and is still not kept.
    let dated = answered(&app, &client, id, "Orders today?", SQL).await;
    assert_eq!(
        refused(&save(&client, id, &dated, Some("SELECT 1 WHERE d = '2026-01-01'")).await),
        "This answer holds fixed dates that would be wrong later. Ask again with the month and year, then save that answer."
    );
    assert!(list(&client, id).await.is_empty());

    app.store.connect().unwrap().execute("DELETE FROM connections WHERE workspace_id=?1", [id]).unwrap();
    let reply = save(&client, id, &turn, None).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_CONNECTION"));
}

#[tokio::test]
async fn one_running_save_or_ask_per_user() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;
    insert(&app, id, "slow one", SQL);
    app.db.state.lock().unwrap().hang = true;
    let other = client.clone();
    let running = tokio::spawn(async move { ask(&other, id, "slow one", None).await });
    for _ in 0..200 {
        if executed(&app).len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let progress = client.get(&format!("/api/workspaces/{id}/progress")).await.ok();
    assert_eq!(progress["stage"], "database");

    let saving = save(&client, id, &turn, None).await;
    assert_eq!((saving.status.as_u16(), saving.code().as_str()), (409, "BUSY"));
    let asking = client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "slow one" })).await;
    assert_eq!((asking.status.as_u16(), asking.code().as_str()), (409, "BUSY"));
    running.abort();
    let _ = running.await;
    assert!(app.db.dropped.load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_reply_to_a_question_of_the_app_is_not_matched() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;
    assert_eq!(save(&client, id, &turn, None).await.status, 201);
    app.store
        .connect()
        .unwrap()
        .execute("UPDATE messages SET status='clarify', sql='' WHERE id=?1", [turn["messageId"].as_i64().unwrap()])
        .unwrap();
    app.model.push(sql_reply(OTHER_SQL));

    let answer = ask(&client, id, QUESTION, Some(&turn["conversationId"])).await;

    assert_eq!((app.model.calls(), answer["sql"].as_str()), (2, Some(OTHER_SQL)));
    assert_eq!(answer["assumptions"], json!([]));
}

#[tokio::test]
async fn another_user_gets_404_for_examples() {
    let (app, client, id) = ready().await;
    let row = saved(&app, &client, id, QUESTION, SQL).await;
    let turn = answered(&app, &client, id, "Other?", SQL).await;
    let other = app.signed_in("b@example.com").await;
    let theirs = other.new_workspace().await;

    // Neither way round; `client` is the first account, which has no extra right.
    for (who, wid) in [(&other, id), (&client, theirs)] {
        assert_eq!(who.get(&url(wid)).await.status, 404);
        assert_eq!(save(who, wid, &turn, None).await.status, 404);
        assert_eq!(who.delete(&format!("{}/{}", url(wid), row["id"])).await.status, 404);
    }
    assert_eq!(app.client().get(&url(id)).await.status, 401);
    assert_eq!(list(&client, id).await.len(), 1);
}

#[tokio::test]
async fn another_workspace_cannot_read_it() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;
    assert_eq!(save(&client, id, &turn, None).await.status, 201);
    let second = client.new_workspace().await;
    client.put(&format!("/api/workspaces/{second}/connection"), &connection()).await.ok();
    client.send("POST", &format!("/api/workspaces/{second}/introspect"), None, Vec::new()).await.ok();

    assert!(list(&client, second).await.is_empty());
    assert_eq!(save(&client, second, &turn, Some(SQL)).await.status, 404);
    let answer = answered(&app, &client, second, QUESTION, OTHER_SQL).await;
    assert_ne!(answer["model"], "saved");
    assert_eq!(app.model.calls(), 2);
}

#[tokio::test]
async fn deleting_another_workspaces_id_is_404() {
    let (app, client, id) = ready().await;
    let row = saved(&app, &client, id, QUESTION, SQL).await;
    let second = client.new_workspace().await;

    assert_eq!(client.delete(&format!("{}/{}", url(second), row["id"])).await.status, 404);
    assert_eq!(list(&client, id).await.len(), 1);
}

#[tokio::test]
async fn the_101st_saved_question_is_refused() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;
    for i in 0..100 {
        insert(&app, id, &format!("question {i}"), SQL);
    }
    let runs = executed(&app).len();

    assert!(refused(&save(&client, id, &turn, None).await).contains("100"));
    assert_eq!(executed(&app).len(), runs, "nothing is run");
    // A question already there is replaced.
    let known = answered(&app, &client, id, "Question 7", SQL).await;
    assert_eq!(known["model"], "saved", "it is answered from the table");
    assert_eq!(save(&client, id, &known, Some(OTHER_SQL)).await.status, 201);
    assert_eq!(list(&client, id).await.len(), 100);
}

#[tokio::test]
async fn saving_the_same_question_replaces_it() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;
    assert_eq!(save(&client, id, &turn, None).await.status, 201);
    saved(&app, &client, id, "Orders by day?", SQL).await;
    assert_eq!(save(&client, id, &turn, Some(OTHER_SQL)).await.status, 201);

    let rows = list(&client, id).await;

    let shown: Vec<_> = rows.iter().map(|r| (r["question"].as_str().unwrap(), r["sql"].as_str().unwrap())).collect();
    assert_eq!(shown, [(QUESTION, OTHER_SQL), ("Orders by day?", SQL)], "the newest mark wins and is first");
}

#[tokio::test]
async fn exact_words_are_looked_at_before_templates_and_newest_first() {
    let (app, client, id) = ready().await;
    insert(&app, id, "orders last month", "SELECT 'old words'");
    insert(&app, id, "orders last month", "SELECT 'new words'");
    insert(&app, id, "orders last month", &between("{from}", "{next}"));

    let answer = ask(&client, id, "Orders last month", None).await;
    assert_eq!(answer["sql"], "SELECT 'new words'");
    let march = ask(&client, id, "Orders in March 2025", None).await;
    assert_eq!(march["sql"], between("2025-03-01", "2025-04-01"));
}

#[tokio::test]
async fn a_saved_query_is_guarded_on_every_run() {
    let (app, client, id) = ready().await;
    saved(&app, &client, id, QUESTION, SQL).await;
    for _ in 0..2 {
        app.db.state.lock().unwrap().last_allowed = None;
        ask(&client, id, QUESTION, None).await;
        let allowed = app.db.state.lock().unwrap().last_allowed.clone().unwrap();
        assert_eq!(allowed.tables, ["public.ord_hdr"]);
    }
    // The account is checked too: with a right to write, nothing runs and no model is asked.
    let runs = executed(&app).len();
    app.db.state.lock().unwrap().rights = vec!["INSERT".into()];
    let answer = ask(&client, id, QUESTION, None).await;
    assert_eq!((answer["status"].as_str(), answer["model"].as_str()), (Some("failed"), Some("saved")));
    assert_eq!((executed(&app).len(), app.model.calls()), (runs, 1));
}

#[tokio::test]
async fn a_refused_saved_query_goes_to_the_model() {
    let (app, client, id) = ready().await;
    saved(&app, &client, id, QUESTION, SQL).await;
    let first_call = app.model.request(0);

    // Refused by the guard, then an error the SQL caused.
    let caused = db_error("The database returned error 42703.", None, "42703", true);
    for (call, error) in [None, Some(caused)].into_iter().enumerate() {
        {
            let mut db = app.db.state.lock().unwrap();
            match error {
                Some(error) => db.errors.push_back(error),
                None => db.verdicts.push_back(Rejection::new("Not allowed.")),
            }
        }
        app.model.push(sql_reply(OTHER_SQL));

        let answer = ask(&client, id, QUESTION, None).await;

        assert_eq!(app.model.calls(), call + 2);
        assert_eq!((answer["status"].as_str(), answer["sql"].as_str()), (Some("answered"), Some(OTHER_SQL)), "{answer}");
        assert_ne!(answer["model"], "saved");
        assert_eq!(answer["assumptions"], json!([NO_LONGER]));
        assert!(!answer["details"].is_null());
        // The model is asked as if nothing was saved.
        let request = app.model.request(call + 1);
        assert_eq!((request.system, request.user), (first_call.system.clone(), first_call.user.clone()));
        let stored = client.get(&format!("/api/workspaces/{id}/conversations/{}", answer["conversationId"])).await.ok();
        assert_eq!(stored.as_array().unwrap().len(), 1);
        assert_eq!(stored[0]["assumptions"], json!([NO_LONGER]));
    }

    // Also when the model cannot answer.
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("Not allowed."));
    app.model.push(cannot_reply("No."));
    let answer = ask(&client, id, QUESTION, None).await;
    assert_eq!((answer["status"].as_str(), &answer["assumptions"]), (Some("cannot_answer"), &json!([NO_LONGER])));
}

#[tokio::test]
async fn a_changed_schema_shows_the_failure() {
    let (app, client, id) = ready().await;
    saved(&app, &client, id, QUESTION, SQL).await;
    for error in [
        db_error(SCHEMA_CHANGED, None, "", false),
        db_error("The query ran longer than the time limit of 30 seconds.", None, "57014", false),
        db_error("Could not reach the database.", None, "", false),
        db_error("The database returned error 42501.", Some("permission denied"), "42501", false),
    ] {
        let message = error.message.clone();
        app.db.state.lock().unwrap().errors.push_back(error);

        let answer = ask(&client, id, QUESTION, None).await;

        assert_eq!((answer["status"].as_str(), answer["model"].as_str()), (Some("failed"), Some("saved")), "{answer}");
        assert!(answer["reason"].as_str().unwrap().contains(&message), "{answer}");
        assert_eq!((&answer["explanation"], &answer["assumptions"]), (&json!(""), &json!([])));
        assert_eq!(app.model.calls(), 1);
    }
}

#[tokio::test]
async fn a_saved_run_is_logged() {
    let (app, client, id) = ready().await;
    saved(&app, &client, id, QUESTION, SQL).await;
    ask(&client, id, QUESTION, None).await;
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("Not allowed."));
    app.model.push(sql_reply(OTHER_SQL));
    ask(&client, id, QUESTION, None).await;
    let lines = audit(&client, id).await;

    list(&client, id).await;

    assert_eq!(audit(&client, id).await.len(), lines.len(), "listing runs nothing and writes no line");
    let shown: Vec<_> = lines
        .iter()
        .rev()
        .map(|l| (l["sql"].as_str().unwrap(), l["verdict"].as_str().unwrap(), l["model"].as_str().unwrap().to_string()))
        .collect();
    let tag = shown[0].2.clone();
    assert!(!tag.is_empty() && tag != "saved", "{tag}");
    assert_eq!(
        shown,
        [
            (SQL, "allowed", tag.clone()),
            (SQL, "allowed", String::new()),
            (SQL, "allowed", "saved".into()),
            (SQL, "blocked", "saved".into()),
            (OTHER_SQL, "allowed", tag),
        ]
    );
}

#[tokio::test]
async fn a_follow_up_after_a_saved_answer_sends_its_sql() {
    let (app, client, id) = ready().await;
    saved(&app, &client, id, "How many orders last month?", &last_month_sql()).await;
    let answer = ask(&client, id, "How many orders in March 2025?", None).await;
    app.model.push(sql_reply(SQL));

    ask(&client, id, "and by day?", Some(&answer["conversationId"])).await;

    let user = app.model.request(1).user;
    let march = between("2025-03-01", "2025-04-01");
    let earlier = format!("Earlier question: How many orders in March 2025?\nEarlier SQL: {march}");
    assert!(user.contains(&earlier), "{user}");
}

#[tokio::test]
async fn a_view_turn_cannot_be_saved() {
    let app = TestApp::with_views();
    let (client, id) = app.connected("a@example.com").await;
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        db.columns = Some(vec![QueryColumn { name: "order_no".into(), type_name: "int4".into() }]);
    }
    let version = client.get(&format!("/api/workspaces/{id}/knowledge")).await.ok()["version"].clone();
    let view = json!({ "version": version, "meaning": "Orders", "sql": "SELECT o_id AS order_no FROM public.ord_hdr",
        "notes": [], "columns": [], "confirmed": true });
    client.put(&format!("/api/workspaces/{id}/views/v_orders"), &view).await.ok();
    let turn = answered(&app, &client, id, QUESTION, "SELECT COUNT(*) FROM v_orders").await;
    assert!(!turn["details"]["modelSql"].is_null(), "{turn}");
    let runs = executed(&app).len();

    for sql in [None, Some(SQL)] {
        assert!(refused(&save(&client, id, &turn, sql).await).contains("view"));
    }
    assert!(list(&client, id).await.is_empty());
    assert_eq!(executed(&app).len(), runs);
}

#[tokio::test]
async fn the_list_says_why_a_saved_query_no_longer_passes() {
    let (app, client, id) = ready().await;
    saved(&app, &client, id, "How many orders last month?", &last_month_sql()).await;
    let runs = executed(&app).len();
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("Column o_dt is not allowed."));

    let rows = list(&client, id).await;

    assert_eq!((rows[0]["problem"].as_str(), rows[0]["period"].as_str()), (Some("Column o_dt is not allowed."), Some("month")));
    assert_eq!(list(&client, id).await[0]["problem"], Value::Null);
    // Guarded with this month's dates, and nothing runs.
    app.db.state.lock().unwrap().refused_word = Some("{from}");
    assert_eq!(list(&client, id).await[0]["problem"], Value::Null);
    assert_eq!(executed(&app).len(), runs);
    // Without a connection the stored schema is checked against (ADR 0006, section 3); without one, nothing is.
    app.store.connect().unwrap().execute("DELETE FROM connections WHERE workspace_id=?1", [id]).unwrap();
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("No."));
    assert_eq!(list(&client, id).await[0]["problem"], "No.");
    app.store.connect().unwrap().execute("DELETE FROM catalog WHERE workspace_id=?1", [id]).unwrap();
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("No."));
    assert_eq!(list(&client, id).await[0]["problem"], Value::Null);
}

/// F-3, the reviewer's input: a saved question is asked and the connection is closed while the database works.
#[tokio::test]
async fn a_dropped_saved_run_leaves_a_line() {
    let (app, client, id) = ready().await;
    insert(&app, id, QUESTION, SQL);
    app.db.state.lock().unwrap().hang = true;
    let other = client.clone();
    let running = tokio::spawn(async move { ask(&other, id, QUESTION, None).await });
    app.db.until_executed(1).await;

    running.abort();
    let _ = running.await;

    assert!(app.db.dropped.load(Ordering::SeqCst));
    let lines = audit(&client, id).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!((lines[0]["verdict"].as_str(), lines[0]["model"].as_str()), (Some("cancelled"), Some("saved")));
    assert_eq!(lines[0]["sql"], SQL);
}

/// F-5, the reviewer's input: a save is still running while its workspace goes away and another user makes one.
#[tokio::test]
async fn a_late_save_is_not_stored() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;
    let gate = app.db.hold();
    let other = client.clone();
    let saving = tokio::spawn(async move { save(&other, id, &turn, None).await });
    app.db.until_executed(2).await;

    vanish(&app, id);
    let second = app.signed_in("b@example.com").await;
    let theirs = second.new_workspace().await;
    gate.add_permits(1);

    assert_eq!(saving.await.unwrap().status, 404);
    assert!(list(&second, theirs).await.is_empty());
    let rows: i64 = app.store.connect().unwrap().query_row("SELECT COUNT(*) FROM examples", [], |r| r.get(0)).unwrap();
    assert_eq!(rows, 0);
}

#[tokio::test]
async fn a_saved_answer_says_when_it_was_saved() {
    let (app, client, id) = ready().await;
    // Noon UTC: the same day in every zone of the test computers. A day below 10 has no leading zero.
    let db = app.store.connect().unwrap();
    for (question, at) in [("Orders?", "2026-03-05T12:00:00.0000000Z"), ("Lines?", "2025-11-23T12:00:00Z")] {
        let row = params![id, question, SQL, at];
        db.execute("INSERT INTO examples(workspace_id, question, sql, created_at) VALUES(?1, ?2, ?3, ?4)", row).unwrap();
    }

    // Asked in other letters: the answer names the question as it was saved.
    for (asked, date, saved) in [("orders", "5 Mar 2026", "Orders?"), ("LINES", "23 Nov 2025", "Lines?")] {
        let answer = ask(&client, id, asked, None).await;
        assert_eq!(answer["explanation"], format!("Saved answer from {date}. The question then was: {saved}"));
        assert_eq!(answer["assumptions"], json!([AS_SAVED]));
    }
}

#[tokio::test]
async fn a_pattern_answer_names_only_the_dates_filled_in() {
    let (app, client, id) = ready().await;
    insert(&app, id, "How many orders last month?", &between("{from}", "{next}"));

    // Also for the words it was saved with: the month is the one before today's.
    let answer = ask(&client, id, "How many orders last month?", None).await;
    let (first, last) = (month_start(1), month_start(0).pred_opt().unwrap());
    let then = day(&list(&client, id).await[0]);
    assert_eq!(then, "1 Dec 2026");
    assert_eq!(answer["assumptions"], json!([filled_in(&first.to_string(), &last.to_string(), &then)]));
    let explanation = answer["explanation"].as_str().unwrap();
    assert!(!explanation.contains("Period") && !explanation.contains("correct"), "{explanation}");
    let stored = client.get(&format!("/api/workspaces/{id}/conversations/{}", answer["conversationId"])).await.ok();
    assert_eq!((&stored[0]["explanation"], &stored[0]["assumptions"]), (&answer["explanation"], &answer["assumptions"]));
}

#[tokio::test]
async fn a_save_whose_write_fails_is_an_error_and_stores_nothing() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;
    let db = app.store.connect().unwrap();
    // The insert fails at once, and then only when the transaction is committed.
    let at_once = "CREATE TRIGGER boom AFTER INSERT ON examples BEGIN SELECT RAISE(ABORT, 'full'); END;";
    let at_commit = "DROP TRIGGER boom;
        CREATE TABLE p(id INTEGER PRIMARY KEY);
        CREATE TABLE ch(x INTEGER REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED);
        CREATE TRIGGER boom AFTER INSERT ON examples BEGIN INSERT INTO ch VALUES(1); END;";
    for failure in [at_once, at_commit] {
        db.execute_batch(failure).unwrap();

        assert_eq!(save(&client, id, &turn, None).await.status, 500, "{failure}");
        assert!(list(&client, id).await.is_empty(), "{failure}");
    }
}

#[tokio::test]
async fn saving_the_same_question_says_it_replaced() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;
    let replaced = async |sql: Option<&str>| save(&client, id, &turn, sql).await.ok()["replaced"].clone();

    assert_eq!(replaced(None).await, false);
    assert_eq!(replaced(Some(OTHER_SQL)).await, true);
    assert_eq!(saved(&app, &client, id, "Orders by day?", SQL).await["replaced"], false);
}

// A question saved with SQL the person wrote, with no turn and no model (ADR 0005, phase A).

async fn save_typed(client: &Client, id: i64, question: &str, sql: &str) -> Reply {
    client.post(&url(id), &json!({ "question": question, "sql": sql })).await
}

fn invalid(reply: &Reply) -> String {
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (400, "INVALID"), "{}", reply.text());
    reply.json()["error"]["message"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn a_typed_question_is_saved_and_answered_with_no_engine() {
    let (app, client, id) = ready().await;
    app.model.state.lock().unwrap().running = false;
    app.model.uninstall();

    let reply = save_typed(&client, id, &format!("  {QUESTION}\n"), &format!(" {SQL}\n")).await;

    assert_eq!(reply.status, 201, "{}", reply.text());
    let row = reply.json();
    assert_eq!(row, json!({ "id": row["id"], "question": QUESTION, "period": null, "replaced": false }));
    assert!(!reply.text().contains("SECRET-ROW-VALUE"));
    assert_eq!(executed(&app), [SQL]);
    let lines = audit(&client, id).await;
    assert_eq!((lines[0]["verdict"].as_str(), lines[0]["model"].as_str()), (Some("allowed"), Some("")), "{lines:?}");
    let listed = list(&client, id).await;
    assert_eq!((listed[0]["sql"].as_str(), &listed[0]["problem"]), (Some(SQL), &Value::Null));

    let answer = ask(&client, id, "how many orders", None).await;

    assert_eq!((answer["status"].as_str(), answer["model"].as_str()), (Some("answered"), Some("saved")), "{answer}");
    assert_eq!((answer["sql"].as_str(), app.model.calls()), (Some(SQL), 0));
    assert_eq!(answer["explanation"], format!("Saved answer from {}. The question then was: {QUESTION}", day(&listed[0])));
}

#[tokio::test]
async fn a_typed_question_about_a_period_counts_it_from_today() {
    let (_app, client, id) = ready().await;

    let row = save_typed(&client, id, "How many orders last month?", &last_month_sql()).await.ok();

    assert_eq!(row["period"], "month");
    assert_eq!(list(&client, id).await[0]["sql"], between("{from}", "{next}"));
    let march = ask(&client, id, "how many orders in March 2025", None).await;
    assert_eq!(march["sql"], between("2025-03-01", "2025-04-01"));
}

#[tokio::test]
async fn a_typed_question_replaces_the_same_question() {
    let (app, client, id) = ready().await;
    saved(&app, &client, id, QUESTION, SQL).await;

    let reply = save_typed(&client, id, "how many ORDERS", OTHER_SQL).await.ok();

    assert_eq!(reply["replaced"], true);
    let rows = list(&client, id).await;
    assert_eq!((rows.len(), rows[0]["sql"].as_str()), (1, Some(OTHER_SQL)));
}

#[tokio::test]
async fn a_save_needs_a_message_or_a_question_and_not_both() {
    let (app, client, id) = ready().await;
    let turn = answered(&app, &client, id, QUESTION, SQL).await;
    let both = json!({ "messageId": turn["messageId"], "question": QUESTION, "sql": SQL });
    let neither = [json!({}), json!({ "sql": SQL }), json!({ "question": null, "messageId": null })];

    for body in neither.iter().chain([&both]) {
        let message = invalid(&client.post(&url(id), body).await);
        assert!(message.contains("messageId") && message.contains("question"), "{body}: {message}");
    }
    assert!(list(&client, id).await.is_empty());
    assert_eq!(executed(&app), [SQL], "only the question's own run");
}

#[tokio::test]
async fn a_typed_question_has_the_limits_of_an_asked_one() {
    let (app, client, id) = ready().await;
    for question in ["", "  \n ", &"x".repeat(2001), &"\u{1F600}".repeat(1001)] {
        let asked = client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": question })).await;
        assert_eq!(invalid(&save_typed(&client, id, question, SQL).await), invalid(&asked));
    }
    // Stored, it could never be asked again.
    assert!(refused(&save_typed(&client, id, " ?!. ", SQL).await).contains("word"));
    assert!(executed(&app).is_empty());
    assert!(list(&client, id).await.is_empty());

    assert_eq!(save_typed(&client, id, &"x".repeat(2000), SQL).await.status, 201);
}

#[tokio::test]
async fn a_typed_question_whose_sql_is_refused_is_not_stored() {
    let (app, client, id) = ready().await;

    refused(&client.post(&url(id), &json!({ "question": QUESTION })).await);
    let long = format!("SELECT '{}'", "x".repeat(GuardLimits::default().max_sql_length));
    for sql in ["", "  ", long.as_str()] {
        refused(&save_typed(&client, id, QUESTION, sql).await);
    }
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("Only one SELECT."));
    assert_eq!(refused(&save_typed(&client, id, QUESTION, SQL).await), "Only one SELECT.");
    assert!(executed(&app).is_empty());
    app.db.state.lock().unwrap().errors.push_back(db_error("The database returned error 42703.", Some("no x"), "42703", true));
    assert!(refused(&save_typed(&client, id, QUESTION, SQL).await).contains("42703"));
    app.db.state.lock().unwrap().rights = vec!["INSERT".into()];
    assert!(refused(&save_typed(&client, id, QUESTION, SQL).await).contains("INSERT"));
    app.db.state.lock().unwrap().rights.clear();
    assert!(refused(&save_typed(&client, id, "Orders today?", "SELECT 1 WHERE d = '2026-01-01'").await).contains("fixed dates"));
    assert!(list(&client, id).await.is_empty());
}

#[tokio::test]
async fn a_typed_question_needs_a_connection_a_schema_and_room() {
    let (app, client, id) = ready().await;
    let bare = client.new_workspace().await;
    let reply = save_typed(&client, bare, QUESTION, SQL).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_CONNECTION"));
    client.put(&format!("/api/workspaces/{bare}/connection"), &connection()).await.ok();
    let reply = save_typed(&client, bare, QUESTION, SQL).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_SCHEMA"));

    for i in 0..100 {
        insert(&app, id, &format!("question {i}"), SQL);
    }
    assert!(refused(&save_typed(&client, id, QUESTION, SQL).await).contains("100"));
    assert!(executed(&app).is_empty());
    assert_eq!(save_typed(&client, id, "Question 7", OTHER_SQL).await.status, 201);
}

#[tokio::test]
async fn a_typed_save_waits_its_turn() {
    let (app, client, id) = ready().await;
    app.db.state.lock().unwrap().hang = true;
    let other = client.clone();
    let running = tokio::spawn(async move { save_typed(&other, id, QUESTION, SQL).await.status });
    app.db.until_executed(1).await;

    let second = save_typed(&client, id, "Other?", SQL).await;

    assert_eq!((second.status.as_u16(), second.code().as_str()), (409, "BUSY"));
    running.abort();
    let _ = running.await;
    assert!(list(&client, id).await.is_empty());
}

#[tokio::test]
async fn a_typed_save_reaches_only_the_accounts_own_workspace_and_an_allowed_server() {
    let (app, client, id) = ready().await;
    let (other, theirs) = app.connected("b@example.com").await;
    let fresh = app.signed_in("c@example.com").await;

    assert_eq!(save_typed(&other, id, QUESTION, SQL).await.status, 404);
    assert_eq!(save_typed(&client, theirs, QUESTION, SQL).await.status, 404);
    assert_eq!(save_typed(&fresh, id, QUESTION, SQL).await.status, 404);
    assert_eq!(save_typed(&app.client(), id, QUESTION, SQL).await.status, 401);
    // The first account no longer uses the server.
    app.store.connect().unwrap().execute("DELETE FROM connections WHERE workspace_id=?1", [id]).unwrap();
    let reply = save_typed(&other, theirs, QUESTION, SQL).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (403, "FORBIDDEN"));
    assert!(executed(&app).is_empty());
    assert!(list(&other, theirs).await.is_empty());
}

// ---------------------------------------------------------------- the saved-questions check queue (hosted review R-1)

/// Sends `count` requests for the list and gives each the time to reach its wait.
async fn ask_for_the_list(client: &Client, id: i64, count: usize) -> Vec<tokio::task::JoinHandle<Reply>> {
    let mut running = Vec::new();
    for _ in 0..count {
        let (client, url) = (client.clone(), url(id));
        running.push(tokio::spawn(async move { client.get(&url).await }));
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    running
}

#[tokio::test]
async fn a_request_for_the_list_loads_nothing_while_it_waits_and_few_may_wait() {
    let (app, client, id) = ready().await;
    client.post(&url(id), &json!({ "question": QUESTION, "sql": SQL })).await.ok();
    let checked = app.db.checks.load(Ordering::SeqCst);
    app.db.hold_checks.store(true, Ordering::SeqCst);
    let running = ask_for_the_list(&client, id, 4).await;
    assert_eq!(app.db.checks.load(Ordering::SeqCst) - checked, 2, "two are checked at once, the others wait");

    let refused = client.get(&url(id)).await;
    assert_eq!((refused.status.as_u16(), refused.code().as_str()), (429, "TOO_MANY"));

    // What is deleted now is not in the answers of those that waited: they had not loaded it.
    app.store.connect().unwrap().execute("DELETE FROM examples", []).unwrap();
    app.db.hold_checks.store(false, Ordering::SeqCst);
    let mut listed = Vec::new();
    for one in running {
        listed.push(one.await.unwrap().ok().as_array().unwrap().len());
    }
    listed.sort_unstable();
    assert_eq!(listed, [0, 0, 1, 1]);
    client.get(&url(id)).await.ok();
}

#[tokio::test]
async fn all_accounts_together_have_at_most_16_requests_for_the_list_and_a_dropped_one_counts_no_more() {
    let app = TestApp::new();
    let mut users = Vec::new();
    for n in 1..=5 {
        users.push(app.connected(&format!("u{n}@example.com")).await);
    }
    app.db.state.lock().unwrap().allow_sql = true;
    for (client, id) in &users {
        client.post(&url(*id), &json!({ "question": QUESTION, "sql": SQL })).await.ok();
    }
    app.db.hold_checks.store(true, Ordering::SeqCst);
    let mut running = Vec::new();
    for (client, id) in &users[..4] {
        running.extend(ask_for_the_list(client, *id, 4).await);
    }
    let (client, id) = &users[4];
    assert_eq!(client.get(&url(*id)).await.status.as_u16(), 429);

    // The last one waits: its request goes away, and another may take its turn.
    let gone = running.pop().unwrap();
    gone.abort();
    assert!(gone.await.is_err());
    running.extend(ask_for_the_list(client, *id, 1).await);
    app.db.hold_checks.store(false, Ordering::SeqCst);
    for one in running {
        one.await.unwrap().ok();
    }
}
