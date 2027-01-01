//! A workspace with a sample schema file and no connection, behind the real guard of both dialects (ADR 0006). Any
//! connect or run ends the test. The model is a stub on loopback.

mod common;

use std::sync::{Arc, Mutex};

use common::{Client, Model, project, stub};
use dbsc_ai::{AiSettings, CloudClient, OllamaEngine};
use dbsc_core::*;
use dbsc_db::{PostgresDatabase, SqlServerDatabase};
use serde_json::{Value, json};

struct TestMachine;

impl Machine for TestMachine {
    fn read(&self) -> MachineInfo {
        MachineInfo { memory_gb: 16.0, cores: 8, free_disk_bytes: 100_000_000_000 }
    }
}

/// The real guard of one dialect and nothing else of it.
struct GuardOnly(Arc<dyn TargetDatabase>);

impl TargetDatabase for GuardOnly {
    fn kind(&self) -> DbKind {
        self.0.kind()
    }

    fn check_read_only<'a>(&'a self, _: &'a ConnectionSecret) -> BoxFuture<'a, Result<PrivilegeReport, TargetDbError>> {
        panic!("a database was reached")
    }

    fn introspect<'a>(&'a self, _: &'a ConnectionSecret) -> BoxFuture<'a, Result<KnowledgeModel, TargetDbError>> {
        panic!("a database was reached")
    }

    fn guard(&self, sql: &str, allowed: &AllowedObjects) -> GuardResult {
        self.0.guard(sql, allowed)
    }

    fn execute<'a>(
        &'a self,
        _: &'a ConnectionSecret,
        _: &'a SafeSql,
        _: QueryLimits,
        _: RunPlace,
    ) -> BoxFuture<'a, Result<QueryResult, TargetDbError>> {
        panic!("a statement was run")
    }
}

#[tokio::test]
async fn the_sample_schema_files_answer_as_not_run_in_both_dialects() {
    let model = Arc::new(Mutex::new(Model::default()));
    let engine_port = stub(model.clone()).await;
    let data = tempfile::tempdir().unwrap();
    let store = Store::open(data.path()).unwrap();
    let limits = GuardLimits::default();
    let only = |real: Arc<dyn TargetDatabase>| -> Arc<dyn TargetDatabase> { Arc::new(GuardOnly(real)) };
    let ai = AiSettings::new(store.clone());
    let router = dbsc_web::router(dbsc_web::Parts {
        store: store.clone(),
        master_key: Some("MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=".into()),
        limits,
        databases: vec![only(Arc::new(PostgresDatabase::new(limits))), only(Arc::new(SqlServerDatabase::new(limits)))],
        engine: Arc::new(OllamaEngine::new(engine_port, Arc::new(move || ai.options().unwrap_or_default()))),
        machine: Arc::new(TestMachine),
        cloud: Arc::new(CloudClient::new()),
        cloud_models: Vec::new(),
        cloud_daily_limit: 0,
        allow_registration: true,
        offer_views: false,
        clock: Arc::new(std::time::Instant::now),
        data_dir: data.path().into(),
        port: 5080,
    })
    .unwrap();
    let mut client = Client { router, cookie: String::new(), key: String::new() };
    let user = json!({ "email": "file@example.com", "password": "correct-horse-battery" });
    client.call("POST", "/api/auth/register", user.clone()).await;
    client.call("POST", "/api/auth/login", user).await;

    // The SQL Server names are written in another case than the file writes them: they match all the same.
    for (kind, sql) in [("postgres", "SELECT COUNT(*) AS n FROM ord_hdr"), ("sqlserver", "SELECT COUNT(*) AS n FROM DBO.ORD_HDR")]
    {
        let wid = client.call("POST", "/api/workspaces", json!({ "name": kind })).await["id"].as_i64().unwrap();
        let file = std::fs::read(project().join(format!("samples/schema-only/shop-{kind}.schema.sql"))).unwrap();
        let mut body = b"--XbX\r\nContent-Disposition: form-data; name=\"file\"; filename=\"shop.sql\"\r\n\r\n".to_vec();
        body.extend(file);
        body.extend_from_slice(b"\r\n--XbX--\r\n");
        let path = format!("/api/workspaces/{wid}/schema?dialect={kind}");
        let (status, read) = client.send("PUT", &path, "multipart/form-data; boundary=XbX", body).await;
        assert_eq!(status, 200, "{read}");
        assert_eq!((&read["dialect"], &read["tables"], &read["columns"]), (&json!(kind), &json!(5), &json!(23)), "{read}");

        model.lock().unwrap().sql = sql.into();
        let path = format!("/api/workspaces/{wid}/ask");
        let answer = client.call("POST", &path, json!({ "question": "How many orders are there in ord_hdr?" })).await;
        assert_eq!((&answer["status"], &answer["sql"]), (&json!("not_run"), &json!(sql)), "{answer}");

        model.lock().unwrap().sql = "DELETE FROM ord_hdr".into();
        let answer = client.call("POST", &path, json!({ "question": "Remove the orders in ord_hdr" })).await;
        assert_eq!(answer["status"], "blocked", "{answer}");
        assert_eq!(answer["rows"], Value::Array(Vec::new()));
    }
}
