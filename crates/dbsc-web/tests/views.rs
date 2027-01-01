//! The view routes (PLAN.md 11.3, step 4, task 3). The fake database parses no SQL: what the guard allows is tested
//! with the real guard in `dbsc-knowledge/tests/views_guard.rs`.

mod common;

use common::*;
use dbsc_core::*;
use serde_json::{Value, json};

const SQL: &str = "SELECT o_id AS order_no FROM public.ord_hdr";
const WRAPPED: &str = "WITH v_orders AS (SELECT o_id AS order_no FROM public.ord_hdr) SELECT * FROM v_orders";

fn column(name: &str, type_name: &str) -> QueryColumn {
    QueryColumn { name: name.into(), type_name: type_name.into() }
}

/// A connected workspace whose guard allows everything and whose runs return the column `order_no`.
async fn ready() -> (TestApp, Client, i64) {
    let app = TestApp::with_views();
    let (client, id) = app.connected("a@example.com").await;
    let mut db = app.db.state.lock().unwrap();
    db.allow_sql = true;
    db.columns = Some(vec![column("order_no", "int4")]);
    drop(db);
    (app, client, id)
}

fn path(id: i64, name: &str) -> String {
    format!("/api/workspaces/{id}/views/{name}")
}

async fn knowledge(client: &Client, id: i64) -> Value {
    client.get(&format!("/api/workspaces/{id}/knowledge")).await.ok()
}

async fn version(client: &Client, id: i64) -> i64 {
    knowledge(client, id).await["version"].as_i64().unwrap()
}

fn body(version: i64, confirmed: bool) -> Value {
    json!({ "version": version, "meaning": "One row per order", "sql": SQL, "notes": ["Cancelled orders are left out"],
            "columns": [{ "name": "order_no", "meaning": "The order" }], "confirmed": confirmed })
}

async fn save(client: &Client, id: i64, name: &str, mut body: Value) -> Reply {
    body["version"] = version(client, id).await.into();
    client.put(&path(id, name), &body).await
}

/// 422 `VIEW_INVALID`, and its reason.
fn refused(reply: &Reply) -> String {
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "VIEW_INVALID"), "{}", reply.text());
    reply.json()["error"]["message"].as_str().unwrap().to_string()
}

fn executed(app: &TestApp) -> Vec<String> {
    app.db.state.lock().unwrap().executed.clone()
}

async fn audit(client: &Client, id: i64) -> Vec<Value> {
    client.get(&format!("/api/workspaces/{id}/audit")).await.ok().as_array().unwrap().clone()
}

#[tokio::test]
async fn saving_a_view_reads_its_columns_with_a_one_row_run() {
    let (app, client, id) = ready().await;
    client.put(&format!("/api/workspaces/{id}/settings"), &json!({ "maxRows": 500, "timeoutSeconds": 7 })).await.ok();
    let before = version(&client, id).await;
    let mut sent = body(0, false);
    sent["sql"] = format!("  {SQL} ; \n").into();
    // What only the check may say is not read from the request.
    sent["columns"] =
        json!([{ "name": "order_no", "type": "money", "meaning": "The order" }, { "name": "gone", "meaning": "x" }]);
    sent["checked"] = "forged".into();
    sent["origin"] = "dictionary".into();

    let reply = save(&client, id, "v_orders", sent).await;

    assert!(!reply.text().contains("SECRET-ROW-VALUE"));
    let saved = reply.ok();
    let view = json!({ "name": "v_orders", "meaning": "One row per order", "sql": SQL,
        "columns": [{ "name": "order_no", "type": "int4", "meaning": "The order" }],
        "notes": ["Cancelled orders are left out"], "confirmed": false, "origin": "user", "checked": WRAPPED });
    assert_eq!(saved, json!({ "version": before + 1, "view": view }));
    assert_eq!(executed(&app), [WRAPPED]);
    let limits = app.db.state.lock().unwrap().limits[0];
    assert_eq!((limits.max_rows, limits.timeout_seconds), (1, 7));
    let stored = knowledge(&client, id).await;
    assert_eq!((&stored["doc"]["views"], &stored["viewProblems"]), (&json!([view]), &json!({})));

    // Confirm is the same route, and checks again; the same name replaces the view.
    let confirmed = save(&client, id, "v_orders", body(0, true)).await.ok();
    assert_eq!(confirmed["view"]["confirmed"], true);
    assert_eq!(executed(&app).len(), 2);
    assert_eq!(knowledge(&client, id).await["doc"]["views"], json!([confirmed["view"]]));

    let deleted = client.delete(&format!("{}?version={}", path(id, "v_orders"), before + 2)).await.ok();
    assert_eq!(deleted, json!({ "version": before + 3 }));
    assert!(knowledge(&client, id).await["doc"].get("views").is_none());
    let gone = client.delete(&format!("{}?version={}", path(id, "v_orders"), before + 3)).await;
    assert_eq!(gone.status, 404);
    assert_eq!(client.delete(&path(id, "v_orders")).await.status, 400);
}

#[tokio::test]
async fn saving_a_view_without_a_connection_is_refused() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;
    app.db.state.lock().unwrap().allow_sql = true;

    let reply = client.put(&path(id, "v_orders"), &body(0, true)).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_CONNECTION"));

    client.put(&format!("/api/workspaces/{id}/connection"), &connection()).await.ok();
    let reply = client.put(&path(id, "v_orders"), &body(0, true)).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_SCHEMA"));

    let stored = knowledge(&client, id).await;
    assert_eq!((stored["version"].clone(), stored["viewProblems"].clone()), (json!(0), json!({})));
    assert!(executed(&app).is_empty());
}

#[tokio::test]
async fn a_refused_view_is_not_saved() {
    let (app, client, id) = ready().await;
    let before = version(&client, id).await;
    let with = |field: &str, value: Value| {
        let mut sent = body(0, true);
        sent[field] = value;
        sent
    };

    // The rules of the definition come first: nothing is guarded or run.
    for (name, sent, reason) in [
        ("orders", body(0, true), "The name must be v_"),
        ("v_Orders", body(0, true), "The name must be v_"),
        ("v_orders", with("sql", "x".repeat(4_001).into()), "4,000"),
        ("v_orders", with("meaning", "x".repeat(201).into()), "The meaning is longer"),
        ("v_orders", with("notes", json!(["a", "b", "c", "d", "e", "f"])), "At most 5 notes"),
        ("v_orders", with("columns", json!([{ "name": "order_no", "meaning": "x".repeat(201) }])), "order_no"),
    ] {
        let said = refused(&save(&client, id, name, sent).await);
        assert!(said.contains(reason) || (reason == "4,000" && said.contains("4000")), "{name}: {said}");
    }

    // The view alone, then the wrapped text.
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("Only one SELECT."));
    assert_eq!(refused(&save(&client, id, "v_orders", body(0, true)).await), "Only one SELECT.");
    app.db.state.lock().unwrap().refused_word = Some("WITH v_");
    refused(&save(&client, id, "v_orders", body(0, true)).await);
    app.db.state.lock().unwrap().refused_word = None;
    // Of all the refusals above only the long column meaning, which is checked with the result's columns, ran.
    assert_eq!(executed(&app).len(), 1);

    // A database error is the view's fault, with message and detail, and not 502.
    app.db.state.lock().unwrap().errors.push_back(db_error("canceling statement", Some("time limit"), "57014", false));
    assert_eq!(refused(&save(&client, id, "v_orders", body(0, true)).await), "canceling statement time limit");
    // The account check of every run.
    app.db.state.lock().unwrap().rights = vec!["INSERT on public.ord_hdr".into()];
    refused(&save(&client, id, "v_orders", body(0, true)).await);
    app.db.state.lock().unwrap().rights.clear();

    let stored = knowledge(&client, id).await;
    assert_eq!(stored["version"], before);
    assert!(stored["doc"].get("views").is_none(), "{stored}");

    // At most 30 views: a 31st name is refused, a stored name can still be saved.
    for n in 0..30 {
        save(&client, id, &format!("v_{n}"), body(0, true)).await.ok();
    }
    let runs = executed(&app).len();
    assert!(refused(&save(&client, id, "v_more", body(0, false)).await).contains("30"));
    assert_eq!(executed(&app).len(), runs);
    save(&client, id, "v_7", body(0, false)).await.ok();
    assert_eq!(knowledge(&client, id).await["doc"]["views"].as_array().unwrap().len(), 30);
}

#[tokio::test]
async fn unnamed_or_duplicate_columns_are_refused() {
    let (app, client, id) = ready().await;
    let many: Vec<String> = (0..41).map(|n| format!("c{n}")).collect();
    let cases: [(Vec<&str>, &str); 6] = [
        (vec!["?column?"], "Name every column"),
        (vec![""], "Name every column"),
        (vec!["a", "a"], "named twice"),
        (vec!["ord_hdr"], "name of a table or a view"),
        (vec![], "1 to 40"),
        (many.iter().map(String::as_str).collect(), "1 to 40"),
    ];
    for (names, reason) in cases {
        app.db.state.lock().unwrap().columns = Some(names.iter().map(|n| column(n, "int4")).collect());
        let said = refused(&save(&client, id, "v_orders", body(0, true)).await);
        assert!(said.contains(reason), "{names:?}: {said}");
    }
    assert!(knowledge(&client, id).await["doc"].get("views").is_none());
}

#[tokio::test]
async fn a_new_table_of_the_same_name_breaks_the_view() {
    let (app, client, id) = ready().await;
    save(&client, id, "v_orders", body(0, true)).await.ok();
    let table = |name: &str| TableInfo {
        schema: "public".into(),
        name: name.into(),
        columns: vec![ColumnInfo { name: "o_id".into(), type_name: "integer".into(), ..Default::default() }],
        ..Default::default()
    };
    app.db.state.lock().unwrap().schema = Some(KnowledgeModel {
        dialect: "postgres".into(),
        tables: vec![table("ord_hdr"), table("v_orders")],
        ..Default::default()
    });
    client.send("POST", &format!("/api/workspaces/{id}/introspect"), None, Vec::new()).await.ok();
    let runs = executed(&app).len();

    let reason = "A table or a column of the database already has this name.";
    assert_eq!(knowledge(&client, id).await["viewProblems"], json!({ "v_orders": reason }));
    assert_eq!(refused(&save(&client, id, "v_orders", body(0, true)).await), reason);
    // Reading the problems and refusing the name run nothing.
    assert_eq!(executed(&app).len(), runs);
}

#[tokio::test]
async fn save_knowledge_keeps_stored_views() {
    let (_app, client, id) = ready().await;
    save(&client, id, "v_orders", body(0, false)).await.ok();
    let stored = knowledge(&client, id).await;
    let route = format!("/api/workspaces/{id}/knowledge");
    let forged = json!({ "name": "v_forged", "sql": SQL, "confirmed": true, "checked": WRAPPED,
                         "columns": [{ "name": "order_no", "type": "int4" }] });

    // Confirming, adding and leaving out views through this route changes nothing about them.
    let mut confirmed = stored["doc"].clone();
    confirmed["views"][0]["confirmed"] = true.into();
    confirmed["views"].as_array_mut().unwrap().push(forged);
    let mut without = stored["doc"].clone();
    without.as_object_mut().unwrap().remove("views");
    without["description"] = "A shop".into();
    for doc in [confirmed, without] {
        let version = version(&client, id).await;
        client.put(&route, &json!({ "version": version, "doc": doc })).await.ok();
        assert_eq!(knowledge(&client, id).await["doc"]["views"], stored["doc"]["views"]);
    }
    assert_eq!(knowledge(&client, id).await["doc"]["description"], "A shop");
}

#[tokio::test]
async fn another_user_gets_404_for_views() {
    let (app, client, id) = ready().await;
    save(&client, id, "v_orders", body(0, false)).await.ok();
    let version = version(&client, id).await;
    let other = app.signed_in("b@example.com").await;
    let runs = executed(&app).len();

    let saved = other.put(&path(id, "v_orders"), &body(version, true)).await;
    let deleted = other.delete(&format!("{}?version={version}", path(id, "v_orders"))).await;
    let read = other.get(&format!("/api/workspaces/{id}/knowledge")).await;

    for reply in [saved, deleted, read] {
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (404, "NOT_FOUND"));
    }
    assert_eq!(app.client().put(&path(id, "v_orders"), &body(version, true)).await.status, 401);
    assert_eq!(executed(&app).len(), runs);
    assert_eq!(knowledge(&client, id).await["doc"]["views"][0]["confirmed"], false);
}

#[tokio::test]
async fn a_stale_version_is_409() {
    let (app, client, id) = ready().await;
    let old = version(&client, id).await;
    save(&client, id, "v_orders", body(0, false)).await.ok();
    let runs = executed(&app).len();

    let saved = client.put(&path(id, "v_orders"), &body(old, true)).await;
    let ahead = client.put(&path(id, "v_orders"), &body(old + 2, true)).await;
    let deleted = client.delete(&format!("{}?version={old}", path(id, "v_orders"))).await;
    // Nor can "Save changes" of a screen that is behind, or ahead, write over the views.
    let route = format!("/api/workspaces/{id}/knowledge");
    let doc = knowledge(&client, id).await["doc"].clone();
    let behind = client.put(&route, &json!({ "version": old, "doc": doc })).await;
    let beyond = client.put(&route, &json!({ "version": old + 2, "doc": doc })).await;

    for reply in [saved, ahead, deleted, behind, beyond] {
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (409, "STALE"), "{}", reply.text());
    }
    assert_eq!(executed(&app).len(), runs);
}

#[tokio::test]
async fn a_view_save_run_is_logged() {
    let (app, client, id) = ready().await;

    // Not confirmed: reading the knowledge then asks the fake guard nothing, so its queued answers go to the save.
    save(&client, id, "v_orders", body(0, false)).await.ok();
    app.db.state.lock().unwrap().errors.push_back(db_error("division by zero", None, "22012", false));
    refused(&save(&client, id, "v_orders", body(0, true)).await);
    app.db.state.lock().unwrap().verdicts.push_back(Rejection::new("Only one SELECT."));
    refused(&save(&client, id, "v_orders", body(0, true)).await);
    app.db.state.lock().unwrap().refused_word = Some("WITH v_");
    refused(&save(&client, id, "v_orders", body(0, true)).await);

    // Newest first: one line for each save that reached the guard.
    let lines = audit(&client, id).await;
    let of = |line: &Value| (line["verdict"].clone(), line["sql"].clone(), line["rowCount"].clone());
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert_eq!(of(&lines[3]), (json!("allowed"), json!(WRAPPED), json!(1)));
    assert_eq!(of(&lines[2]), (json!("error"), json!(WRAPPED), Value::Null));
    assert_eq!(of(&lines[1]), (json!("blocked"), json!(SQL), Value::Null));
    assert_eq!(of(&lines[0]), (json!("blocked"), json!(WRAPPED), Value::Null));
    assert!(!lines.iter().any(|line| line.to_string().contains("SECRET-ROW-VALUE")));
}

#[tokio::test]
async fn a_view_saved_and_confirmed_is_used_by_a_question() {
    let (app, client, id) = ready().await;
    save(&client, id, "v_orders", body(0, true)).await.ok();
    app.model.push(sql_reply("SELECT order_no FROM v_orders"));

    let answer = client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "How many orders?" })).await.ok();

    let run = executed(&app).pop().unwrap();
    assert!(run.starts_with("WITH v_orders AS ("), "{run}");
    assert_eq!(run, format!("WITH v_orders AS ({SQL}) SELECT order_no FROM v_orders"));
    assert_eq!(answer["status"], "answered", "{answer}");
    assert!(answer["explanation"].as_str().unwrap().starts_with("Read from: One row per order."), "{answer}");
    assert_eq!(answer["assumptions"], json!(["Cancelled orders are left out"]));
}

#[tokio::test]
async fn a_view_save_waits_for_the_users_running_question() {
    let (app, client, id) = ready().await;
    let current = version(&client, id).await;
    app.model.state.lock().unwrap().hang = true;
    let asking = client.clone();
    let ask = tokio::spawn(async move {
        asking.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "How many orders?" })).await
    });
    while !app.model.state.lock().unwrap().hanging {
        tokio::task::yield_now().await;
    }

    let reply = client.put(&path(id, "v_orders"), &body(current, true)).await;

    ask.abort();
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (409, "BUSY"));
    assert!(executed(&app).is_empty());
}

/// A stored document can hold more confirmed views than the route allows only if something else wrote it; a question
/// still costs two guard calls for 30 views at most.
#[tokio::test]
async fn no_more_than_thirty_views_are_offered() {
    let (app, client, id) = ready().await;
    let view = save(&client, id, "v_orders", body(0, true)).await.ok()["view"].clone();
    let mut doc: Value = knowledge(&client, id).await["doc"].clone();
    doc["views"] = (0..31)
        .map(|n| {
            let mut copy = view.clone();
            let name = format!("v_{n:02}");
            copy["checked"] = format!("WITH {name} AS ({SQL}) SELECT * FROM {name}").into();
            copy["name"] = name.into();
            copy
        })
        .collect();
    app.store
        .connect()
        .unwrap()
        .execute("UPDATE knowledge SET doc_json=?1 WHERE workspace_id=?2", (doc.to_string(), id))
        .unwrap();

    let problems = knowledge(&client, id).await["viewProblems"].clone();

    assert_eq!(problems, json!({ "v_30": "Only the first 30 views are offered. Delete some." }));
}
