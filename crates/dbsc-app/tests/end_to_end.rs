//! PLAN.md 10.4 gate 7: the real app (store, databases, guard, model client) through HTTP, on both sample databases.
//! The model is a stub server on loopback, never the real Ollama. Needs `docker compose up -d` and the project `.env`;
//! without them each test prints SKIPPED and passes. Only reads from `shop`: the writes tried here are refused.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Client, Model, RoomyMachine, project, stub};
use dbsc_web::Settings;
use serde_json::{Value, json};

/// The sample databases are small and shared: one test at a time.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn gate_7(kind: &str) {
    let _turn = ONE_AT_A_TIME.lock().await;
    let port: u16 = if kind == "postgres" { 55432 } else { 51433 };
    let reachable = matches!(
        tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(("127.0.0.1", port))).await,
        Ok(Ok(_))
    );
    let (true, Some(password)) = (reachable, Settings::load(Some(&project())).get("DEMO_RO_PASSWORD")) else {
        eprintln!("SKIPPED: the {kind} sample database on 127.0.0.1:{port} is down, or DEMO_RO_PASSWORD is not in .env");
        return;
    };

    // The engine is a stub, named by `EnginePort`: no request of this app may reach the real one.
    let model = Arc::new(Mutex::new(Model::default()));
    let engine_port = stub(model.clone()).await;
    // The app as `main` builds it, with settings of its own: a data folder and a key in a temp folder.
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("data");
    std::fs::write(
        folder.path().join(".env"),
        format!(
            "APP_MASTER_KEY=MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=\nDataDir={}\nEnginePort={engine_port}\n",
            data.display()
        ),
    )
    .unwrap();
    let router = dbsc_app::router_on(&Settings::load(Some(folder.path())), folder.path(), Arc::new(RoomyMachine)).unwrap();
    let mut client = Client { router, cookie: String::new(), key: String::new() };

    let user = json!({ "email": "gate7@example.com", "password": "correct-horse-battery" });
    client.call("POST", "/api/auth/register", user.clone()).await;
    client.call("POST", "/api/auth/login", user).await;
    assert!(data.join("app.db").is_file(), "the store is in the folder DataDir names");

    let wid = client.call("POST", "/api/workspaces", json!({ "name": "Shop" })).await["id"].as_i64().unwrap();
    let at = |rest: &str| format!("/api/workspaces/{wid}/{rest}");

    let tls = kind == "sqlserver";
    let connection = json!({ "kind": kind, "host": "127.0.0.1", "port": port, "database": "shop", "username": "dbsc_ro",
        "password": password, "useTls": tls, "trustCert": tls });
    let checked = client.call("PUT", &at("connection"), connection).await;
    assert_eq!((checked["readOnly"].as_bool(), &checked["rights"]), (Some(true), &json!([])), "{checked}");
    let sealed = std::fs::read(data.join("app.db-wal")).or_else(|_| std::fs::read(data.join("app.db"))).unwrap();
    assert!(!sealed.windows(password.len()).any(|w| w == password.as_bytes()), "the password is stored as text");

    let found = client.call("POST", &at("introspect"), Value::Null).await;
    assert!(found["tables"].as_u64().unwrap() >= 4 && found["joins"].as_u64().unwrap() >= 1, "{found}");

    for file in ["dictionary.csv", "description.md", "er.mmd"] {
        let report = client.upload(&at("sources"), &project().join("samples/shop").join(file)).await;
        // The diagram's links are the database's own foreign keys, already read: it may add nothing.
        let changed = report["added"].as_u64().unwrap() + report["updated"].as_u64().unwrap();
        assert!(changed > 0 || file == "er.mmd", "{file}: {report}");
        assert_eq!(report["unknown"], json!([]), "{file}: {report}");
    }

    // Ask: model, guard, database, rows.
    model.lock().unwrap().sql = "SELECT c_city, COUNT(*) AS customers FROM cust_mst GROUP BY c_city".into();
    let answer = client.call("POST", &at("ask"), json!({ "question": "How many customers are there in each city?" })).await;
    assert_eq!(answer["status"], "answered", "{answer}");
    assert_eq!(answer["columns"][1]["name"], "customers");
    assert!(!answer["rows"].as_array().unwrap().is_empty());
    assert!(model.lock().unwrap().requests[0].contains("cust_mst"), "the model was sent the schema");

    // Run: the user's own SQL.
    let message = answer["messageId"].as_i64().unwrap();
    let count = json!({ "messageId": message, "sql": "SELECT COUNT(*) AS n FROM cust_mst" });
    let before = client.call("POST", &at("run"), count.clone()).await;
    assert_eq!(before["status"], "answered", "{before}");

    // A write is refused, the user's and the model's.
    let write = "DELETE FROM cust_mst";
    let refused = client.call("POST", &at("run"), json!({ "messageId": message, "sql": write })).await;
    assert_eq!(refused["status"], "blocked", "{refused}");
    assert_eq!(refused["rows"], json!([]));
    model.lock().unwrap().sql = write.into();
    let refused = client.call("POST", &at("ask"), json!({ "question": "Delete all customers" })).await;
    assert_eq!(refused["status"], "blocked", "{refused}");
    assert_eq!(client.call("POST", &at("run"), count).await["rows"], before["rows"]);

    let log = client.call("GET", &at("audit"), Value::Null).await;
    assert_eq!(log.as_array().unwrap().iter().filter(|entry| entry["verdict"] == "blocked").count(), 2, "{log}");
}

#[tokio::test]
async fn gate_7_postgres() {
    gate_7("postgres").await;
}

#[tokio::test]
async fn gate_7_sql_server() {
    gate_7("sqlserver").await;
}
