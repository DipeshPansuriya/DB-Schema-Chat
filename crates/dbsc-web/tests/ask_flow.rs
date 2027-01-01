//! AskFlowTests.cs: the question flow, its audit and history.

mod common;

use common::*;
use dbsc_core::{
    AllowedObjects, BoxFuture, ColumnInfo, ConnectionSecret, DbKind, GuardResult, JoinInfo, KnowledgeModel, LlmUsage,
    PrivilegeReport, QueryLimits, QueryResult, ReadTable, Rejection, ReplyProfile, RunPlace, SafeSql, TableInfo, TargetDatabase,
    TargetDbError, ViewColumn, ViewInfo,
};
use serde_json::{Value, json};
use std::sync::Arc;

async fn post(client: &Client, url: &str, body: Value) -> Value {
    client.post(url, &body).await.ok()
}

async fn audit(client: &Client, id: i64) -> Vec<Value> {
    client.get(&format!("/api/workspaces/{id}/audit")).await.ok().as_array().unwrap().clone()
}

fn column(rows: &[Value], name: &str) -> Vec<String> {
    rows.iter().map(|r| r[name].as_str().unwrap().to_string()).collect()
}

fn ask_url(id: i64) -> String {
    format!("/api/workspaces/{id}/ask")
}

#[tokio::test]
async fn sql_is_shown_but_blocked_without_a_guard_and_audited() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT COUNT(*) FROM ord_hdr"));

    let answer = post(&client, &ask_url(id), json!({ "question": "how many orders" })).await;

    assert_eq!(answer["status"], "blocked");
    assert_eq!(answer["sql"], "SELECT COUNT(*) FROM ord_hdr");
    assert_eq!(answer["explanation"], "", "nothing was read");
    assert!(answer["reason"].as_str().unwrap().contains("not installed"));
    assert!(app.db.state.lock().unwrap().executed.is_empty());
    let prompt = app.model.sent(0);
    assert!(prompt.contains("table public.ord_hdr"), "{prompt}");
    assert!(prompt.contains("how many orders"));
    assert!(!prompt.contains("MARKER"));
    let audit = audit(&client, id).await;
    assert_eq!(column(&audit, "verdict"), ["blocked"]);
    let keys: Vec<_> = audit[0].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["at", "sql", "verdict", "reason", "rowCount", "ms", "model"]);
    let names: Vec<_> = answer.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "conversationId",
            "messageId",
            "status",
            "sql",
            "explanation",
            "assumptions",
            "question",
            "options",
            "columns",
            "rows",
            "truncated",
            "ms",
            "model",
            "reason",
            "repairs",
            "details"
        ]
    );
}

#[tokio::test]
async fn edited_sql_is_checked_again_and_blocked() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT 1"));
    let first = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    let url = format!("/api/workspaces/{id}/run");
    let run = post(&client, &url, json!({ "messageId": first["messageId"], "sql": " DELETE FROM ord_hdr " })).await;

    assert_eq!(run["status"], "blocked");
    assert_eq!(run["sql"], "DELETE FROM ord_hdr");
    assert_eq!(run["conversationId"], first["conversationId"]);
    assert_eq!(run["messageId"], first["messageId"]);
    assert_eq!(run["model"], first["model"]);
    assert!(run["details"].is_null());
    assert!(app.db.state.lock().unwrap().executed.is_empty());
    assert_eq!(audit(&client, id).await.len(), 2);

    for sql in ["", "  ", &"x".repeat(20_001)] {
        assert_eq!(client.post(&url, &json!({ "messageId": first["messageId"], "sql": sql })).await.code(), "INVALID");
    }
    assert_eq!(client.post(&url, &json!({ "sql": "SELECT 1" })).await.status, 404);
}

#[tokio::test]
async fn runs_only_what_the_guard_allows() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    app.model.push(sql_reply("SELECT 1"));

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    assert_eq!(answer["status"], "answered");
    assert_eq!(answer["rows"][0][0], "SECRET-ROW-VALUE");
    assert_eq!(answer["columns"], json!([{ "name": "n", "type": "integer" }]));
    assert_eq!(answer["ms"], 3);
    assert_eq!(app.db.state.lock().unwrap().last_allowed.as_ref().unwrap().tables, ["public.ord_hdr"]);
    let audit = audit(&client, id).await;
    assert_eq!((audit[0]["rowCount"].as_i64(), audit[0]["ms"].as_i64()), (Some(1), Some(3)));
}

/// Too large to send whole: five tables named `parcel_*`, so one is left to fill, and one nothing asks for.
fn large_schema() -> KnowledgeModel {
    let table = |name: &str, columns: usize| TableInfo {
        schema: "public".into(),
        name: name.into(),
        columns: (0..columns)
            .map(|i| ColumnInfo { name: format!("c{i}"), type_name: "integer".into(), ..Default::default() })
            .collect(),
        ..Default::default()
    };
    let mut tables: Vec<TableInfo> = ["a", "b", "c", "d", "e"].iter().map(|n| table(&format!("parcel_{n}"), 2)).collect();
    tables.push(table("zz_big", 1000));
    KnowledgeModel { dialect: "postgres".into(), tables, ..Default::default() }
}

#[tokio::test]
async fn the_prompt_follows_the_chosen_models_value() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().schema = Some(large_schema());
    let (client, id) = app.connected("a@example.com").await;

    // nothing chosen: Light, which is `wide`; then Standard, which is `strict`
    for (call, (model, filled)) in [("qwen25coder-15b", true), ("qwen35-2b", false)].into_iter().enumerate() {
        client.put("/api/ai/selected", &json!({ "modelId": model })).await.ok();
        app.model.push(sql_reply("SELECT 1"));
        post(&client, &ask_url(id), json!({ "question": "how many parcels" })).await;

        let system = app.model.request(call).system.join("\n");
        assert!(system.contains("table public.parcel_d"), "{system}");
        assert_eq!(system.contains("table public.parcel_e"), filled, "{model}: {system}");
    }
}

#[tokio::test]
async fn nothing_matching_is_asked_back_with_the_engine_off() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().schema = Some(large_schema());
    let (client, id) = app.connected("a@example.com").await;
    app.model.state.lock().unwrap().running = false;

    let answer = post(&client, &ask_url(id), json!({ "question": "qqq" })).await;

    assert_eq!((answer["status"].as_str(), answer["question"].as_str()), (Some("clarify"), Some("What is this about?")));
    assert_eq!(app.model.calls(), 0);
}

#[tokio::test]
async fn the_model_cannot_ask_back() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    // The old form of a question back, and a question in prose: neither is an answer.
    let old = json!({ "status": "clarify", "sql": "", "explanation": "", "assumptions": [], "question": "Which date?",
        "options": ["Order date", "Ship date"], "tables_used": [] })
    .to_string();
    app.model.push(old);
    app.model.push("Which date do you mean?");

    let answer = post(&client, &ask_url(id), json!({ "question": "sales last month" })).await;

    assert_eq!(answer["status"], "failed");
    assert_eq!((answer["question"].as_str(), answer["options"].as_array().unwrap().len()), (Some(""), 0));
    let system = app.model.request(0).system[0].clone();
    assert!(!system.to_lowercase().contains("clarif") && !system.contains("options"), "{system}");
}

#[tokio::test]
async fn follow_up_carries_the_last_turn_that_has_sql() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT 41"));
    app.model.push(cannot_reply("no salaries"));
    app.model.push(sql_reply("SELECT 42"));
    let first = post(&client, &ask_url(id), json!({ "question": "orders" })).await;
    let cid = first["conversationId"].clone();
    post(&client, &ask_url(id), json!({ "conversationId": cid, "question": "salaries" })).await;
    post(&client, &ask_url(id), json!({ "conversationId": cid, "question": "only for Pune" })).await;

    assert_eq!(app.model.request(0).user, "Question: orders");
    assert_eq!(app.model.request(2).user, "Earlier question: orders\nEarlier SQL: SELECT 41\nQuestion: only for Pune");
}

#[tokio::test]
async fn todays_date_is_sent_only_to_a_question_that_needs_it() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT 1"));
    app.model.push(sql_reply("SELECT 2"));
    app.model.push(sql_reply("SELECT 3"));
    post(&client, &ask_url(id), json!({ "question": "orders" })).await;
    let first = post(&client, &ask_url(id), json!({ "question": "orders last month" })).await;
    post(&client, &ask_url(id), json!({ "conversationId": first["conversationId"], "question": "only for Pune" })).await;

    let today = chrono::Local::now().format("%Y-%m-%d");
    assert_eq!(app.model.request(0).user, "Question: orders");
    assert_eq!(app.model.request(1).user, format!("Today is {today}.\nQuestion: orders last month"));
    assert_eq!(
        app.model.request(2).user,
        format!("Today is {today}.\nEarlier question: orders last month\nEarlier SQL: SELECT 2\nQuestion: only for Pune")
    );
}

#[tokio::test]
async fn only_the_first_1000_characters_of_the_earlier_sql_are_sent() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    let long = format!("SELECT '{}END'", "é".repeat(992));
    app.model.push(sql_reply(&long));
    app.model.push(sql_reply("SELECT 2"));
    let first = post(&client, &ask_url(id), json!({ "question": "q" })).await;
    post(&client, &ask_url(id), json!({ "conversationId": first["conversationId"], "question": "again" })).await;

    let user = app.model.request(1).user;
    let sent = user.split("Earlier SQL: ").nth(1).unwrap().split('\n').next().unwrap();
    assert_eq!(sent.encode_utf16().count(), 1000);
    assert!(long.starts_with(sent));
}

#[tokio::test]
async fn the_reply_form_of_the_profile_is_what_the_engine_gets() {
    // Both built-in models, so both reply forms.
    for model in dbsc_ai::catalog::models() {
        let app = TestApp::new();
        let (client, id) = app.connected("a@example.com").await;
        assert_eq!(client.put("/api/ai/selected", &json!({ "modelId": model.id })).await.status, 204);
        app.model.push(sql_reply("SELECT 1"));
        post(&client, &ask_url(id), json!({ "question": "q" })).await;

        let format = app.model.state.lock().unwrap().formats[0].clone();
        let system = app.model.request(0).system[0].clone();
        match model.profile {
            ReplyProfile::SqlBlock => {
                assert!(format.is_none());
                assert!(system.contains("Reply with one ```sql block"), "{system}");
            }
            ReplyProfile::Json => {
                assert_eq!(format.unwrap()["required"], json!(["sql", "cannot"]));
                assert!(system.contains("Reply as {"), "{system}");
            }
        }
    }
}

#[tokio::test]
async fn a_cannot_reply_is_cannot_answer() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(cannot_reply("There is no salary column."));

    let answer = post(&client, &ask_url(id), json!({ "question": "salaries" })).await;

    assert_eq!(answer["status"], "cannot_answer");
    assert_eq!(answer["explanation"], "There is no salary column.");
    assert_eq!(answer["sql"], "");
    assert!(answer.get("modelReply").is_none());
    assert_eq!(app.model.calls(), 1);
}

#[tokio::test]
async fn the_app_writes_what_was_read_and_assumes_nothing() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        let table = |name: &str| ReadTable { schema: "public".into(), name: name.into(), columns: Vec::new() };
        db.read = vec![table("ord_hdr"), table("cust_mst"), table("ord_hdr")];
    }
    app.model.push(sql_reply("SELECT 1"));

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    assert_eq!(answer["explanation"], "Read from: public.ord_hdr, public.cust_mst.");
    assert_eq!(answer["assumptions"], json!([]));
    let stored = client.get(&format!("/api/workspaces/{id}/conversations/{}", answer["conversationId"])).await.ok();
    assert_eq!(stored[0]["explanation"], answer["explanation"]);
}

#[tokio::test]
async fn a_cut_reply_with_a_closed_block_is_used() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    app.model.push(Canned::Cut(Box::new(sql_reply("SELECT 1"))));

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    assert_eq!((answer["status"].as_str(), answer["sql"].as_str()), (Some("answered"), Some("SELECT 1")));
    assert_eq!(app.model.calls(), 1);
}

const CUT: &str = "The model did not give a usable answer: it ran to the length limit. Ask a shorter or more specific question, \
                   or choose the other model.";
const UNREADABLE: &str = "The model did not give a usable answer. Try again or choose the other model.";

#[tokio::test]
async fn a_cut_reply_is_saved_and_not_retried() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    let reply = format!("```sql\nSELECT {}", "é".repeat(600));
    app.model.push(Canned::Cut(Box::new(reply.clone().into())));

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    assert_eq!(app.model.calls(), 1);
    assert_eq!((answer["status"].as_str(), answer["reason"].as_str()), (Some("failed"), Some(CUT)));
    assert_eq!(answer["modelReply"].as_str().unwrap(), reply.chars().take(500).collect::<String>());
    assert!(answer["details"].get("modelReply").is_none());
    assert!(app.db.state.lock().unwrap().executed.is_empty());
    let stored = client.get(&format!("/api/workspaces/{id}/conversations/{}", answer["conversationId"])).await.ok();
    assert_eq!((stored[0]["status"].as_str(), &stored[0]["details"]["modelCalls"]), (Some("failed"), &json!(1)));
    assert!(!stored.to_string().contains("é"), "the reply is not stored");
}

#[tokio::test]
async fn an_unreadable_reply_is_retried_once_with_another_line() {
    // Both built-in models, so both reply forms.
    for model in dbsc_ai::catalog::models() {
        let app = TestApp::new();
        let (client, id) = app.connected("a@example.com").await;
        assert_eq!(client.put("/api/ai/selected", &json!({ "modelId": model.id })).await.status, 204);
        app.model.push("I am not sure.");
        app.model.push(sql_reply("SELECT 1"));
        let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;
        assert_eq!(app.model.calls(), 2);
        assert_eq!((answer["details"]["modelCalls"].as_i64(), answer["sql"].as_str()), (Some(2), Some("SELECT 1")));
        let line = match model.profile {
            ReplyProfile::SqlBlock => "Reply with the SQL block only.",
            ReplyProfile::Json => "Reply with the JSON object only.",
        };
        assert_eq!(app.model.request(1).user, format!("{}\n{line}", app.model.request(0).user));

        app.model.push("still nothing");
        app.model.push(sql_reply("  "));
        let none = post(&client, &ask_url(id), json!({ "question": "q" })).await;
        assert_eq!(app.model.calls(), 4);
        assert_eq!((none["status"].as_str(), none["reason"].as_str()), (Some("failed"), Some(UNREADABLE)));
        assert!(none["modelReply"].is_string());
        assert_eq!(none["explanation"], "");
    }
}

#[tokio::test]
async fn a_model_error_is_readable() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.state.lock().unwrap().fail = Some("Could not reach Ollama.".into());
    let reply = client.post(&ask_url(id), &json!({ "question": "q" })).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (502, "MODEL_ERROR"));
    assert!(reply.text().contains("Could not reach Ollama."));
}

/// A data folder made before the reply became SQL only: its turns still open, and the conversation goes on.
#[tokio::test]
async fn messages_stored_in_the_old_reply_form_still_open() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    let db = app.store.connect().unwrap();
    db.execute(
        "INSERT INTO conversations(id, workspace_id, title, created_at) VALUES(70, ?1, 'old', '2026-12-01T00:00:00Z')",
        [id],
    )
    .unwrap();
    db.execute_batch(
        r#"INSERT INTO messages(conversation_id, role, question, status, sql, explanation, assumptions_json, options_json, model, created_at, details_json)
           VALUES(70, 'turn', 'orders', 'answered', 'SELECT 7', 'Counts the orders.', '["All orders"]', '[]', 'm', '2026-12-01T00:00:00Z',
                  '{"promptChars":10,"tableCount":1,"tables":["public.ord_hdr"],"modelCalls":1,"modelMs":5,"dbMs":null}'),
                 (70, 'turn', 'sales', 'clarify', '', 'Which date?', '[]', '["Order date","Ship date"]', 'm', '2026-12-01T00:00:00Z', NULL);"#,
    )
    .unwrap();

    let stored = client.get(&format!("/api/workspaces/{id}/conversations/70")).await.ok();

    assert_eq!(stored[0]["explanation"], "Counts the orders.");
    assert_eq!(stored[0]["assumptions"], json!(["All orders"]));
    assert_eq!(stored[1]["question"], "Which date?");
    assert_eq!(stored[1]["options"], json!(["Order date", "Ship date"]));

    app.model.push(sql_reply("SELECT 8"));
    let next = post(&client, &ask_url(id), json!({ "conversationId": 70, "question": "Order date", "replyTo": 2 })).await;
    assert_eq!(next["status"], "answered");
    assert!(app.model.request(0).user.contains("Earlier question: orders\nEarlier SQL: SELECT 7\n"));
}

#[tokio::test]
async fn a_question_and_its_database_are_checked_first() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;
    for question in [json!(null), json!("   "), json!("x".repeat(2001))] {
        let reply = client.post(&ask_url(id), &json!({ "question": question })).await;
        assert_eq!(reply.json()["error"]["message"], "Type a question (2000 characters at most).");
    }
    let none = client.post(&ask_url(id), &json!({ "question": "q" })).await;
    assert_eq!((none.status.as_u16(), none.code().as_str()), (422, "NO_CONNECTION"));
    client.put(&format!("/api/workspaces/{id}/connection"), &connection()).await.ok();
    let empty = client.post(&ask_url(id), &json!({ "question": "q" })).await;
    assert_eq!((empty.status.as_u16(), empty.code().as_str()), (422, "NO_SCHEMA"));
    assert_eq!(client.post(&ask_url(id), &json!({ "question": "q", "replyTo": 1 })).await.status, 404);
    let bad = client.send("POST", &ask_url(id), Some("application/json"), b"{".to_vec()).await;
    assert_eq!((bad.status.as_u16(), bad.code().as_str()), (400, "BAD_REQUEST"));
    assert_eq!(client.send("POST", &ask_url(id), Some("text/plain"), b"{}".to_vec()).await.status, 415);
}

#[tokio::test]
async fn another_users_conversation_and_message_are_not_reachable() {
    let app = TestApp::new();
    let (first, first_id) = app.connected("first@example.com").await;
    app.model.push(sql_reply("SELECT 1"));
    let answer = post(&first, &ask_url(first_id), json!({ "question": "q" })).await;
    let (second, second_id) = app.connected("second@example.com").await;
    let cid = answer["conversationId"].clone();

    assert_eq!(second.get(&format!("/api/workspaces/{second_id}/conversations/{cid}")).await.status, 404);
    assert_eq!(second.post(&ask_url(second_id), &json!({ "conversationId": cid, "question": "q" })).await.status, 404);
    let run = json!({ "messageId": answer["messageId"], "sql": "SELECT 1" });
    assert_eq!(second.post(&format!("/api/workspaces/{second_id}/run"), &run).await.status, 404);
}

fn pg_error(detail: &str, retryable: bool) -> dbsc_core::TargetDbError {
    db_error("The database returned error 22P02.", Some(detail), "22P02", retryable)
}

#[tokio::test]
async fn r3196_c3_a_type_error_over_a_text_tells_the_user_how_to_write_the_value() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        let detail = "operator does not exist: double precision = text";
        db.errors.push_back(db_error("The database returned error 42883.", Some(detail), "42883", false));
    }
    app.model.push(sql_reply("SELECT bad"));

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    assert_eq!(answer["status"], "failed");
    assert_eq!(
        answer["reason"],
        "The database returned error 42883. operator does not exist: double precision = text. If a written value caused \
         this, write the value as a typed literal such as DATE '2024-01-31'."
    );
}

#[tokio::test]
async fn a_database_error_is_repaired_and_only_the_redacted_error_goes_back() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    client.put("/api/ai/options", &json!({ "maxRepairs": 1 })).await.ok();
    client.put(&format!("/api/workspaces/{id}/settings"), &json!({ "shareDataValues": false })).await.ok();
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        db.errors.push_back(pg_error("invalid input syntax for type integer: \"Customer 07\" near 'Pune'", true));
    }
    app.model.push(sql_reply("SELECT bad"));
    app.model.push(sql_reply("SELECT good"));

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    assert_eq!(answer["status"], "answered");
    assert_eq!(answer["repairs"], 1);
    let repair = app.model.request(1).user;
    let first = app.model.request(0).user;
    assert!(repair.starts_with(&format!("{first}\nYour query did not run.\nSQL: SELECT bad\nError: ")), "{repair}");
    assert!(repair.ends_with("\nReply with a corrected query."), "{repair}");
    assert!(repair.contains("22P02"));
    assert!(!repair.contains("Only these tables"), "the SQL names no table, so there is no list: {repair}");
    assert!(!repair.contains("Customer 07") && !repair.contains("Pune"));
    let audit = audit(&client, id).await;
    assert_eq!(column(&audit, "verdict"), ["allowed", "error"]);
    assert_eq!(audit[1]["reason"], "The database returned error 22P02.", "the log keeps no database text");
}

#[tokio::test]
async fn a_repair_is_told_which_tables_and_columns_exist() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    client.put("/api/ai/options", &json!({ "maxRepairs": 1 })).await.ok();
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        db.errors.push_back(pg_error("no column x", true));
    }
    app.model.push(sql_reply("SELECT x FROM ord_hdr"));
    app.model.push(sql_reply("SELECT o_id FROM ord_hdr"));

    post(&client, &ask_url(id), json!({ "question": "q" })).await;

    let repair = app.model.request(1).user;
    assert!(
        repair.contains("\nOnly these tables and columns exist:\npublic.ord_hdr: o_id\nReply with a corrected query."),
        "{repair}"
    );
    assert!(repair.find("Error: ").unwrap() < repair.find("Only these").unwrap(), "{repair}");
}

#[tokio::test]
async fn with_sharing_on_the_error_text_is_still_withheld_and_repairs_stop_at_two() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    let settings = json!({ "maxRows": 500, "timeoutSeconds": 30, "shareDataValues": true });
    client.put(&format!("/api/workspaces/{id}/settings"), &settings).await.ok();
    client.put("/api/ai/options", &json!({ "maxRepairs": 2 })).await.ok();
    app.db.state.lock().unwrap().allow_sql = true;
    for i in 0..3 {
        app.db.state.lock().unwrap().errors.push_back(pg_error("bad value 'Pune'", true));
        app.model.push(sql_reply(&format!("SELECT {i}")));
    }

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    assert_eq!(answer["status"], "failed");
    assert_eq!(answer["repairs"], 2);
    assert_eq!(answer["reason"], "The database returned error 22P02. bad value 'Pune'", "the person asking sees it");
    assert_eq!(app.model.calls(), 3);
    assert!(app.model.request(2).user.contains("\nError: error 22P02"));
    assert!(!app.model.request(2).user.contains("Pune"));
}

#[tokio::test]
async fn the_guard_gets_the_columns_and_the_name_rule_read_at_connect() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().case_sensitive = Some(true);
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT 1"));

    post(&client, &ask_url(id), json!({ "question": "q" })).await;

    let allowed = app.db.state.lock().unwrap().last_allowed.clone().unwrap();
    assert_eq!(allowed.case_sensitive, Some(true));
    assert_eq!(allowed.columns.unwrap()["public.ord_hdr"], ["o_id"]);
}

#[tokio::test]
async fn a_timeout_is_not_retried() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    client.put("/api/ai/options", &json!({ "maxRepairs": 1 })).await.ok();
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        db.errors.push_back(pg_error("canceled", false));
    }
    app.model.push(sql_reply("SELECT 1"));

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    assert_eq!(answer["status"], "failed");
    assert_eq!(app.model.calls(), 1);
}

#[tokio::test]
async fn result_rows_never_reach_the_model() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    app.model.push(sql_reply("SELECT 1"));
    app.model.push(sql_reply("SELECT 2"));
    let first = post(&client, &ask_url(id), json!({ "question": "q" })).await;
    post(&client, &ask_url(id), json!({ "conversationId": first["conversationId"], "question": "again" })).await;

    for i in 0..app.model.calls() {
        assert!(!app.model.sent(i).contains("SECRET-ROW-VALUE"));
    }
}

#[tokio::test]
async fn upload_reaches_the_knowledge_and_the_prompt() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    let url = format!("/api/workspaces/{id}/sources");
    let csv = b"table,column,meaning\nord_hdr,,One row per order\n";
    let report = client.upload(&url, "file", "folder/d.csv", csv).await.ok();
    let keys: Vec<_> = report.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["added", "updated", "unknown", "skipped", "note"]);

    let sources = client.get(&url).await.ok();
    assert_eq!(sources.as_array().unwrap().len(), 1);
    assert_eq!(sources[0]["fileName"], "d.csv");
    assert_eq!(sources[0]["report"], report);
    assert!(sources[0]["createdAt"].as_str().unwrap().ends_with('Z'));
    let kind: String = app.store.connect().unwrap().query_row("SELECT type FROM sources", [], |r| r.get(0)).unwrap();
    assert_eq!(kind, ".csv");

    app.model.push(sql_reply("SELECT 1"));
    post(&client, &ask_url(id), json!({ "question": "q" })).await;
    assert!(app.model.request(0).system.join("\n").contains("One row per order"));

    let bad = client.upload(&url, "file", "x.exe", &[1]).await;
    assert_eq!((bad.status.as_u16(), bad.code().as_str()), (422, "BAD_FILE"));
}

#[tokio::test]
async fn an_upload_is_checked_before_it_is_read() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;
    let url = format!("/api/workspaces/{id}/sources");
    let message = |reply: Reply| reply.json()["error"]["message"].as_str().unwrap().to_string();

    assert_eq!(message(client.post(&url, &json!({})).await), "Send a file.");
    assert_eq!(message(client.upload(&url, "other", "d.csv", b"x").await), "Choose a file.");
    assert_eq!(message(client.upload(&url, "file", "d.csv", b"").await), "The file is empty.");
    let large = client.upload(&url, "file", "d.csv", &vec![b'a'; 10 * 1024 * 1024 + 1]).await;
    assert_eq!((large.status.as_u16(), large.code().as_str()), (413, "TOO_LARGE"));
    assert_eq!(client.upload(&url, "file", "d.csv", b"x").await.code(), "NO_SCHEMA");
}

const NOT_ALLOWED: &str = "Function regexp_replace is not allowed.";

#[tokio::test]
async fn a_fixable_guard_rejection_gets_another_attempt_and_both_are_audited() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    client.put("/api/ai/options", &json!({ "maxRepairs": 1 })).await.ok();
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        db.verdicts.push_back(Rejection::fixable(NOT_ALLOWED));
    }
    app.model.push(sql_reply("SELECT regexp"));
    app.model.push(sql_reply("SELECT plain"));

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    assert_eq!(answer["status"], "answered");
    assert_eq!(answer["repairs"], 1);
    assert_eq!(answer["reason"], "");
    assert!(app.model.request(1).user.contains(NOT_ALLOWED));
    assert_eq!(app.db.state.lock().unwrap().executed, ["SELECT plain"], "the rejected one never ran");
    let audit = audit(&client, id).await;
    assert_eq!(column(&audit, "sql"), ["SELECT plain", "SELECT regexp"]);
    assert_eq!(column(&audit, "verdict"), ["allowed", "blocked"]);
}

#[tokio::test]
async fn a_final_guard_rejection_is_not_retried() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    client.put("/api/ai/options", &json!({ "maxRepairs": 1 })).await.ok();
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("Only a single SELECT is allowed."));
    app.model.push(sql_reply("DELETE FROM ord_hdr"));

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    assert_eq!(answer["status"], "blocked");
    assert_eq!(app.model.calls(), 1);
    assert!(app.db.state.lock().unwrap().executed.is_empty());
    assert_eq!(column(&audit(&client, id).await, "verdict"), ["blocked"]);
}

#[tokio::test]
async fn the_number_of_repairs_is_a_setting() {
    for (repairs, calls) in [(0, 1), (1, 2), (3, 4)] {
        let app = TestApp::new();
        let (client, id) = app.connected("a@example.com").await;
        client.put("/api/ai/options", &json!({ "maxRepairs": repairs })).await.ok();
        for i in 0..5 {
            app.db.state.lock().unwrap().verdicts.push_back(Rejection::fixable(NOT_ALLOWED));
            app.model.push(sql_reply(&format!("SELECT {i}")));
        }

        let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

        assert_eq!(answer["status"], "blocked");
        assert_eq!(app.model.calls(), calls);
        assert!(app.db.state.lock().unwrap().executed.is_empty());
    }
}

#[tokio::test]
async fn the_model_is_not_asked_to_add_the_row_cap() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT 1"));

    post(&client, &ask_url(id), json!({ "question": "q" })).await;

    let rules = app.model.request(0).system[0].clone();
    assert!(!rules.contains("500"));
    assert!(rules.contains("Add a row limit only if the user asks for a number."));
}

#[tokio::test]
async fn each_answer_says_what_was_sent_and_how_long_it_took() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    client.put("/api/ai/options", &json!({ "maxRepairs": 1 })).await.ok();
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        db.verdicts.push_back(Rejection::fixable(NOT_ALLOWED));
    }
    app.model.state.lock().unwrap().usage = Some(LlmUsage {
        prompt_tokens: Some(100),
        output_tokens: Some(20),
        load_ms: Some(5),
        prompt_ms: Some(7),
        output_ms: Some(9),
        cost_micro_usd: None,
    });
    app.model.push(sql_reply("SELECT 1"));
    app.model.push(sql_reply("SELECT 2"));

    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;

    let details = &answer["details"];
    let first = app.model.request(0);
    let chars = first.system.join("\n\n").encode_utf16().count() + first.user.encode_utf16().count();
    assert_eq!(details["promptChars"].as_u64(), Some(chars as u64));
    assert_eq!(details["tableCount"], 1);
    assert_eq!(details["tables"], json!(["public.ord_hdr"]));
    assert_eq!(details["modelCalls"], 2);
    let usage: Vec<_> = ["promptTokens", "outputTokens", "loadMs", "promptMs", "outputMs"].map(|k| details[k].as_i64()).to_vec();
    assert_eq!(usage, [Some(200), Some(40), Some(10), Some(14), Some(18)]);
    assert!(details["modelMs"].as_i64().is_some() && details["dbMs"].as_i64().is_some());

    let stored = client.get(&format!("/api/workspaces/{id}/conversations/{}", answer["conversationId"])).await.ok();
    assert_eq!(stored[0]["details"].to_string(), details.to_string());
}

#[tokio::test]
async fn token_counts_are_null_where_the_engine_reports_none() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(cannot_reply("no"));
    let answer = post(&client, &ask_url(id), json!({ "question": "q" })).await;
    for key in ["promptTokens", "outputTokens", "loadMs", "promptMs", "outputMs", "dbMs"] {
        assert!(answer["details"].get(key).is_some_and(Value::is_null), "{key}");
    }
}

#[test]
fn an_older_store_gets_the_new_column() {
    let folder = tempfile::tempdir().unwrap();
    dbsc_core::rusqlite::Connection::open(folder.path().join("app.db"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE messages (id INTEGER PRIMARY KEY, conversation_id INTEGER NOT NULL, role TEXT NOT NULL, question TEXT, status TEXT, sql TEXT, explanation TEXT, assumptions_json TEXT, options_json TEXT, model TEXT, created_at TEXT NOT NULL)",
        )
        .unwrap();
    dbsc_core::Store::open(folder.path()).unwrap();
    let store = dbsc_core::Store::open(folder.path()).unwrap(); // twice: the change is applied once
    let columns: i64 = store
        .connect()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM pragma_table_info('messages') WHERE name='details_json'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(columns, 1);
}

/// ADR 0004, N2: with "Share data values with the AI" off, no stored or uploaded value of a column is in the prompt.
#[tokio::test]
async fn n2_values_are_left_out_when_sharing_is_off() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    let url = format!("/api/workspaces/{id}/knowledge");
    let saved = client.get(&url).await.ok();
    let mut doc = saved["doc"].clone();
    doc["tables"][0]["columns"][0]["values"] = json!({ "EDITVALUE": "typed on screen" });
    doc["tables"][0]["columns"][0]["meaning"] = json!("Order number");
    client.put(&url, &json!({ "version": saved["version"], "doc": doc })).await.ok();

    let prompt = |at: usize| app.model.request(at).system.join("\n");
    app.model.push(sql_reply("SELECT 1"));
    post(&client, &ask_url(id), json!({ "question": "q" })).await;
    assert!(prompt(0).contains("o_id integer pk -- Order number [EDITVALUE=typed on screen]"), "{}", prompt(0));

    client.put(&format!("/api/workspaces/{id}/settings"), &json!({ "shareDataValues": false })).await.ok();
    app.model.push(sql_reply("SELECT 1"));
    post(&client, &ask_url(id), json!({ "question": "q" })).await;
    let sent = format!("{}\n{}", prompt(1), app.model.request(1).user);
    assert!(!sent.contains("EDITVALUE") && !sent.contains("typed on screen"), "{sent}");
    assert!(sent.contains("o_id integer pk -- Order number\n"), "{sent}");
    // The stored values stay: the setting only decides what is sent.
    let kept = client.get(&url).await.ok();
    assert_eq!(kept["doc"]["tables"][0]["columns"][0]["values"]["EDITVALUE"], "typed on screen");
}

/// A description far over the budget, none of it about any question, so the schema is narrowed (PLAN.md 11.3, step 2).
async fn make_the_schema_large(client: &Client, id: i64) {
    let url = format!("/api/workspaces/{id}/knowledge");
    let mut knowledge = client.get(&url).await.ok();
    knowledge["doc"]["description"] = json!("Nothing to see.\n".repeat(700));
    assert!(client.put(&url, &knowledge).await.status.is_success());
}

#[tokio::test]
async fn nothing_matching_asks_what_it_is_about_without_a_model() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    make_the_schema_large(&client, id).await;

    let asked = post(&client, &ask_url(id), json!({ "question": "qqq yesterday" })).await;

    assert_eq!((asked["status"].as_str(), asked["question"].as_str()), (Some("clarify"), Some("What is this about?")));
    assert_eq!((asked["explanation"].as_str(), asked["sql"].as_str()), (Some(""), Some("")));
    assert!(!asked["options"].as_array().unwrap().is_empty(), "{asked}");
    assert_eq!(app.model.calls(), 0);
    let cid = asked["conversationId"].clone();
    let url = format!("/api/workspaces/{id}/conversations/{cid}");
    let stored = client.get(&url).await.ok();
    assert_eq!((stored[0]["question"].as_str(), stored[0]["explanation"].as_str()), (Some("What is this about?"), Some("")));
    assert_eq!(stored[0]["options"], asked["options"]);

    // once per conversation: still nothing matches, and it is answered
    app.model.push(sql_reply("SELECT 1"));
    let reply = json!({ "conversationId": cid, "question": "zzz", "replyTo": asked["messageId"] });
    let answer = post(&client, &ask_url(id), reply).await;

    assert_ne!(answer["status"], "clarify");
    assert_eq!(app.model.calls(), 1);
    let today = chrono::Local::now().format("%Y-%m-%d");
    assert_eq!(app.model.request(0).user, format!("Today is {today}.\nQuestion: qqq yesterday\nThe user chose: zzz"));
}

#[tokio::test]
async fn a_follow_up_is_narrowed_by_the_earlier_questions_too() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    make_the_schema_large(&client, id).await;
    app.model.push(sql_reply("SELECT 1"));
    app.model.push(sql_reply("SELECT 2"));

    let first = post(&client, &ask_url(id), json!({ "question": "ord" })).await;
    let cid = first["conversationId"].clone();
    let second = post(&client, &ask_url(id), json!({ "conversationId": cid, "question": "and these" })).await;

    assert_eq!(first["details"]["tables"], json!(["public.ord_hdr"]));
    assert_eq!(second["details"]["tables"], first["details"]["tables"]);
    assert!(app.model.request(1).system[1].contains("table public.ord_hdr"));
    assert!(!app.model.request(1).system[1].contains("Nothing to see."));
}

// --- Virtual views (PLAN.md 11.3, step 4, task 2) ---

/// The SQL of the test views holds it, so that any copy of it in a prompt is seen.
const IN_THE_VIEW: &str = "424242";

/// Puts confirmed views into the stored document, as the view route will: the fake guard prints what it is given.
fn store_views(app: &TestApp, id: i64, views: &[(&str, &str, &[&str])]) {
    let db = app.store.connect().unwrap();
    let json: String = db.query_row("SELECT doc_json FROM knowledge WHERE workspace_id=?1", [id], |r| r.get(0)).unwrap();
    let mut doc: KnowledgeModel = serde_json::from_str(&json).unwrap();
    doc.views = views
        .iter()
        .map(|(name, meaning, notes)| {
            let sql = format!("SELECT o_id AS order_no FROM public.ord_hdr WHERE o_id <> {IN_THE_VIEW}");
            ViewInfo {
                name: (*name).into(),
                meaning: (*meaning).into(),
                checked: format!("WITH {name} AS ({sql}) SELECT * FROM {name}"),
                sql,
                columns: vec![ViewColumn { name: "order_no".into(), type_name: "integer".into(), ..Default::default() }],
                notes: notes.iter().map(|note| note.to_string()).collect(),
                confirmed: true,
                origin: "user".into(),
            }
        })
        .collect();
    let json = serde_json::to_string(&doc).unwrap();
    db.execute("UPDATE knowledge SET doc_json=?1 WHERE workspace_id=?2", (json, id)).unwrap();
}

fn view_sql() -> String {
    format!("SELECT o_id AS order_no FROM public.ord_hdr WHERE o_id <> {IN_THE_VIEW}")
}

fn read_ord_hdr(app: &TestApp) {
    let mut db = app.db.state.lock().unwrap();
    db.allow_sql = true;
    db.read = vec![ReadTable { schema: "public".into(), name: "ord_hdr".into(), columns: Vec::new() }];
}

#[tokio::test]
async fn the_answer_names_the_view_and_shows_its_notes() {
    let app = TestApp::with_views();
    let (client, id) = app.connected("a@example.com").await;
    let note = "Cancelled orders are left out.";
    store_views(&app, id, &[("v_orders", "One row per order.", &[note, "Times are local."]), ("v_late", "", &[note])]);
    read_ord_hdr(&app);
    app.model.push(sql_reply("SELECT order_no FROM v_orders"));

    let answer = post(&client, &ask_url(id), json!({ "question": "orders" })).await;

    let expanded = format!("WITH v_orders AS ({}) SELECT order_no FROM v_orders", view_sql());
    assert_eq!((answer["status"].as_str(), answer["sql"].as_str()), (Some("answered"), Some(expanded.as_str())));
    assert_eq!(app.db.state.lock().unwrap().executed, [expanded.as_str()]);
    assert_eq!(audit(&client, id).await[0]["sql"], expanded.as_str());
    assert_eq!(answer["explanation"], "Read from: One row per order. Tables: public.ord_hdr.");
    assert_eq!(answer["assumptions"], json!([note, "Times are local."]));
    // both views go (`v_late` scores by its column), beside the one table although it has no word of the question
    let details = &answer["details"];
    assert_eq!(
        (details["views"].clone(), details["modelSql"].clone()),
        (json!(["v_late", "v_orders"]), json!("SELECT order_no FROM v_orders"))
    );
    assert_eq!((details["tables"].clone(), details["tableCount"].as_i64()), (json!(["public.ord_hdr"]), Some(1)));
    let system = app.model.request(0).system.join("\n");
    assert!(
        system.contains("view v_orders -- One row per order. (Cancelled orders are left out.; Times are local.)"),
        "{system}"
    );
    assert!(
        system.contains("Prefer a listed view over joining tables yourself.") && system.contains("table public.ord_hdr"),
        "{system}"
    );
    let stored = client.get(&format!("/api/workspaces/{id}/conversations/{}", answer["conversationId"])).await.ok();
    for field in ["sql", "explanation", "assumptions", "details"] {
        assert_eq!(stored[0][field], answer[field], "{field}");
    }

    // two views in one query: a name where there is no meaning, and each note once
    app.model.push(sql_reply("SELECT a.order_no FROM v_orders a, v_late b"));
    let both = post(&client, &ask_url(id), json!({ "question": "orders" })).await;
    assert_eq!(both["explanation"], "Read from: One row per order; v_late. Tables: public.ord_hdr.");
    assert_eq!(both["assumptions"], json!([note, "Times are local."]));

    // no view named: as before, and nothing about views but what was sent
    app.model.push(sql_reply("SELECT o_id FROM ord_hdr"));
    let plain = post(&client, &ask_url(id), json!({ "question": "qqq" })).await;
    assert_eq!(plain["explanation"], "Read from: public.ord_hdr.");
    assert_eq!((plain["sql"].as_str(), plain["assumptions"].clone()), (Some("SELECT o_id FROM ord_hdr"), json!([])));
    assert!(plain["details"].get("modelSql").is_none() && plain["details"].get("views").is_none(), "{plain}");
    let system = app.model.request(2).system.join("\n");
    assert!(!system.contains("view ") && !system.contains("Prefer a listed view"), "{system}");
}

#[tokio::test]
async fn a_model_without_send_views_is_offered_none() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    store_views(&app, id, &[("v_orders", "Orders", &["A note."])]);
    read_ord_hdr(&app);
    app.model.push(sql_reply("SELECT o_id FROM ord_hdr"));
    // a view the model was not told of is still added when its SQL names it
    app.model.push(sql_reply("SELECT order_no FROM v_orders"));

    let plain = post(&client, &ask_url(id), json!({ "question": "orders" })).await;
    let named = post(&client, &ask_url(id), json!({ "question": "orders" })).await;

    assert!(plain["details"].get("views").is_none(), "{plain}");
    for call in 0..2 {
        let sent = app.model.sent(call);
        assert!(!sent.contains("v_orders") && !sent.contains("Prefer a listed view"), "{sent}");
    }
    assert_eq!(named["sql"], format!("WITH v_orders AS ({}) SELECT order_no FROM v_orders", view_sql()));
    assert!(named["details"].get("views").is_none(), "{named}");
}

#[tokio::test]
async fn a_blocked_query_over_a_view_claims_nothing() {
    let app = TestApp::with_views();
    let (client, id) = app.connected("a@example.com").await;
    store_views(&app, id, &[("v_orders", "Orders", &["A note."])]);
    read_ord_hdr(&app);
    app.db.state.lock().unwrap().errors.push_back(pg_error("no", false));
    app.model.push(sql_reply("SELECT order_no FROM v_orders"));
    let failed = post(&client, &ask_url(id), json!({ "question": "orders" })).await;
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["assumptions"], json!(["A note."]), "the guard accepted it");

    app.db.state.lock().unwrap().refused_word = Some("forbidden");
    let ran = app.db.state.lock().unwrap().executed.len();
    app.model.push(sql_reply("SELECT forbidden FROM v_orders"));
    let answer = post(&client, &ask_url(id), json!({ "question": "orders" })).await;
    assert_eq!(answer["status"], "blocked");
    assert_eq!((answer["explanation"].as_str(), answer["assumptions"].clone()), (Some(""), json!([])));
    assert_eq!(answer["details"]["modelSql"], "SELECT forbidden FROM v_orders");
    assert_eq!(app.db.state.lock().unwrap().executed.len(), ran);
}

#[tokio::test]
async fn view_sql_never_reaches_the_model() {
    let app = TestApp::with_views();
    let (client, id) = app.connected("a@example.com").await;
    client.put("/api/ai/options", &json!({ "maxRepairs": 1 })).await.ok();
    client.put(&format!("/api/workspaces/{id}/settings"), &json!({ "shareDataValues": false })).await.ok();
    store_views(&app, id, &[("v_orders", "Orders as sold", &["A note."])]);
    read_ord_hdr(&app);
    app.db.state.lock().unwrap().errors.push_back(pg_error("no column x", true));
    app.model.push(sql_reply("SELECT x FROM v_orders"));
    app.model.push(sql_reply("SELECT order_no FROM v_orders"));
    app.model.push(sql_reply("SELECT order_no FROM v_orders"));

    let answer = post(&client, &ask_url(id), json!({ "question": "orders" })).await;
    let cid = answer["conversationId"].clone();
    post(&client, &ask_url(id), json!({ "conversationId": cid, "question": "orders again" })).await;

    assert_eq!((answer["status"].as_str(), answer["repairs"].as_i64()), (Some("answered"), Some(1)));
    let repair = app.model.request(1).user;
    assert!(repair.contains("\nSQL: SELECT x FROM v_orders\nError: "), "the model's own SQL: {repair}");
    assert!(repair.contains("\nOnly these tables and columns exist:\nv_orders: order_no\n"), "{repair}");
    assert!(app.db.state.lock().unwrap().executed.iter().all(|sql| sql.contains(IN_THE_VIEW)));
    assert_eq!(app.model.calls(), 3);
    for call in 0..3 {
        let sent = app.model.sent(call);
        assert!(!sent.contains(IN_THE_VIEW) && !sent.contains("WITH "), "{sent}");
        assert!(sent.contains("view v_orders -- Orders as sold (A note.)"), "name, meaning and notes do go: {sent}");
    }
}

#[tokio::test]
async fn a_follow_up_sends_the_models_own_sql() {
    let app = TestApp::with_views();
    let (client, id) = app.connected("a@example.com").await;
    store_views(&app, id, &[("v_orders", "Orders", &[])]);
    read_ord_hdr(&app);
    app.model.push(sql_reply("SELECT order_no FROM v_orders"));
    // no view scores for this question, and the earlier one may still be named
    app.model.push(sql_reply("SELECT COUNT(*) FROM V_ORDERS"));
    app.model.push(sql_reply("SELECT 1"));

    let first = post(&client, &ask_url(id), json!({ "question": "orders" })).await;
    let cid = first["conversationId"].clone();
    let second = post(&client, &ask_url(id), json!({ "conversationId": cid, "question": "qqq" })).await;
    post(&client, &ask_url(id), json!({ "conversationId": cid, "question": "zzz" })).await;

    assert_eq!(app.model.request(1).user, "Earlier question: orders\nEarlier SQL: SELECT order_no FROM v_orders\nQuestion: qqq");
    assert_eq!(second["sql"], format!("WITH v_orders AS ({}) SELECT COUNT(*) FROM V_ORDERS", view_sql()));
    assert!(app.model.request(2).user.contains("Earlier SQL: SELECT COUNT(*) FROM V_ORDERS\n"));
    assert!((0..3).all(|call| !app.model.sent(call).contains(IN_THE_VIEW)));
}

const STOPPED: &str = "Stopped before the result came back. The database may still have run it.";

/// F-3 (review 3272): the line is there before the database is asked, and without a line nothing is sent.
#[tokio::test]
async fn the_line_is_written_before_the_run() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    let gate = app.db.hold();
    app.model.push(sql_reply("SELECT 1"));
    let (other, url) = (client.clone(), ask_url(id));
    let running = tokio::spawn(async move { post(&other, &url, json!({ "question": "q" })).await });
    app.db.until_executed(1).await;

    let open = audit(&client, id).await;
    assert_eq!(column(&open, "verdict"), ["running"]);
    assert_eq!(open[0]["sql"], "SELECT 1");
    assert_eq!((&open[0]["reason"], &open[0]["rowCount"], &open[0]["ms"]), (&Value::Null, &Value::Null, &Value::Null));

    gate.add_permits(1);
    assert_eq!(running.await.unwrap()["status"], "answered");
    let closed = audit(&client, id).await;
    assert_eq!(column(&closed, "verdict"), ["allowed"]);
    for kept in ["at", "sql", "model"] {
        assert_eq!(closed[0][kept], open[0][kept], "{kept}");
    }

    // The line cannot be written: the statement is not run.
    app.store
        .connect()
        .unwrap()
        .execute_batch("CREATE TRIGGER no_log BEFORE INSERT ON audit_log BEGIN SELECT RAISE(ABORT, 'full'); END")
        .unwrap();
    app.model.push(sql_reply("SELECT 2"));
    assert_eq!(client.post(&ask_url(id), &json!({ "question": "q2" })).await.status, 500);
    assert_eq!(app.db.state.lock().unwrap().executed, ["SELECT 1"]);
}

/// F-3, the reviewer's input: the client goes away while the database works.
#[tokio::test]
async fn a_dropped_request_leaves_one_cancelled_line() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    app.db.state.lock().unwrap().hang = true;
    app.model.push(sql_reply("SELECT 1"));
    let (other, url) = (client.clone(), ask_url(id));
    let running = tokio::spawn(async move { post(&other, &url, json!({ "question": "q" })).await });
    app.db.until_executed(1).await;

    running.abort();
    let _ = running.await;

    assert!(app.db.dropped.load(std::sync::atomic::Ordering::SeqCst));
    let lines = audit(&client, id).await;
    assert_eq!(column(&lines, "verdict"), ["cancelled"]);
    assert_eq!((lines[0]["reason"].as_str(), &lines[0]["rowCount"]), (Some(STOPPED), &Value::Null));
    assert!(lines[0]["ms"].as_i64().unwrap() >= 0);
}

#[tokio::test]
async fn a_finished_run_has_one_line() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    app.model.push(sql_reply("SELECT 1"));
    post(&client, &ask_url(id), json!({ "question": "q" })).await;
    assert_eq!(column(&audit(&client, id).await, "verdict"), ["allowed"]);

    app.db.state.lock().unwrap().errors.push_back(pg_error("no", false));
    app.model.push(sql_reply("SELECT 2"));
    post(&client, &ask_url(id), json!({ "question": "q2" })).await;

    let lines = audit(&client, id).await;
    assert_eq!(column(&lines, "verdict"), ["error", "allowed"]);
    assert_eq!((&lines[0]["rowCount"], &lines[0]["ms"]), (&Value::Null, &Value::Null));
}

/// N-1 (tests B and C): the line's write fails only when it is committed. Nothing is sent, and the number
/// that line would have had is not handed to it, so the next run has its own line.
#[tokio::test]
async fn the_statement_is_not_run_when_the_line_cannot_be_written() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    app.store
        .connect()
        .unwrap()
        .execute_batch(
            "CREATE TABLE p(id INTEGER PRIMARY KEY);
             CREATE TABLE ch(x INTEGER REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED);
             CREATE TRIGGER boom AFTER INSERT ON audit_log WHEN NEW.sql='SELECT 111'
             BEGIN INSERT INTO ch VALUES(1); END",
        )
        .unwrap();

    app.model.push(sql_reply("SELECT 111"));
    let failed = client.post(&ask_url(id), &json!({ "question": "q" })).await;

    assert_eq!(failed.status, 500);
    assert!(app.db.state.lock().unwrap().executed.is_empty());
    assert!(audit(&client, id).await.is_empty());

    app.db.state.lock().unwrap().hang = true;
    app.model.push(sql_reply("SELECT 222"));
    let (other, url) = (client.clone(), ask_url(id));
    let running = tokio::spawn(async move { post(&other, &url, json!({ "question": "q2" })).await });
    app.db.until_executed(1).await;
    assert_eq!(column(&audit(&client, id).await, "verdict"), ["running"]);
    running.abort();
    let _ = running.await;
    assert_eq!(column(&audit(&client, id).await, "verdict"), ["cancelled"]);
}

/// N-1: the line of a running statement is gone. Its end is a failure, not a result, and no other line takes it.
#[tokio::test]
async fn ending_a_missing_line_is_an_error() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    app.model.push(sql_reply("SELECT 1"));
    post(&client, &ask_url(id), json!({ "question": "q" })).await;
    let before = audit(&client, id).await;

    let gate = app.db.hold();
    app.model.push(sql_reply("SELECT 2"));
    let (other, url) = (client.clone(), ask_url(id));
    let running = tokio::spawn(async move { other.post(&url, &json!({ "question": "q2" })).await });
    app.db.until_executed(2).await;
    app.store.connect().unwrap().execute("DELETE FROM audit_log WHERE verdict='running'", []).unwrap();
    gate.add_permits(1);

    assert_eq!(running.await.unwrap().status, 500);
    assert_eq!(audit(&client, id).await, before);
}

/// F-5 for a chat: the workspace is deleted while the answer is on its way, and another user's chat has its number.
#[tokio::test]
async fn a_late_answer_is_not_stored_in_another_workspace() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    app.model.push(sql_reply("SELECT 1"));
    let first = post(&client, &ask_url(id), json!({ "question": "mine" })).await;
    let gate = app.db.hold();
    app.model.push(sql_reply("SELECT 2"));
    let (other, url) = (client.clone(), ask_url(id));
    let body = json!({ "question": "mine, later", "conversationId": first["conversationId"] });
    let running = tokio::spawn(async move { other.post(&url, &body).await });
    app.db.until_executed(2).await;

    vanish(&app, id);
    // Another account reaches only a server the first one uses.
    let again = client.new_workspace().await;
    client.put(&format!("/api/workspaces/{again}/connection"), &connection()).await.ok();
    let (second, theirs) = app.connected("b@example.com").await;
    app.model.push(sql_reply("SELECT 3"));
    let answer = post(&second, &ask_url(theirs), json!({ "question": "theirs" })).await;
    assert_eq!(answer["conversationId"], first["conversationId"], "the chat number is used again");
    gate.add_permits(1);

    assert_eq!(running.await.unwrap().status, 404);
    let url = format!("/api/workspaces/{theirs}/conversations/{}", answer["conversationId"]);
    let stored = second.get(&url).await.ok();
    assert_eq!(column(stored.as_array().unwrap(), "userText"), ["theirs"]);

    // Nor a new chat in a workspace that is gone.
    let gate = app.db.hold();
    app.model.push(sql_reply("SELECT 4"));
    let (other, url) = (second.clone(), ask_url(theirs));
    let running = tokio::spawn(async move { other.post(&url, &json!({ "question": "gone" })).await });
    app.db.until_executed(4).await;
    vanish(&app, theirs);
    gate.add_permits(1);
    assert_eq!(running.await.unwrap().status, 404);
}

/// Only the first account can choose a model.
#[tokio::test]
async fn an_unusable_answer_sends_another_account_to_the_installer_for_another_model() {
    let app = TestApp::new();
    let (first, first_id) = app.connected("first@example.com").await;
    let (second, second_id) = app.connected("second@example.com").await;
    let ask_for = "ask the person who installed the app to choose the other model.";
    let cut = Canned::Cut(Box::new("prose".into()));
    for (reply, start) in [(cut, "Ask a shorter or more specific question, or "), ("prose".into(), "Try again or ")] {
        for (client, id, end) in [(&first, first_id, "choose the other model."), (&second, second_id, ask_for)] {
            app.model.push(reply.clone());
            app.model.push(reply.clone());
            let answer = post(client, &ask_url(id), json!({ "question": "how many orders" })).await;
            let reason = answer["reason"].as_str().unwrap();
            assert!(reason.ends_with(&format!("{start}{end}")), "{reason}");
            app.model.state.lock().unwrap().replies.clear();
        }
    }
}

/// `POST /ai/load` can fail with the engine's time limit, which only the first account can raise.
#[tokio::test]
async fn loading_the_model_sends_another_account_to_the_installer() {
    let app = TestApp::new();
    let (first, _) = app.connected("first@example.com").await;
    let (second, _) = app.connected("second@example.com").await;
    let said =
        "The AI did not finish within 5 seconds. Raise the AI time limit in Settings, Advanced, or choose the Light model.";
    let told = "The AI did not finish within 5 seconds. Ask the person who installed the app to raise the AI time limit or \
                choose the Light model.";
    app.model.state.lock().unwrap().status_fails = Some(said.into());
    for (client, expected) in [(&first, said), (&second, told)] {
        for reply in [client.post("/api/ai/load", &json!({})).await, client.get("/api/ai").await] {
            assert_eq!((reply.status.as_u16(), reply.json()["error"]["message"].as_str()), (502, Some(expected)));
        }
    }
}

#[tokio::test]
async fn advice_on_the_ai_settings_sends_another_account_to_the_installer() {
    let app = TestApp::new();
    let (first, first_id) = app.connected("first@example.com").await;
    let (second, second_id) = app.connected("second@example.com").await;
    let time = "The AI did not finish within 5 seconds. Raise the AI time limit in Settings, Advanced";
    let cases = [
        (
            format!("{time}, or choose the Light model."),
            "The AI did not finish within 5 seconds. Ask the person who installed the app to raise the AI time limit \
             or choose the Light model.",
        ),
        (
            format!("{time}."),
            "The AI did not finish within 5 seconds. Ask the person who installed the app to raise the AI time limit.",
        ),
        (
            "The model reply was cut off. Raise the longest answer in Settings, Advanced.".into(),
            "The model reply was cut off. Ask the person who installed the app to raise the longest answer.",
        ),
        (
            "This question with its schema needs about 9 tokens, and the AI's context is 8. Raise Context size in \
             Settings, Advanced, or exclude tables you do not need."
                .into(),
            "This question with its schema needs about 9 tokens, and the AI's context is 8. Ask the person who installed \
             the app to raise Context size, or exclude tables you do not need.",
        ),
        (
            "The question with its schema does not fit the AI's context. Raise Context size in Settings, Advanced, or \
             use fewer tables."
                .into(),
            "The question with its schema does not fit the AI's context. Ask the person who installed the app to raise \
             Context size, or use fewer tables.",
        ),
        (
            "Not enough memory. Close other programs or choose the Light model.".into(),
            "Not enough memory. Close other programs or ask the person who installed the app to choose the Light model.",
        ),
    ];
    // The words replaced are the engine's own: a change there must show here.
    let engine = include_str!("../../dbsc-ai/src/ollama.rs");
    for words in [
        "Raise the AI time limit in Settings, Advanced, or choose the Light model.",
        "Raise the longest answer in Settings, Advanced.",
        "Raise Context size in Settings, Advanced, or exclude tables you do not need.",
        "Raise Context size in Settings, Advanced, or use fewer tables.",
        "Not enough memory. Close other programs or choose the Light model.",
    ] {
        assert!(engine.contains(words), "{words}");
    }

    for (said, told) in cases {
        app.model.state.lock().unwrap().fail = Some(said.clone());
        for (client, id, expected) in [(&first, first_id, said.as_str()), (&second, second_id, told)] {
            let reply = client.post(&ask_url(id), &json!({ "question": "how many orders" })).await;
            assert_eq!((reply.status.as_u16(), reply.code().as_str()), (502, "MODEL_ERROR"));
            assert_eq!(reply.json()["error"]["message"], expected);
        }
    }
}

/// The tables the answer says were sent.
fn sent_tables(answer: &Value) -> Vec<String> {
    answer["details"]["tables"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn the_tables_picked_after_asking_back_are_the_ones_sent() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().schema = Some(large_schema());
    let (client, id) = app.connected("a@example.com").await;
    let asked = post(&client, &ask_url(id), json!({ "question": "qqq" })).await;
    assert_eq!(asked["status"], "clarify");
    app.model.push(sql_reply("SELECT 1"));

    let body = json!({ "conversationId": asked["conversationId"], "question": "qqq",
        "tables": ["public.parcel_e", "public.parcel_a"] });
    let answer = post(&client, &ask_url(id), body).await;

    assert_eq!(sent_tables(&answer), ["public.parcel_a", "public.parcel_e"]);
    let system = app.model.request(0).system.join("\n");
    assert_eq!(system.matches("\ntable public.").count(), 2, "{system}");
    assert!(system.contains("table public.parcel_a") && system.contains("table public.parcel_e"), "{system}");
    // The same question again, not a reply to the app's own: it is not told twice.
    assert_eq!(app.model.request(0).user, "Question: qqq");
}

/// Small enough to send whole: two orders-like tables that join, and one apart.
fn small_schema() -> KnowledgeModel {
    let table = |name: &str| TableInfo {
        schema: "public".into(),
        name: name.into(),
        columns: vec![ColumnInfo { name: "cust_id".into(), type_name: "integer".into(), ..Default::default() }],
        ..Default::default()
    };
    KnowledgeModel {
        dialect: "postgres".into(),
        tables: vec![table("cust"), table("ord"), table("stock")],
        joins: vec![JoinInfo {
            from: "public.ord.cust_id".into(),
            to: "public.cust.cust_id".into(),
            kind: "many-to-one".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[tokio::test]
async fn a_picked_table_of_a_small_schema_brings_only_its_parent() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().schema = Some(small_schema());
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT 1"));
    app.model.push(sql_reply("SELECT 2"));
    app.model.push(sql_reply("SELECT 3"));

    let picked = post(&client, &ask_url(id), json!({ "question": "how many", "tables": ["public.ord"] })).await;
    assert_eq!(sent_tables(&picked), ["public.ord", "public.cust"]);
    assert!(!app.model.request(0).system.join("\n").contains("public.stock"));

    // Without `tables`, also said as null, the whole small schema goes, to the same words.
    post(&client, &ask_url(id), json!({ "question": "how many" })).await;
    post(&client, &ask_url(id), json!({ "question": "how many", "tables": null })).await;
    assert!(app.model.request(1).system.join("\n").contains("table public.stock"));
    assert_eq!(app.model.request(1).system, app.model.request(2).system);
    assert_eq!(app.model.request(1).user, app.model.request(2).user);
}

#[tokio::test]
async fn tables_that_cannot_be_sent_are_refused_before_any_model_call() {
    let app = TestApp::new();
    let mut schema = large_schema();
    schema.tables[1].excluded = true;
    app.db.state.lock().unwrap().schema = Some(schema);
    let (client, id) = app.connected("a@example.com").await;
    let url = format!("/api/workspaces/{id}/knowledge");
    let mut knowledge = client.get(&url).await.ok();
    knowledge["doc"]["tables"][1]["excluded"] = json!(true);
    assert!(client.put(&url, &knowledge).await.status.is_success());
    // No engine either: the refusal does not wait for one.
    app.model.state.lock().unwrap().running = false;
    let count = "Choose 1 to 4 tables.";
    let changed = "These tables changed. Reload the page.";
    let five = ["a", "c", "d", "e", "a"].map(|n| format!("public.parcel_{n}"));

    for (tables, message) in [
        (json!([]), count),
        (json!(five), count),
        (json!(["public.nothing"]), changed),
        (json!(["public.parcel_a", "parcel_c"]), changed),
        (json!(["public.parcel_b"]), changed),
    ] {
        let reply = client.post(&ask_url(id), &json!({ "question": "qqq", "tables": tables })).await;

        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (400, "INVALID"), "{tables}");
        assert_eq!(reply.json()["error"]["message"], message, "{tables}");
    }
    assert_eq!(app.model.calls(), 0);
}

#[tokio::test]
async fn choosing_tables_under_a_draft_does_not_send_the_draft_back() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT 41"));
    app.model.push(sql_reply("SELECT 42"));
    app.model.push(sql_reply("SELECT 43"));
    let first = post(&client, &ask_url(id), json!({ "question": "orders" })).await;
    let cid = first["conversationId"].clone();
    post(&client, &ask_url(id), json!({ "conversationId": cid, "question": "only for Pune" })).await;

    let body = json!({ "conversationId": cid, "question": "only for Pune", "tables": ["public.ord_hdr"] });
    post(&client, &ask_url(id), body).await;

    assert_eq!(app.model.request(2).user, "Earlier question: orders\nEarlier SQL: SELECT 41\nQuestion: only for Pune");
}

#[tokio::test]
async fn picked_tables_ask_the_model_also_for_a_saved_question() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().allow_sql = true;
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT 1"));
    let first = post(&client, &ask_url(id), json!({ "question": "how many orders" })).await;
    let url = format!("/api/workspaces/{id}/examples");
    assert_eq!(client.post(&url, &json!({ "messageId": first["messageId"] })).await.status, 201);
    app.model.push(sql_reply("SELECT 2"));

    let body = json!({ "question": "how many orders", "tables": ["public.ord_hdr"] });
    let again = post(&client, &ask_url(id), body).await;

    assert_eq!((again["sql"].as_str(), app.model.calls()), (Some("SELECT 2"), 2));
}

/// The database of the app, saying it is SQL Server.
struct AsSqlServer(Arc<dyn TargetDatabase>);

impl TargetDatabase for AsSqlServer {
    fn kind(&self) -> DbKind {
        DbKind::SqlServer
    }

    fn check_read_only<'a>(&'a self, secret: &'a ConnectionSecret) -> BoxFuture<'a, Result<PrivilegeReport, TargetDbError>> {
        self.0.check_read_only(secret)
    }

    fn introspect<'a>(&'a self, secret: &'a ConnectionSecret) -> BoxFuture<'a, Result<KnowledgeModel, TargetDbError>> {
        self.0.introspect(secret)
    }

    fn guard(&self, sql: &str, allowed: &AllowedObjects) -> GuardResult {
        self.0.guard(sql, allowed)
    }

    fn execute<'a>(
        &'a self,
        secret: &'a ConnectionSecret,
        sql: &'a SafeSql,
        limits: QueryLimits,
        place: RunPlace,
    ) -> BoxFuture<'a, Result<QueryResult, TargetDbError>> {
        self.0.execute(secret, sql, limits, place)
    }
}

/// The words of the check for a `LIMIT` on SQL Server (`dbsc-guard`).
const NO_LIMIT: &str = "Not allowed in a query: LIMIT (SQL Server has TOP and OFFSET FETCH).";

/// The repair call made after the check refused with `reason`.
async fn repair_after(sql_server: bool, reason: &str) -> String {
    let app = TestApp::with_parts(true, false, |parts| {
        if sql_server {
            parts.databases = vec![Arc::new(AsSqlServer(parts.databases[0].clone()))];
        }
    });
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;
    let mut to = connection();
    if sql_server {
        to["kind"] = json!("sqlserver");
    }
    client.put(&format!("/api/workspaces/{id}/connection"), &to).await.ok();
    client.send("POST", &format!("/api/workspaces/{id}/introspect"), None, Vec::new()).await.ok();
    client.put("/api/ai/options", &json!({ "maxRepairs": 1 })).await.ok();
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::fixable(reason));
    app.model.push(sql_reply("SELECT o_id FROM ord_hdr LIMIT 10"));
    app.model.push(sql_reply("SELECT 1"));

    post(&client, &ask_url(id), json!({ "question": "q" })).await;

    app.model.request(1).user
}

#[tokio::test]
async fn a_refused_limit_on_sql_server_is_repaired_with_the_top_form() {
    const LINE: &str = "SQL Server has no LIMIT. Write SELECT TOP (10) ... , not LIMIT 10.\n";

    let repair = repair_after(true, NO_LIMIT).await;
    assert!(repair.contains(&format!("\nError: {NO_LIMIT}\n{LINE}")), "{repair}");

    for (sql_server, reason) in [(true, NOT_ALLOWED), (false, NO_LIMIT)] {
        let repair = repair_after(sql_server, reason).await;
        assert!(!repair.contains("SQL Server has no LIMIT"), "{repair}");
    }
}

#[tokio::test]
async fn an_answer_that_ran_gives_the_checked_text_too_also_after_a_reload() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        db.printed = Some("SELECT COUNT(*) FROM public.ord_hdr");
    }
    app.model.push(sql_reply("SELECT COUNT(*) FROM ord_hdr"));
    let answer = post(&client, &ask_url(id), json!({ "question": "How many orders?" })).await;

    assert_eq!((&answer["status"], &answer["sql"]), (&json!("answered"), &json!("SELECT COUNT(*) FROM ord_hdr")));
    assert_eq!(answer["checkedSql"], "SELECT COUNT(*) FROM public.ord_hdr");
    let chat = format!("/api/workspaces/{id}/conversations/{}", answer["conversationId"]);
    assert_eq!(client.get(&chat).await.ok()[0]["checkedSql"], answer["checkedSql"]);

    // "Run this SQL" gives the checked text of what was run, not of what is stored.
    app.db.state.lock().unwrap().printed = Some("SELECT 2 AS two");
    let url = format!("/api/workspaces/{id}/run");
    let run = post(&client, &url, json!({ "messageId": answer["messageId"], "sql": "SELECT 2 two" })).await;
    assert_eq!((&run["status"], &run["checkedSql"]), (&json!("answered"), &json!("SELECT 2 AS two")), "{run}");

    // A refused or failed run has none.
    app.db.state.lock().unwrap().errors.push_back(pg_error("no", false));
    let run = post(&client, &url, json!({ "messageId": answer["messageId"], "sql": "SELECT 3" })).await;
    assert_eq!(run["status"], "failed", "{run}");
    assert!(run.get("checkedSql").is_none(), "{run}");
    app.db.state.lock().unwrap().allow_sql = false;
    let run = post(&client, &url, json!({ "messageId": answer["messageId"], "sql": "DELETE FROM ord_hdr" })).await;
    assert_eq!(run["status"], "blocked", "{run}");
    assert!(run.get("checkedSql").is_none(), "{run}");
}

#[tokio::test]
async fn a_question_that_fails_or_is_refused_has_no_checked_text() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        db.errors.push_back(pg_error("no", false));
    }
    app.model.push(sql_reply("SELECT 1"));
    let failed = post(&client, &ask_url(id), json!({ "question": "q" })).await;
    assert_eq!(failed["status"], "failed", "{failed}");

    app.db.state.lock().unwrap().allow_sql = false;
    app.model.push(sql_reply("DELETE FROM ord_hdr"));
    let blocked = post(&client, &ask_url(id), json!({ "question": "q" })).await;
    assert_eq!(blocked["status"], "blocked", "{blocked}");

    for answer in [failed, blocked] {
        assert!(answer.get("checkedSql").is_none(), "{answer}");
        let chat = format!("/api/workspaces/{id}/conversations/{}", answer["conversationId"]);
        let history = client.get(&chat).await.ok();
        assert!(history[0].get("checkedSql").is_none(), "{history}");
    }
}
