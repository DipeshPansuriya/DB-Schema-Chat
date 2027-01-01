//! A workspace with a schema file and no database connection (ADR 0006): the schema route, removing a connection,
//! asking without one, and what a schema read lists as changed.

mod common;

use common::*;
use dbsc_core::{ColumnInfo, KnowledgeModel, Rejection, Store, TableInfo};
use serde_json::{Value, json};

const FILE: &str = "CREATE TABLE ord_hdr (o_id int PRIMARY KEY, sts char(1));\n\
                    CREATE TABLE ord_ln (o_id int REFERENCES ord_hdr (o_id), qty int);\n\
                    CREATE VIEW v AS SELECT 1;\n";
const SQL: &str = "SELECT COUNT(*) FROM ord_hdr";

async fn put_file(client: &Client, wid: i64, dialect: &str, content: &[u8]) -> Reply {
    let mut body = b"--XbX\r\nContent-Disposition: form-data; name=\"file\"; filename=\"shop.sql\"\r\n\r\n".to_vec();
    body.extend_from_slice(content);
    body.extend_from_slice(b"\r\n--XbX--\r\n");
    let path = format!("/api/workspaces/{wid}/schema?dialect={dialect}");
    client.send("PUT", &path, Some("multipart/form-data; boundary=XbX"), body).await
}

/// A signed-in user with a workspace that has only the schema file.
async fn from_file(app: &TestApp) -> (Client, i64) {
    let client = app.signed_in("file@example.com").await;
    let wid = client.new_workspace().await;
    put_file(&client, wid, "postgres", FILE.as_bytes()).await.ok();
    app.db.state.lock().unwrap().allow_sql = true;
    (client, wid)
}

async fn ask(client: &Client, wid: i64, question: &str) -> Value {
    client.post(&format!("/api/workspaces/{wid}/ask"), &json!({ "question": question })).await.ok()
}

async fn knowledge(client: &Client, wid: i64) -> Value {
    client.get(&format!("/api/workspaces/{wid}/knowledge")).await.ok()
}

fn count(app: &TestApp, sql: &str) -> i64 {
    app.store.connect().unwrap().query_row(sql, [], |r| r.get(0)).unwrap()
}

fn nothing_reached_a_database(app: &TestApp) {
    let state = app.db.state.lock().unwrap();
    assert!(state.secrets.is_empty(), "no connection was made");
    assert!(state.executed.is_empty(), "nothing was run");
}

#[tokio::test]
async fn a_schema_file_becomes_the_schema_of_the_workspace() {
    let app = TestApp::new();
    let client = app.signed_in("file@example.com").await;
    let wid = client.new_workspace().await;
    let before = client.get(&format!("/api/workspaces/{wid}")).await.ok();
    assert_eq!((&before["schemaSource"], &before["dialect"]), (&Value::Null, &Value::Null));

    let answer = put_file(&client, wid, "postgres", FILE.as_bytes()).await.ok();
    assert_eq!(answer["schemaSource"], "file");
    assert_eq!(answer["dialect"], "postgres");
    assert_eq!(answer["fileName"], "shop.sql");
    assert!(answer["readAt"].as_str().unwrap().ends_with('Z'));
    assert_eq!((&answer["tables"], &answer["columns"], &answer["joins"]), (&json!(2), &json!(4), &json!(1)));
    assert_eq!((&answer["leftOut"], &answer["skipped"], &answer["unknown"]), (&json!([]), &json!([]), &json!([])));
    assert_eq!(answer["ignored"], 1);
    assert_eq!((&answer["added"], &answer["removed"]), (&json!(2), &json!(0)));

    assert_eq!(knowledge(&client, wid).await["doc"]["tables"][0]["name"], "ord_hdr");
    for path in [format!("/api/workspaces/{wid}"), "/api/workspaces".to_string()] {
        let mut workspace = client.get(&path).await.ok();
        if workspace.is_array() {
            workspace = workspace[0].take();
        }
        assert_eq!(workspace["schemaSource"], "file", "{path}");
        assert_eq!(workspace["dialect"], "postgres", "{path}");
        assert_eq!(workspace["hasConnection"], false, "{path}");
        assert_eq!(workspace["tableCount"], 2, "{path}");
    }
    let one = client.get(&format!("/api/workspaces/{wid}")).await.ok();
    assert_eq!(one["schemaFile"], "shop.sql");
    assert_eq!(one["schemaReadAt"], answer["readAt"]);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM sources"), 0, "the schema file is not a details file");
    nothing_reached_a_database(&app);
}

#[tokio::test]
async fn a_second_file_replaces_the_schema_and_keeps_what_people_wrote() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    let mut stored = knowledge(&client, wid).await;
    stored["doc"]["tables"][0]["meaning"] = "Order header".into();
    stored["doc"]["tables"][1]["excluded"] = true.into();
    let path = format!("/api/workspaces/{wid}/knowledge");
    client.put(&path, &json!({ "version": stored["version"], "doc": stored["doc"] })).await.ok();

    let file = "CREATE TABLE ord_hdr (o_id int, o_dt date);\nCREATE TABLE ord_ln (o_id int);\n";
    let answer = put_file(&client, wid, "postgres", file.as_bytes()).await.ok();
    assert_eq!((&answer["added"], &answer["removed"]), (&json!(0), &json!(0)));
    let doc = knowledge(&client, wid).await["doc"].clone();
    assert_eq!(doc["tables"][0]["meaning"], "Order header");
    assert_eq!(doc["tables"][1]["excluded"], true);
    assert_eq!(doc["tables"][0]["columns"][1]["name"], "o_dt");

    let answer = put_file(&client, wid, "sqlserver", b"CREATE TABLE Other (id int);").await.ok();
    assert_eq!((&answer["dialect"], &answer["added"], &answer["removed"]), (&json!("sqlserver"), &json!(1), &json!(2)));
    assert_eq!(knowledge(&client, wid).await["doc"]["dialect"], "sqlserver");
}

#[tokio::test]
async fn a_refused_file_or_request_changes_nothing() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    let before = knowledge(&client, wid).await;
    let large = format!("CREATE TABLE big (id int);\n{}", "-- x\n".repeat(500_000));
    for (content, said) in [(&b"CREATE VIEW v AS SELECT 1;"[..], "table"), (large.as_bytes(), "2 MB")] {
        let reply = put_file(&client, wid, "postgres", content).await;
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "BAD_FILE"), "{}", reply.text());
        assert!(reply.text().contains(said), "{}", reply.text());
    }
    for dialect in ["", "mysql"] {
        let reply = put_file(&client, wid, dialect, FILE.as_bytes()).await;
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (400, "INVALID"));
    }
    let path = format!("/api/workspaces/{wid}/schema?dialect=postgres");
    assert_eq!(client.send("PUT", &path, None, Vec::new()).await.status, 400);
    assert_eq!(put_file(&client, wid, "postgres", b"").await.status, 400);
    let huge = vec![b' '; 11 * 1024 * 1024];
    assert_eq!(put_file(&client, wid, "postgres", &huge).await.status, 413);

    let other = app.signed_in("other@example.com").await;
    assert_eq!(put_file(&other, wid, "postgres", FILE.as_bytes()).await.status, 404);
    assert_eq!(put_file(&app.client(), wid, "postgres", FILE.as_bytes()).await.status, 401);
    assert_eq!(knowledge(&client, wid).await, before);
}

#[tokio::test]
async fn a_workspace_with_a_connection_takes_no_schema_file() {
    let app = TestApp::new();
    let (client, wid) = app.connected("owner@example.com").await;
    let before = knowledge(&client, wid).await;
    let reply = put_file(&client, wid, "postgres", FILE.as_bytes()).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (409, "HAS_CONNECTION"));
    assert_eq!(knowledge(&client, wid).await, before);
    let workspace = client.get(&format!("/api/workspaces/{wid}")).await.ok();
    assert_eq!((&workspace["schemaSource"], &workspace["dialect"]), (&json!("database"), &json!("postgres")));
    assert_eq!(workspace["schemaFile"], Value::Null);
}

#[tokio::test]
async fn on_one_computer_a_schema_file_of_1_5_mb_is_taken() {
    let app = TestApp::new();
    let client = app.signed_in("file@example.com").await;
    let wid = client.new_workspace().await;
    let rows = format!("SET client_encoding = 'UTF8'; -- {}\n", "x".repeat(2000)).repeat(750);
    let file = format!("{FILE}{rows}");
    assert!(file.len() > 1500 * 1000);
    assert_eq!(put_file(&client, wid, "postgres", file.as_bytes()).await.ok()["tables"], 2);
}

#[tokio::test]
async fn details_files_are_matched_to_the_schema_of_the_file() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    let path = format!("/api/workspaces/{wid}/sources");
    let csv = b"table,column,meaning,joins_to,values\nord_hdr,sts,Status,,";
    client.upload(&path, "file", "d.csv", csv).await.ok();
    client.upload(&path, "file", "c.sql", b"COMMENT ON TABLE ord_ln IS 'Order lines';").await.ok();
    let doc = knowledge(&client, wid).await["doc"].clone();
    assert_eq!(doc["tables"][0]["columns"][1]["meaning"], "Status");
    assert_eq!(doc["tables"][1]["meaning"], "Order lines");
}

#[tokio::test]
async fn a_question_without_a_connection_gets_sql_that_is_not_run() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    app.model.push(sql_reply(SQL));
    let answer = ask(&client, wid, "How many orders?").await;
    assert_eq!(answer["status"], "not_run", "{answer}");
    assert_eq!(answer["sql"], SQL);
    assert_eq!((&answer["columns"], &answer["rows"], &answer["ms"]), (&json!([]), &json!([]), &json!(0)));
    assert_eq!((&answer["reason"], &answer["repairs"], &answer["truncated"]), (&json!(""), &json!(0), &json!(false)));
    assert_eq!(answer["details"]["dbMs"], Value::Null);
    nothing_reached_a_database(&app);

    // The guard checked it against the file's tables.
    let allowed = app.db.state.lock().unwrap().last_allowed.clone().unwrap();
    assert_eq!(allowed.tables, ["public.ord_hdr", "public.ord_ln"]);
    assert_eq!(allowed.case_sensitive, None);

    let cid = &answer["conversationId"];
    let turns = client.get(&format!("/api/workspaces/{wid}/conversations/{cid}")).await.ok();
    assert_eq!((&turns[0]["status"], &turns[0]["sql"]), (&json!("not_run"), &json!(SQL)));
    let verdicts: String =
        app.store.connect().unwrap().query_row("SELECT group_concat(verdict) FROM audit_log", [], |r| r.get(0)).unwrap();
    assert_eq!(verdicts, "not_run");

    let run = json!({ "messageId": answer["messageId"], "sql": SQL });
    let reply = client.post(&format!("/api/workspaces/{wid}/run"), &run).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_CONNECTION"));
    nothing_reached_a_database(&app);
}

#[tokio::test]
async fn a_refusal_of_the_guard_is_repaired_and_a_second_one_stays_blocked() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    client.put("/api/ai/options", &json!({ "maxRepairs": 1 })).await.ok();
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::fixable("Column x is not in the schema."));
    app.model.push(sql_reply("SELECT x FROM ord_hdr"));
    app.model.push(sql_reply(SQL));
    let answer = ask(&client, wid, "How many orders?").await;
    assert_eq!((&answer["status"], &answer["repairs"]), (&json!("not_run"), &json!(1)), "{answer}");
    assert!(app.model.sent(1).contains("Column x is not in the schema."));

    app.db.state.lock().unwrap().allow_sql = false;
    for _ in 0..5 {
        app.model.push(sql_reply("SELECT y FROM ord_hdr"));
    }
    let answer = ask(&client, wid, "How many lines?").await;
    assert_eq!(answer["status"], "blocked", "{answer}");
    nothing_reached_a_database(&app);
}

#[tokio::test]
async fn without_a_connection_or_a_schema_there_is_nothing_to_ask() {
    let app = TestApp::new();
    let client = app.signed_in("none@example.com").await;
    let wid = client.new_workspace().await;
    let reply = client.post(&format!("/api/workspaces/{wid}/ask"), &json!({ "question": "How many?" })).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_CONNECTION"));
    assert!(reply.text().contains("schema file"), "{}", reply.text());
    assert_eq!(app.model.calls(), 0);
}

#[tokio::test]
async fn a_schema_replaced_while_the_model_works_makes_the_answer_stale() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    let holds = std::sync::Arc::new(tokio::sync::Semaphore::new(0));
    app.model.state.lock().unwrap().holds = Some(holds.clone());
    app.model.push(sql_reply(SQL));
    let (asking, question) = (client.clone(), "How many orders?");
    let answer =
        tokio::spawn(async move { asking.post(&format!("/api/workspaces/{wid}/ask"), &json!({ "question": question })).await });
    while app.model.calls() == 0 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    put_file(&client, wid, "postgres", b"CREATE TABLE other (id int);").await.ok();
    holds.add_permits(1);
    let reply = answer.await.unwrap();
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (409, "STALE"), "{}", reply.text());
    nothing_reached_a_database(&app);
}

#[tokio::test]
async fn a_question_cannot_be_saved_without_a_connection() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    app.model.push(sql_reply(SQL));
    let answer = ask(&client, wid, "How many orders?").await;
    let path = format!("/api/workspaces/{wid}/examples");
    for body in [
        json!({ "messageId": answer["messageId"] }),
        json!({ "messageId": answer["messageId"], "sql": SQL }),
        json!({ "question": "How many orders?", "sql": SQL }),
    ] {
        let reply = client.post(&path, &body).await;
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_CONNECTION"), "{body}");
        assert!(reply.text().contains("saved"), "{}", reply.text());
    }
    assert_eq!(count(&app, "SELECT COUNT(*) FROM examples"), 0);
}

#[tokio::test]
async fn a_connection_added_later_takes_the_place_of_the_file() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    let mut stored = knowledge(&client, wid).await;
    stored["doc"]["tables"][0]["meaning"] = "Order header".into();
    let path = format!("/api/workspaces/{wid}/knowledge");
    client.put(&path, &json!({ "version": stored["version"], "doc": stored["doc"] })).await.ok();

    client.put(&format!("/api/workspaces/{wid}/connection"), &connection()).await.ok();
    let reply = client.post(&format!("/api/workspaces/{wid}/ask"), &json!({ "question": "How many?" })).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_SCHEMA"));

    let read = client.send("POST", &format!("/api/workspaces/{wid}/introspect"), None, Vec::new()).await.ok();
    assert_eq!((&read["added"], &read["removed"]), (&json!(0), &json!(1)));
    assert_eq!(
        read["differences"],
        json!({
            "tablesGone": ["public.ord_ln"], "tablesNew": [], "columnsGone": ["public.ord_hdr.sts"], "columnsNew": [],
            "typesChanged": [], "joinsGone": [{ "from": "public.ord_ln.o_id", "to": "public.ord_hdr.o_id" }]
        })
    );
    assert_eq!(knowledge(&client, wid).await["doc"]["tables"][0]["meaning"], "Order header");
    let workspace = client.get(&format!("/api/workspaces/{wid}")).await.ok();
    assert_eq!((&workspace["schemaSource"], &workspace["schemaFile"]), (&json!("database"), &Value::Null));

    app.model.push(sql_reply(SQL));
    assert_eq!(ask(&client, wid, "How many orders?").await["status"], "answered");
    assert_eq!(app.db.state.lock().unwrap().executed, [SQL]);
}

#[tokio::test]
async fn a_schema_read_lists_new_and_changed_columns_and_at_most_50_of_each() {
    let app = TestApp::new();
    let (client, wid) = app.connected("owner@example.com").await;
    let column = |name: String, type_name: &str| ColumnInfo { name, type_name: type_name.into(), ..Default::default() };
    let table = |name: String, columns| TableInfo { schema: "public".into(), name, columns, ..Default::default() };
    let mut tables = vec![table("ord_hdr".into(), vec![column("o_id".into(), "bigint"), column("o_dt".into(), "date")])];
    tables.extend((0..60).map(|i| table(format!("t{i:02}"), vec![column("id".into(), "integer")])));
    app.db.state.lock().unwrap().schema = Some(KnowledgeModel { dialect: "postgres".into(), tables, ..Default::default() });
    let path = format!("/api/workspaces/{wid}/introspect");
    let read = client.send("POST", &path, None, Vec::new()).await.ok();
    let differences = &read["differences"];
    assert_eq!(differences["tablesNew"].as_array().unwrap().len(), 50);
    assert_eq!(differences["columnsNew"], json!(["public.ord_hdr.o_dt"]));
    assert_eq!(differences["typesChanged"], json!([{ "column": "public.ord_hdr.o_id", "was": "integer", "now": "bigint" }]));
    // Nothing changed since: nothing is listed.
    let again = client.send("POST", &path, None, Vec::new()).await.ok();
    assert_eq!(again.get("differences"), None);
}

#[tokio::test]
async fn removing_a_connection_keeps_the_schema_and_erases_the_password() {
    let app = TestApp::new();
    let (client, wid) = app.connected("owner@example.com").await;
    let other = app.signed_in("other@example.com").await;
    let path = format!("/api/workspaces/{wid}/connection");
    assert_eq!(other.delete(&path).await.status, 404);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM connections"), 1);

    assert_eq!(client.delete(&path).await.status, 204);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM connections"), 0);
    assert_eq!(client.delete(&path).await.status, 404);
    assert_eq!(client.get(&path).await.status, 404);
    let workspace = client.get(&format!("/api/workspaces/{wid}")).await.ok();
    assert_eq!((&workspace["schemaSource"], &workspace["dialect"]), (&json!("database"), &json!("postgres")));
    assert_eq!(workspace["hasConnection"], false);

    let (secrets, introspect) = (app.db.state.lock().unwrap().secrets.len(), format!("/api/workspaces/{wid}/introspect"));
    assert_eq!(client.send("POST", &introspect, None, Vec::new()).await.code(), "NO_CONNECTION");
    app.db.state.lock().unwrap().allow_sql = true;
    app.model.push(sql_reply(SQL));
    assert_eq!(ask(&client, wid, "How many orders?").await["status"], "not_run");
    assert_eq!(app.db.state.lock().unwrap().secrets.len(), secrets);
    assert!(app.db.state.lock().unwrap().executed.is_empty());
    // A file may now replace the schema.
    assert_eq!(put_file(&client, wid, "postgres", FILE.as_bytes()).await.ok()["schemaSource"], "file");
}

#[tokio::test]
async fn a_saved_question_is_shown_and_not_run_after_the_connection_is_removed() {
    let app = TestApp::new();
    let (client, wid) = app.connected("owner@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    let saved = json!({ "question": "How many orders?", "sql": SQL });
    client.post(&format!("/api/workspaces/{wid}/examples"), &saved).await.ok();
    app.db.state.lock().unwrap().executed.clear();
    assert_eq!(client.delete(&format!("/api/workspaces/{wid}/connection")).await.status, 204);

    let answer = ask(&client, wid, "How many orders?").await;
    assert_eq!((&answer["status"], &answer["model"], &answer["sql"]), (&json!("not_run"), &json!("saved"), &json!(SQL)));
    assert!(answer["explanation"].as_str().unwrap().starts_with("Saved answer from "), "{answer}");
    assert_eq!(app.model.calls(), 0);
    assert!(app.db.state.lock().unwrap().executed.is_empty());
    let list = client.get(&format!("/api/workspaces/{wid}/examples")).await.ok();
    assert_eq!(list[0]["problem"], Value::Null);
    // A schema file in its place is checked against again.
    put_file(&client, wid, "postgres", FILE.as_bytes()).await.ok();
    app.db.state.lock().unwrap().allow_sql = false;
    let list = client.get(&format!("/api/workspaces/{wid}/examples")).await.ok();
    assert!(list[0]["problem"].is_string(), "{list}");
}

// ADR 0006, section 3: without a connection the saved list is checked against the stored schema, also one that was
// read from a database.
#[tokio::test]
async fn the_saved_list_is_checked_against_the_schema_once_the_connection_is_removed() {
    let app = TestApp::new();
    let (client, wid) = app.connected("owner@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    let saved = json!({ "question": "How many orders?", "sql": SQL });
    client.post(&format!("/api/workspaces/{wid}/examples"), &saved).await.ok();
    assert_eq!(client.delete(&format!("/api/workspaces/{wid}/connection")).await.status, 204);

    app.db.state.lock().unwrap().allow_sql = false;
    let list = client.get(&format!("/api/workspaces/{wid}/examples")).await.ok();
    assert!(list[0]["problem"].is_string(), "{list}");
}

#[tokio::test]
async fn a_removed_connection_leaves_no_older_copy_beside_the_store_and_keeps_its_name_rule() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().case_sensitive = Some(true);
    let (client, wid) = app.connected("owner@example.com").await;
    // Held open, so that closing the last connection does not tidy the log away by itself.
    let held = app.store.connect().unwrap();
    let saved = || held.query_row("SELECT COUNT(*) FROM connections", [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(saved(), 1);

    assert_eq!(client.delete(&format!("/api/workspaces/{wid}/connection")).await.status, 204);
    let log = std::fs::metadata(app.data.path().join("app.db-wal")).map_or(0, |file| file.len());
    assert_eq!(log, 0, "the log is cut back");
    assert_eq!(saved(), 0);

    app.db.state.lock().unwrap().allow_sql = true;
    app.model.push(sql_reply(SQL));
    assert_eq!(ask(&client, wid, "How many orders?").await["status"], "not_run");
    assert_eq!(app.db.state.lock().unwrap().last_allowed.as_ref().unwrap().case_sensitive, Some(true));
}

#[tokio::test]
async fn a_connection_is_not_removed_while_a_question_runs() {
    let app = TestApp::new();
    let (client, wid) = app.connected("owner@example.com").await;
    app.db.state.lock().unwrap().allow_sql = true;
    let gate = app.db.hold();
    app.model.push(sql_reply(SQL));
    let asking = client.clone();
    let answer = tokio::spawn(async move { ask(&asking, wid, "How many orders?").await });
    app.db.until_executed(1).await;
    let reply = client.delete(&format!("/api/workspaces/{wid}/connection")).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (409, "BUSY"));
    gate.add_permits(1);
    assert_eq!(answer.await.unwrap()["status"], "answered");
    assert_eq!(count(&app, "SELECT COUNT(*) FROM connections"), 1);
}

#[test]
fn a_data_folder_from_before_gets_the_new_columns() {
    let folder = tempfile::tempdir().unwrap();
    let old = Store::open(folder.path()).unwrap();
    let db = old.connect().unwrap();
    db.execute_batch(
        "DROP TABLE catalog;
         CREATE TABLE catalog (workspace_id INTEGER PRIMARY KEY, doc_json TEXT NOT NULL, read_at TEXT NOT NULL);
         INSERT INTO catalog VALUES (1, '{}', '2026-12-01T00:00:00Z')",
    )
    .unwrap();
    let store = Store::open(folder.path()).unwrap();
    let row: (String, Option<String>) =
        store.connect().unwrap().query_row("SELECT source, file_name FROM catalog", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(row, ("read".to_string(), None));
}

#[tokio::test]
async fn a_new_comment_shows_and_a_typed_text_stays_also_when_no_origin_was_sent() {
    let app = TestApp::new();
    let client = app.signed_in("file@example.com").await;
    let wid = client.new_workspace().await;
    let file = |a: &str, b: &str| {
        format!("CREATE TABLE a (id int); CREATE TABLE b (id int);\nCOMMENT ON TABLE a IS '{a}';\nCOMMENT ON TABLE b IS '{b}';")
    };
    put_file(&client, wid, "postgres", file("one", "one").as_bytes()).await.ok();
    let mut stored = knowledge(&client, wid).await;
    stored["doc"]["tables"][1]["meaning"] = "typed".into();
    let path = format!("/api/workspaces/{wid}/knowledge");
    client.put(&path, &json!({ "version": stored["version"], "doc": stored["doc"] })).await.ok();

    put_file(&client, wid, "postgres", file("two", "two").as_bytes()).await.ok();

    let doc = knowledge(&client, wid).await["doc"].clone();
    assert_eq!((&doc["tables"][0]["meaning"], &doc["tables"][0]["origin"]), (&json!("two"), &json!("")));
    assert_eq!((&doc["tables"][1]["meaning"], &doc["tables"][1]["origin"]), (&json!("typed"), &json!("user")));
}

#[tokio::test]
async fn the_file_of_a_text_is_stored_dropped_on_an_edit_and_not_taken_from_a_client() {
    let app = TestApp::new();
    let client = app.signed_in("file@example.com").await;
    let wid = client.new_workspace().await;
    let sql = "CREATE TABLE a (id int PRIMARY KEY); CREATE TABLE b (a_id int REFERENCES a (id));\nCOMMENT ON TABLE a IS 'c';";
    put_file(&client, wid, "postgres", sql.as_bytes()).await.ok();
    let sources = format!("/api/workspaces/{wid}/sources");
    let csv = b"table,column,meaning\nb,a_id,Owner\n";
    client.upload(&sources, "file", "words.csv", csv).await.ok();

    let mut stored = knowledge(&client, wid).await;
    let doc = &stored["doc"];
    assert_eq!(doc["tables"][0]["file"], "shop.sql");
    assert_eq!(doc["joins"][0]["file"], "shop.sql");
    assert_eq!(doc["tables"][1]["columns"][0]["file"], "words.csv");
    assert!(doc["tables"][1].get("file").is_none(), "left out when empty");

    // An untouched text keeps its file whatever is sent; an edited one loses it.
    stored["doc"]["tables"][0]["file"] = "made up".into();
    stored["doc"]["tables"][1]["file"] = "made up".into();
    stored["doc"]["joins"][0]["file"] = "made up".into();
    stored["doc"]["tables"][1]["columns"][0]["meaning"] = "typed".into();
    stored["doc"]["glossary"] = json!([{ "term": "t", "meaning": "m", "origin": "user", "file": "made up" }]);
    let path = format!("/api/workspaces/{wid}/knowledge");
    client.put(&path, &json!({ "version": stored["version"], "doc": stored["doc"] })).await.ok();

    let doc = knowledge(&client, wid).await["doc"].clone();
    assert_eq!(doc["tables"][0]["file"], "shop.sql");
    assert_eq!(doc["joins"][0]["file"], "shop.sql");
    for unnamed in [&doc["tables"][1], &doc["tables"][1]["columns"][0], &doc["glossary"][0]] {
        assert!(unnamed.get("file").is_none(), "{unnamed}");
    }
}

#[tokio::test]
async fn a_join_marked_wrong_is_saved_stays_after_a_new_file_and_can_be_set_back() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    let path = format!("/api/workspaces/{wid}/knowledge");
    let mark = async |wrong: bool| {
        let mut stored = knowledge(&client, wid).await;
        stored["doc"]["joins"][0]["excluded"] = wrong.into();
        client.put(&path, &json!({ "version": stored["version"], "doc": stored["doc"] })).await.ok();
    };

    mark(true).await;
    put_file(&client, wid, "postgres", FILE.as_bytes()).await.ok();
    assert_eq!(knowledge(&client, wid).await["doc"]["joins"][0]["excluded"], true);

    app.model.push(sql_reply(SQL));
    ask(&client, wid, "orders and lines").await;
    assert!(!app.model.sent(0).contains("-> public.ord_hdr.o_id"), "{}", app.model.sent(0));

    mark(false).await;
    assert!(knowledge(&client, wid).await["doc"]["joins"][0].get("excluded").is_none());
}

async fn add_file(client: &Client, wid: i64, dialect: &str, content: &str) -> Reply {
    put_file(client, wid, &format!("{dialect}&mode=add"), content.as_bytes()).await
}

#[tokio::test]
async fn mode_add_keeps_the_stored_tables_and_their_texts() {
    let app = TestApp::new();
    let client = app.signed_in("file@example.com").await;
    let wid = client.new_workspace().await;
    let first = format!("{FILE}COMMENT ON TABLE ord_ln IS 'lines';");
    put_file(&client, wid, "postgres", first.as_bytes()).await.ok();
    let mut stored = knowledge(&client, wid).await;
    stored["doc"]["tables"][0]["meaning"] = "Order header".into();
    let path = format!("/api/workspaces/{wid}/knowledge");
    client.put(&path, &json!({ "version": stored["version"], "doc": stored["doc"] })).await.ok();

    let file = "CREATE TABLE cust (c_id int PRIMARY KEY); CREATE TABLE note (o_id int REFERENCES ord_hdr (o_id));";
    let answer = add_file(&client, wid, "postgres", file).await.ok();

    assert_eq!((&answer["tables"], &answer["joins"]), (&json!(2), &json!(1)));
    assert_eq!(
        (&answer["added"], &answer["updated"], &answer["kept"], &answer["removed"]),
        (&json!(2), &json!(0), &json!(2), &json!(0))
    );
    assert_eq!(answer["unknown"], json!([]));
    let doc = knowledge(&client, wid).await["doc"].clone();
    let tables: Vec<&str> = doc["tables"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(tables, ["cust", "note", "ord_hdr", "ord_ln"]);
    assert_eq!(doc["tables"][2]["meaning"], "Order header");
    assert_eq!((&doc["tables"][3]["meaning"], &doc["tables"][3]["file"]), (&json!("lines"), &json!("shop.sql")));
    assert_eq!(doc["joins"].as_array().unwrap().len(), 2);
    assert_eq!(client.get(&format!("/api/workspaces/{wid}")).await.ok()["tableCount"], 4);
}

#[tokio::test]
async fn mode_add_with_another_database_type_or_another_mode_changes_nothing() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    let before = knowledge(&client, wid).await;

    let reply = add_file(&client, wid, "sqlserver", "CREATE TABLE x (id int);").await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "OTHER_DATABASE"), "{}", reply.text());
    assert!(reply.text().contains("The stored tables are for PostgreSQL. Choose a file for the same database."));
    let reply = put_file(&client, wid, "postgres&mode=merge", b"CREATE TABLE x (id int);").await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (400, "INVALID"));

    assert_eq!(knowledge(&client, wid).await, before);
    // Without stored tables there is nothing to keep.
    let empty = client.new_workspace().await;
    let answer = add_file(&client, empty, "sqlserver", "CREATE TABLE x (id int);").await.ok();
    assert_eq!((&answer["added"], &answer["kept"]), (&json!(1), &json!(0)));
}

#[tokio::test]
async fn an_answer_that_is_not_run_also_gives_the_checked_text() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    app.db.state.lock().unwrap().printed = Some("SELECT COUNT(*) FROM public.ord_hdr");

    app.model.push(sql_reply(SQL));
    let answer = ask(&client, wid, "How many orders?").await;

    assert_eq!((&answer["status"], &answer["sql"]), (&json!("not_run"), &json!(SQL)));
    assert_eq!(answer["checkedSql"], "SELECT COUNT(*) FROM public.ord_hdr");
    let cid = &answer["conversationId"];
    let history = client.get(&format!("/api/workspaces/{wid}/conversations/{cid}")).await.ok();
    assert_eq!((&history[0]["sql"], &history[0]["checkedSql"]), (&answer["sql"], &answer["checkedSql"]));

    // No other answer has the field.
    app.db.state.lock().unwrap().allow_sql = false;
    app.model.push(sql_reply(SQL));
    let blocked = ask(&client, wid, "How many lines?").await;
    assert_eq!(blocked["status"], "blocked");
    assert!(blocked.get("checkedSql").is_none(), "{blocked}");
    let cid = &blocked["conversationId"];
    let history = client.get(&format!("/api/workspaces/{wid}/conversations/{cid}")).await.ok();
    assert!(history[0].get("checkedSql").is_none(), "{history}");
}

#[tokio::test]
async fn a_save_that_lists_a_table_or_a_column_twice_is_refused_and_stores_nothing() {
    let app = TestApp::new();
    let (client, wid) = from_file(&app).await;
    let path = format!("/api/workspaces/{wid}/knowledge");
    let before = knowledge(&client, wid).await;
    let doc = &before["doc"];
    let (table, column) = (&doc["tables"][0], &doc["tables"][0]["columns"][0]);

    let mut tables = doc.clone();
    tables["tables"].as_array_mut().unwrap().push(table.clone());
    let mut columns = doc.clone();
    columns["tables"][0]["columns"].as_array_mut().unwrap().push(column.clone());
    // Many times over, also of a table the database does not have.
    let mut many = doc.clone();
    many["tables"] = vec![json!({ "schema": "public", "name": "gone" }); 5_000].into();
    for sent in [tables, columns, many] {
        let reply = client.put(&path, &json!({ "version": before["version"], "doc": sent })).await;
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (400, "INVALID"), "{}", reply.text());
        assert!(reply.text().contains("The document lists a table or a column twice."), "{}", reply.text());
    }
    assert_eq!(knowledge(&client, wid).await, before);

    // As the screen saves: the document as read, with a text changed. A glossary word typed twice is kept twice.
    let mut sent = doc.clone();
    sent["tables"][0]["meaning"] = "Order header".into();
    sent["glossary"] = vec![json!({ "term": "GMV", "meaning": "sales" }); 2].into();
    client.put(&path, &json!({ "version": before["version"], "doc": sent })).await.ok();
    let stored = knowledge(&client, wid).await["doc"].clone();
    assert_eq!((&stored["tables"][0]["meaning"], stored["glossary"].as_array().unwrap().len()), (&json!("Order header"), 2));
}

#[tokio::test]
async fn a_schema_file_name_is_cleaned_wherever_it_is_kept() {
    let app = TestApp::new();
    let client = app.signed_in("file@example.com").await;
    let wid = client.new_workspace().await;
    let body = "--XbX\r\nContent-Disposition: form-data; name=\"file\"; filename=\"dir/sh\u{202e}op.sql\"\r\n\r\n\
                CREATE TABLE a (id int); COMMENT ON TABLE a IS 'x';\r\n--XbX--\r\n";
    let path = format!("/api/workspaces/{wid}/schema?dialect=postgres");
    let answer = client.send("PUT", &path, Some("multipart/form-data; boundary=XbX"), body.into()).await.ok();

    assert_eq!(answer["fileName"], "shop.sql");
    assert_eq!(client.get(&format!("/api/workspaces/{wid}")).await.ok()["schemaFile"], "shop.sql");
    assert_eq!(knowledge(&client, wid).await["doc"]["tables"][0]["file"], "shop.sql");
}

#[tokio::test]
async fn mode_add_keeps_the_stored_rule_about_the_case_of_names() {
    let app = TestApp::new();
    let client = app.signed_in("file@example.com").await;
    let wid = client.new_workspace().await;
    put_file(&client, wid, "sqlserver", b"CREATE TABLE a (id int);").await.ok();
    // As left by a connection that was read and then removed.
    let db = app.store.connect().unwrap();
    db.execute("UPDATE catalog SET doc_json=json_set(doc_json, '$.caseSensitive', json('true'))", []).unwrap();

    add_file(&client, wid, "sqlserver", "CREATE TABLE b (id int);").await.ok();

    let rule = "SELECT COUNT(*) FROM catalog WHERE json_type(doc_json, '$.caseSensitive')='true' \
                AND json_array_length(doc_json, '$.tables')=2";
    assert_eq!(count(&app, rule), 1);
}

#[tokio::test]
async fn the_answer_counts_the_typed_texts_of_columns_that_are_gone() {
    let app = TestApp::new();
    let client = app.signed_in("file@example.com").await;
    let wid = client.new_workspace().await;
    let first = "CREATE TABLE cust (id int, nm int, city int);";
    let answer = put_file(&client, wid, "postgres", first.as_bytes()).await.ok();
    assert_eq!(answer["lostDescriptions"], 0);
    let path = format!("/api/workspaces/{wid}/knowledge");
    let typed = async |column: &str| {
        let mut stored = knowledge(&client, wid).await;
        let columns = stored["doc"]["tables"][0]["columns"].as_array_mut().unwrap();
        columns.iter_mut().find(|c| c["name"] == column).unwrap()["meaning"] = "typed".into();
        client.put(&path, &json!({ "version": stored["version"], "doc": stored["doc"] })).await.ok();
    };

    typed("nm").await;
    let answer = add_file(&client, wid, "postgres", "CREATE TABLE cust (id int, city int);").await.ok();
    assert_eq!(answer["lostDescriptions"], 1);

    typed("city").await;
    let answer = put_file(&client, wid, "postgres", b"CREATE TABLE cust (id int);").await.ok();
    assert_eq!(answer["lostDescriptions"], 1);
}
