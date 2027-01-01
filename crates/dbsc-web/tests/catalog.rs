//! ADR 0004 (H1 c, M1, M3 a): what a query may read comes from the stored catalog of the last schema read; the
//! knowledge document can only narrow it; the account is checked again before every run.

mod common;

use common::*;
use dbsc_core::AllowedObjects;
use serde_json::{Value, json};

const AGAIN: &str = "The schema of this database has not been read yet. Read the schema again.";

fn column(name: &str) -> Value {
    json!({ "name": name, "type": "text" })
}

/// The stored document, changed by `edit` and saved through the API.
async fn put_edited(client: &Client, id: i64, edit: impl Fn(&mut Value)) {
    let url = format!("/api/workspaces/{id}/knowledge");
    let saved = client.get(&url).await.ok();
    let mut doc = saved["doc"].clone();
    edit(&mut doc);
    client.put(&url, &json!({ "version": saved["version"], "doc": doc })).await.ok();
}

/// Writes the stored document past the API, as a data folder of before this change can hold it.
fn store_edited(app: &TestApp, id: i64, edit: impl Fn(&mut Value)) {
    let db = app.store.connect().unwrap();
    let json: String = db.query_row("SELECT doc_json FROM knowledge WHERE workspace_id=?1", [id], |r| r.get(0)).unwrap();
    let mut doc: Value = serde_json::from_str(&json).unwrap();
    edit(&mut doc);
    db.execute("UPDATE knowledge SET doc_json=?1 WHERE workspace_id=?2", (doc.to_string(), id)).unwrap();
}

fn add_unknown(doc: &mut Value) {
    let columns = doc["tables"][0]["columns"].as_array_mut().unwrap();
    columns.extend([column("row_to_json"), column("pg_column_size")]);
    let tables = doc["tables"].as_array_mut().unwrap();
    tables.push(json!({ "schema": "pg_catalog", "name": "pg_settings", "columns": [column("name")] }));
    tables.push(json!({ "schema": "public", "name": "ghost", "columns": [column("x")] }));
}

/// The tables of the stored document, each with its column names.
async fn stored(client: &Client, id: i64) -> Vec<(String, Vec<String>)> {
    let saved = client.get(&format!("/api/workspaces/{id}/knowledge")).await.ok();
    let text = |v: &Value| v.as_str().unwrap().to_string();
    saved["doc"]["tables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (text(&t["name"]), t["columns"].as_array().unwrap().iter().map(|c| text(&c["name"])).collect()))
        .collect()
}

fn only_the_real_one() -> Vec<(String, Vec<String>)> {
    vec![("ord_hdr".into(), vec!["o_id".into()])]
}

async fn ask(app: &TestApp, client: &Client, id: i64) -> Reply {
    app.model.push(sql_reply("SELECT 1"));
    client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "q" })).await
}

fn allowed(app: &TestApp) -> AllowedObjects {
    app.db.state.lock().unwrap().last_allowed.clone().expect("the guard was asked")
}

fn executed(app: &TestApp) -> usize {
    app.db.state.lock().unwrap().executed.len()
}

fn catalog_rows(app: &TestApp) -> i64 {
    app.store.connect().unwrap().query_row("SELECT COUNT(*) FROM catalog", [], |r| r.get(0)).unwrap()
}

#[tokio::test]
async fn h1_added_columns_in_knowledge_are_ignored() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    put_edited(&client, id, add_unknown).await;

    ask(&app, &client, id).await.ok();
    assert_eq!(allowed(&app).tables, ["public.ord_hdr"]);
    assert_eq!(allowed(&app).columns.unwrap()["public.ord_hdr"], ["o_id"]);

    // Also when the document reached the store another way: the catalog alone says what exists.
    store_edited(&app, id, add_unknown);
    ask(&app, &client, id).await.ok();
    assert_eq!(allowed(&app).tables, ["public.ord_hdr"]);
    assert_eq!(allowed(&app).columns.unwrap()["public.ord_hdr"], ["o_id"]);
    assert_eq!(allowed(&app).catalog["public.ord_hdr"], ["o_id"]);
    // The types come from the catalog too, never from the document.
    assert_eq!(allowed(&app).types["public.ord_hdr"].keys().collect::<Vec<_>>(), ["o_id"]);
    assert!(!app.model.sent(app.model.calls() - 1).contains("pg_settings"), "nor is the model told of it");
}

/// The document narrows: an unlisted or excluded column or table is not offered, and the run still compares the
/// whole catalog list.
#[tokio::test]
async fn the_document_can_only_narrow_the_catalog() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;

    put_edited(&client, id, |doc| doc["tables"][0]["columns"][0]["excluded"] = true.into()).await;
    ask(&app, &client, id).await.ok();
    assert!(allowed(&app).columns.unwrap()["public.ord_hdr"].is_empty());
    assert_eq!(allowed(&app).catalog["public.ord_hdr"], ["o_id"]);

    put_edited(&client, id, |doc| doc["tables"][0]["columns"] = json!([])).await;
    ask(&app, &client, id).await.ok();
    assert!(allowed(&app).columns.unwrap()["public.ord_hdr"].is_empty());

    put_edited(&client, id, |doc| doc["tables"] = json!([])).await;
    assert_eq!(ask(&app, &client, id).await.code(), "NO_SCHEMA");
}

#[tokio::test]
async fn m3_put_knowledge_drops_unknown_tables_and_columns() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;

    put_edited(&client, id, |doc| {
        add_unknown(doc);
        doc["tables"][0]["meaning"] = "kept".into();
    })
    .await;

    assert_eq!(stored(&client, id).await, only_the_real_one());
    let saved = client.get(&format!("/api/workspaces/{id}/knowledge")).await.ok();
    assert_eq!(saved["doc"]["tables"][0]["meaning"], "kept");
}

#[tokio::test]
async fn m3_upload_adds_none() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    store_edited(&app, id, add_unknown);

    let csv = b"table,column,meaning\nord_hdr,,One row per order\npg_catalog.pg_settings,name,x\nnew_one,c,y\n";
    client.upload(&format!("/api/workspaces/{id}/sources"), "file", "d.csv", csv).await.ok();

    assert_eq!(stored(&client, id).await, only_the_real_one());
}

#[tokio::test]
async fn catalog_is_deleted_when_the_connection_changes() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    assert_eq!(catalog_rows(&app), 1);

    // A refused save changes nothing.
    app.db.state.lock().unwrap().rights = vec!["INSERT on public.ord_hdr".into()];
    client.put(&format!("/api/workspaces/{id}/connection"), &connection()).await;
    assert_eq!(catalog_rows(&app), 1);
    app.db.state.lock().unwrap().rights.clear();

    client.put(&format!("/api/workspaces/{id}/connection"), &connection()).await.ok();
    assert_eq!(catalog_rows(&app), 0);
}

#[tokio::test]
async fn no_catalog_means_read_the_schema_again() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().allow_sql = true;
    let (client, id) = app.connected("a@example.com").await;
    let message = ask(&app, &client, id).await.ok()["messageId"].clone();
    client.put(&format!("/api/workspaces/{id}/connection"), &connection()).await.ok();
    let (calls, ran) = (app.model.calls(), executed(&app));
    let said = |reply: Reply| {
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_SCHEMA"));
        assert_eq!(reply.json()["error"]["message"], AGAIN);
    };

    said(client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "q" })).await);
    said(client.post(&format!("/api/workspaces/{id}/run"), &json!({ "messageId": message, "sql": "SELECT 1" })).await);
    // Saving and uploading would drop every table of the document, so they wait for the schema read too.
    let url = format!("/api/workspaces/{id}/knowledge");
    let saved = client.get(&url).await.ok();
    said(client.put(&url, &json!({ "version": saved["version"], "doc": saved["doc"] })).await);
    said(client.upload(&format!("/api/workspaces/{id}/sources"), "file", "d.csv", b"table,column,meaning\n").await);
    assert_eq!((app.model.calls(), executed(&app)), (calls, ran));
    assert_eq!(stored(&client, id).await, only_the_real_one(), "nothing was lost");

    client.send("POST", &format!("/api/workspaces/{id}/introspect"), None, Vec::new()).await.ok();
    assert_eq!(ask(&app, &client, id).await.ok()["status"], "answered");
}

/// The fake checks the account in `execute`, as the databases do; `dbsc-db/tests/walls.rs` shows it live.
#[tokio::test]
async fn m1_account_is_checked_before_every_run() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().allow_sql = true;
    let (client, id) = app.connected("a@example.com").await;
    client.put("/api/ai/options", &json!({ "maxRepairs": 1 })).await.ok();
    let first = ask(&app, &client, id).await.ok();
    assert_eq!(first["status"], "answered");

    app.db.state.lock().unwrap().rights = vec!["INSERT on public.ord_hdr".into()];
    let calls = app.model.calls();
    let asked = ask(&app, &client, id).await.ok();
    let run = json!({ "messageId": first["messageId"], "sql": "SELECT 1" });
    let ran = client.post(&format!("/api/workspaces/{id}/run"), &run).await.ok();

    for answer in [&asked, &ran] {
        assert_eq!(answer["status"], "failed", "{answer}");
        assert!(answer["reason"].as_str().unwrap().contains("can change data"), "{answer}");
        assert_eq!(answer["rows"], json!([]));
    }
    assert_eq!(app.model.calls(), calls + 1, "a refused account is not worth a repair");
    assert_eq!(executed(&app), 1);
}

#[tokio::test]
async fn an_account_with_row_functions_is_refused_and_told_what_to_revoke() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().row_functions = vec!["public.peek(record)".into()];
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;

    let reply = client.put(&format!("/api/workspaces/{id}/connection"), &connection()).await;

    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "ACCOUNT_CAN_WRITE"));
    let error = reply.json()["error"].clone();
    assert_eq!(error["rights"], json!(["public.peek(record)"]));
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("public.peek(record)") && message.contains("also from PUBLIC"), "{message}");
    assert_eq!(client.get(&format!("/api/workspaces/{id}/connection")).await.status, 404);
}

/// N1: a connection saved without a schema read is told to read it, not to connect, and the screens can
/// see which of the two it is. The read uses the stored password.
#[tokio::test]
async fn a_saved_connection_without_a_schema_read_says_so() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;
    let url = format!("/api/workspaces/{id}");
    let upload = async || client.upload(&format!("{url}/sources"), "file", "d.csv", b"table,column,meaning\n").await;
    let said = |reply: Reply| {
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_SCHEMA"));
        reply.json()["error"]["message"].as_str().unwrap().to_string()
    };

    assert_eq!(said(upload().await), "Connect the database first, so uploads can be matched to real tables.");
    client.put(&format!("{url}/connection"), &connection()).await.ok();
    assert_eq!(said(upload().await), AGAIN);
    let schema_read = async || client.get(&format!("{url}/connection")).await.ok()["schemaRead"].clone();
    assert_eq!(schema_read().await, json!(false));

    client.send("POST", &format!("{url}/introspect"), None, Vec::new()).await.ok();
    assert_eq!(schema_read().await, json!(true));
    upload().await.ok();
}
