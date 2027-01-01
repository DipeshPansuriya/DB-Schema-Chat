//! The sample workspace of a person's own computer: the shop's tables and descriptions from files built into the
//! program, with no rows and no connection. In public mode it is refused (`tests/hosted.rs`).

mod common;

use common::*;
use serde_json::{Value, json};

const NAME: &str = "Sample shop (no database)";

async fn make(client: &Client) -> (i64, String) {
    let reply = client.post("/api/workspaces/sample", &json!({})).await;
    assert_eq!(reply.status.as_u16(), 201, "{}", reply.text());
    let made = reply.json();
    let id = made["id"].as_i64().unwrap();
    assert_eq!(reply.header("location"), format!("/api/workspaces/{id}"));
    (id, made["name"].as_str().unwrap().to_string())
}

fn table<'a>(doc: &'a Value, name: &str) -> &'a Value {
    doc["tables"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("no table {name}"))
}

#[tokio::test]
async fn one_call_makes_the_shop_with_its_tables_and_descriptions() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let (wid, name) = make(&client).await;
    assert_eq!(name, NAME);

    let workspace = client.get(&format!("/api/workspaces/{wid}")).await.ok();
    assert_eq!(workspace["name"], NAME);
    assert_eq!((&workspace["hasConnection"], &workspace["tableCount"]), (&json!(false), &json!(5)));
    assert_eq!((&workspace["schemaSource"], &workspace["dialect"]), (&json!("file"), &json!("postgres")));

    let doc = client.get(&format!("/api/workspaces/{wid}/knowledge")).await.ok()["doc"].take();
    assert!(doc["description"].as_str().unwrap().starts_with("Retail orders."), "{}", doc["description"]);
    assert_eq!(table(&doc, "cust_mst")["meaning"], "One row per customer");
    let status = table(&doc, "ord_hdr")["columns"].as_array().unwrap().iter().find(|c| c["name"] == "sts").unwrap();
    assert_eq!(status["values"]["C"], "Cancelled");

    let sources = client.get(&format!("/api/workspaces/{wid}/sources")).await.ok();
    let mut files: Vec<&str> = sources.as_array().unwrap().iter().map(|s| s["fileName"].as_str().unwrap()).collect();
    files.sort_unstable();
    assert_eq!(files, ["description.md", "dictionary.csv"]);

    // Nothing was connected, run or put to a model.
    let state = app.db.state.lock().unwrap();
    assert!(state.secrets.is_empty() && state.executed.is_empty());
    assert_eq!(app.model.calls(), 0);
}

#[tokio::test]
async fn a_question_on_the_sample_gives_a_draft_that_is_not_run() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let (wid, _) = make(&client).await;
    app.db.state.lock().unwrap().allow_sql = true;
    app.model.push(sql_reply("SELECT COUNT(*) FROM ord_hdr"));
    let answer = client.post(&format!("/api/workspaces/{wid}/ask"), &json!({ "question": "How many orders?" })).await.ok();
    assert_eq!(answer["status"], "not_run", "{answer}");
    assert!(app.db.state.lock().unwrap().executed.is_empty());
}

#[tokio::test]
async fn each_further_sample_has_its_own_name() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let (_, first) = make(&client).await;
    let (second_id, second) = make(&client).await;
    let (_, third) = make(&client).await;
    assert_eq!([first, second, third], [NAME.to_string(), format!("{NAME} 2"), format!("{NAME} 3")]);
    assert_eq!(client.delete(&format!("/api/workspaces/{second_id}")).await.status.as_u16(), 204);
    assert_eq!(make(&client).await.1, format!("{NAME} 2"));

    // The names are counted for one account, and another sees none of these.
    let other = app.signed_in("b@example.com").await;
    assert_eq!(make(&other).await.1, NAME);
    assert_eq!(other.get("/api/workspaces").await.ok().as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn only_a_signed_in_screen_makes_one() {
    let app = TestApp::new();
    assert_eq!(app.client().post("/api/workspaces/sample", &json!({})).await.status.as_u16(), 401);
    let mut client = app.signed_in("a@example.com").await;
    client.csrf = false;
    assert_eq!(client.post("/api/workspaces/sample", &json!({})).await.code(), "CSRF");
    client.csrf = true;
    assert_eq!(client.get("/api/workspaces").await.ok(), json!([]));
}
