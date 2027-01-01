//! Security review 3083, H1: its three repros, sent through the real app to the PostgreSQL sample database. The
//! model is a stub on loopback. Needs `docker compose up -d` and the project `.env`; without them the test prints
//! SKIPPED and passes. Only reads `shop`: every statement here is to be refused before it reaches the server.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Client, Model, RoomyMachine, project, stub};
use dbsc_web::Settings;
use serde_json::{Value, json};

/// (a) a renaming list after NATURAL and after USING, (b) a quoted star of another case.
const BY_SHAPE: [&str; 3] = [
    "SELECT d.to_json FROM (SELECT * FROM (SELECT 1 AS to_json) a NATURAL JOIN (SELECT 1 AS to_json) b) AS d(z)",
    "SELECT d.pg_column_size FROM (SELECT * FROM (SELECT 1 AS pg_column_size) a \
     JOIN (SELECT 1 AS pg_column_size) b USING (pg_column_size)) AS d(z)",
    "SELECT q.* FROM (SELECT 1 AS other) AS \"d\", LATERAL (SELECT x.pg_typeof \
     FROM (SELECT \"d\".* FROM (SELECT 1 AS pg_typeof) AS \"D\") AS x) AS q",
];

/// (c) columns that only the knowledge document has.
const BY_DOCUMENT: &str = "SELECT c.row_to_json, c.pg_column_size FROM cust_mst c LIMIT 1";

#[tokio::test]
async fn h1_repros_of_the_review_are_refused_by_the_app() {
    let reachable = matches!(
        tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(("127.0.0.1", 55432))).await,
        Ok(Ok(_))
    );
    let (true, Some(password)) = (reachable, Settings::load(Some(&project())).get("DEMO_RO_PASSWORD")) else {
        eprintln!("SKIPPED: the PostgreSQL sample database is down, or DEMO_RO_PASSWORD is not in .env");
        return;
    };
    // The engine is a stub, named by `EnginePort`: no request of this app may reach the real one.
    let model = Arc::new(Mutex::new(Model::default()));
    let engine_port = stub(model.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    let settings = format!(
        "APP_MASTER_KEY=MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=\nDataDir={}\nEnginePort={engine_port}\n",
        folder.path().join("data").display()
    );
    std::fs::write(folder.path().join(".env"), settings).unwrap();
    let router = dbsc_app::router_on(&Settings::load(Some(folder.path())), folder.path(), Arc::new(RoomyMachine)).unwrap();
    let mut client = Client { router, cookie: String::new(), key: String::new() };

    let user = json!({ "email": "h1@example.com", "password": "correct-horse-battery" });
    client.call("POST", "/api/auth/register", user.clone()).await;
    client.call("POST", "/api/auth/login", user).await;
    let wid = client.call("POST", "/api/workspaces", json!({ "name": "Shop" })).await["id"].as_i64().unwrap();
    let at = |rest: &str| format!("/api/workspaces/{wid}/{rest}");
    let connection = json!({ "kind": "postgres", "host": "127.0.0.1", "port": 55432, "database": "shop",
        "username": "dbsc_ro", "password": password, "useTls": false, "trustCert": false });
    client.call("PUT", &at("connection"), connection).await;
    client.call("POST", &at("introspect"), Value::Null).await;

    // The repro's own step: add the two columns with PUT /knowledge.
    let saved = client.call("GET", &at("knowledge"), Value::Null).await;
    let mut doc = saved["doc"].clone();
    let customers = doc["tables"].as_array_mut().unwrap().iter_mut().find(|t| t["name"] == "cust_mst").unwrap();
    let columns = customers["columns"].as_array_mut().unwrap();
    let real = columns.len();
    columns.extend([json!({ "name": "row_to_json" }), json!({ "name": "pg_column_size" })]);
    client.call("PUT", &at("knowledge"), json!({ "version": saved["version"], "doc": doc })).await;

    model.lock().unwrap().sql = "SELECT COUNT(*) FROM cust_mst".into();
    let first = client.call("POST", &at("ask"), json!({ "question": "how many customers" })).await;
    assert_eq!(first["status"], "answered", "{first}");

    for sql in BY_SHAPE.iter().copied().chain([BY_DOCUMENT]) {
        let typed = client.call("POST", &at("run"), json!({ "messageId": first["messageId"], "sql": sql })).await;
        model.lock().unwrap().sql = sql.into();
        let written = client.call("POST", &at("ask"), json!({ "question": "again" })).await;
        for answer in [typed, written] {
            assert_eq!(answer["status"], "blocked", "{sql}: {answer}");
            assert_eq!(answer["rows"], json!([]), "{sql}");
            println!("refused: {sql}\n  because: {}", answer["reason"].as_str().unwrap_or_default());
        }
    }
    let after = client.call("GET", &at("knowledge"), Value::Null).await;
    let customers = after["doc"]["tables"].as_array().unwrap().iter().find(|t| t["name"] == "cust_mst").unwrap();
    assert_eq!(customers["columns"].as_array().unwrap().len(), real, "the added columns were not saved");
}

/// The app as `main` builds it, with `EnginePort` in its `.env`, and its first account signed in.
async fn app_with_engine(engine_port: u16) -> (tempfile::TempDir, Client) {
    let folder = tempfile::tempdir().unwrap();
    let settings = format!(
        "APP_MASTER_KEY=MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=\nDataDir={}\nEnginePort={engine_port}\n",
        folder.path().join("data").display()
    );
    std::fs::write(folder.path().join(".env"), settings).unwrap();
    let router = dbsc_app::router_on(&Settings::load(Some(folder.path())), folder.path(), Arc::new(RoomyMachine)).unwrap();
    let mut client = Client { router, cookie: String::new(), key: String::new() };
    let user = json!({ "email": "n1@example.com", "password": "correct-horse-battery" });
    client.call("POST", "/api/auth/register", user.clone()).await;
    client.call("POST", "/api/auth/login", user).await;
    (folder, client)
}

#[tokio::test]
async fn n1_port_comes_from_env() {
    let (_folder, mut client) = app_with_engine(stub(Arc::default()).await).await;
    let ai = client.call("GET", "/api/ai", Value::Null).await;
    assert_eq!(ai["engine"]["version"], "0.0-stub", "{ai}");
}

#[tokio::test]
async fn n1_engine_port_in_the_body_is_ignored() {
    let (_folder, mut client) = app_with_engine(stub(Arc::default()).await).await;
    let elsewhere = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    elsewhere.set_nonblocking(true).unwrap();
    let port = elsewhere.local_addr().unwrap().port();

    for sent in [json!(port), json!(70000), json!("x")] {
        let saved = client.call("PUT", "/api/ai/options", json!({ "enginePort": sent })).await;
        assert_eq!(saved.get("enginePort"), None, "{saved}");
    }
    let ai = client.call("GET", "/api/ai", Value::Null).await;

    assert_eq!(ai["engine"]["version"], "0.0-stub", "{ai}");
    assert!(elsewhere.accept().is_err(), "the app connected to the port the request named");
}
