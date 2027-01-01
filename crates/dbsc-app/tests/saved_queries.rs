//! Saved queries behind the real guard of both dialects (PLAN.md 11.3, step 5: SQ1 and SQ3). The router and the guard
//! are the app's; only the connection, the schema read and the run are faked, so no database is used. The model is a
//! stub on loopback.

mod common;

use std::sync::{Arc, Mutex};

use common::{Client, Model, stub};
use dbsc_ai::{AiSettings, CloudClient, OllamaEngine};
use dbsc_core::rusqlite::params;
use dbsc_core::*;
use dbsc_db::{PostgresDatabase, SqlServerDatabase};
use serde_json::{Value, json};

const KINDS: [(&str, DbKind); 2] = [("postgres", DbKind::Postgres), ("sqlserver", DbKind::SqlServer)];
/// What the stub model answers.
const MODEL_SQL: &str = "SELECT COUNT(*) AS n FROM ord_ln";
const NO_LONGER: &str = "A saved query for this question no longer works.";

/// A fixed computer: which models fit must not depend on the memory of the computer the tests run on.
struct TestMachine;

impl Machine for TestMachine {
    fn read(&self) -> MachineInfo {
        MachineInfo { memory_gb: 16.0, cores: 8, free_disk_bytes: 100_000_000_000 }
    }
}

/// The real guard of one dialect; `execute` only notes the text it got.
struct Guarded {
    real: Arc<dyn TargetDatabase>,
    executed: Arc<Mutex<Vec<String>>>,
}

/// The tables the guard corpus is written for (`dbsc-guard/tests/common`).
fn schema(kind: DbKind) -> KnowledgeModel {
    let column = |(name, type_name): &(&str, &str)| ColumnInfo {
        name: name.to_string(),
        type_name: type_name.to_string(),
        ..Default::default()
    };
    let mut customers = vec![("c_id", "integer"), ("c_nm", "character varying(60)"), ("c_city", "character varying(60)")];
    if kind == DbKind::Postgres {
        customers.extend([
            ("tags", "text[]"),
            ("jb", "jsonb"),
            ("dm", "public.amount_doc"),
            ("nums", "numeric[]"),
            ("rng", "numrange"),
            ("mrng", "nummultirange"),
            ("comp", "public.pair"),
            ("st", "public.status"),
            ("ci", "public.citext"),
            ("uid", "uuid"),
            ("seen_at", "timestamp without time zone"),
        ]);
    }
    let tables = [
        ("cust_mst", customers),
        (
            "ord_hdr",
            vec![("o_id", "integer"), ("c_id", "integer"), ("o_dt", "date"), ("ship_dt", "date"), ("sts", "character(1)")],
        ),
        (
            "ord_ln",
            vec![("o_id", "integer"), ("p_id", "integer"), ("qty", "integer"), ("rate", "integer"), ("disc_pct", "integer")],
        ),
    ];
    let schema = if kind == DbKind::Postgres { "public" } else { "dbo" };
    let tables = tables
        .iter()
        .map(|(name, columns)| TableInfo {
            schema: schema.into(),
            name: name.to_string(),
            columns: columns.iter().map(column).collect(),
            ..Default::default()
        })
        .collect();
    KnowledgeModel { dialect: kind.id().into(), tables, ..Default::default() }
}

impl TargetDatabase for Guarded {
    fn kind(&self) -> DbKind {
        self.real.kind()
    }

    fn check_read_only<'a>(&'a self, _: &'a ConnectionSecret) -> BoxFuture<'a, Result<PrivilegeReport, TargetDbError>> {
        Box::pin(async {
            Ok(PrivilegeReport { write_rights: Vec::new(), row_functions: Vec::new(), case_sensitive: Some(false) })
        })
    }

    fn introspect<'a>(&'a self, _: &'a ConnectionSecret) -> BoxFuture<'a, Result<KnowledgeModel, TargetDbError>> {
        Box::pin(async { Ok(schema(self.kind())) })
    }

    fn guard(&self, sql: &str, allowed: &AllowedObjects) -> GuardResult {
        self.real.guard(sql, allowed)
    }

    fn execute<'a>(
        &'a self,
        _: &'a ConnectionSecret,
        sql: &'a SafeSql,
        _: QueryLimits,
        _: RunPlace,
    ) -> BoxFuture<'a, Result<QueryResult, TargetDbError>> {
        Box::pin(async move {
            self.executed.lock().unwrap().push(sql.as_str().to_string());
            Ok(QueryResult { columns: Vec::new(), rows: Vec::new(), truncated: false, ms: 1 })
        })
    }
}

struct App {
    _data: tempfile::TempDir,
    store: Store,
    client: Client,
    model: Arc<Mutex<Model>>,
    executed: Arc<Mutex<Vec<String>>>,
    wid: i64,
}

/// A signed-in workspace connected to the dialect, its schema read.
async fn app(kind: &str) -> App {
    let model = Arc::new(Mutex::new(Model { sql: MODEL_SQL.into(), ..Default::default() }));
    let engine_port = stub(model.clone()).await;
    let data = tempfile::tempdir().unwrap();
    let store = Store::open(data.path()).unwrap();
    let executed = Arc::new(Mutex::new(Vec::new()));
    let limits = GuardLimits::default();
    let guarded =
        |real: Arc<dyn TargetDatabase>| -> Arc<dyn TargetDatabase> { Arc::new(Guarded { real, executed: executed.clone() }) };
    let ai = AiSettings::new(store.clone());
    let router = dbsc_web::router(dbsc_web::Parts {
        store: store.clone(),
        master_key: Some("MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=".into()),
        limits,
        databases: vec![guarded(Arc::new(PostgresDatabase::new(limits))), guarded(Arc::new(SqlServerDatabase::new(limits)))],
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
    let user = json!({ "email": "saved@example.com", "password": "correct-horse-battery" });
    client.call("POST", "/api/auth/register", user.clone()).await;
    client.call("POST", "/api/auth/login", user).await;
    let wid = client.call("POST", "/api/workspaces", json!({ "name": "Shop" })).await["id"].as_i64().unwrap();
    let connection = json!({ "kind": kind, "host": "127.0.0.1", "port": 1, "database": "none", "username": "nobody",
        "password": "not-used", "useTls": false, "trustCert": false });
    client.call("PUT", &format!("/api/workspaces/{wid}/connection"), connection).await;
    client.call("POST", &format!("/api/workspaces/{wid}/introspect"), Value::Null).await;
    App { _data: data, store, client, model, executed, wid }
}

impl App {
    /// A row put into the table behind the routes, as hostile as anyone could make it.
    fn insert(&self, question: &str, sql: &str) {
        self.store
            .connect()
            .unwrap()
            .execute(
                "INSERT INTO examples(workspace_id, question, sql, created_at) VALUES(?1, ?2, ?3, '2026-12-01T00:00:00Z')",
                params![self.wid, question, sql],
            )
            .unwrap();
    }

    async fn ask(&mut self, question: &str) -> Value {
        let path = format!("/api/workspaces/{}/ask", self.wid);
        self.client.call("POST", &path, json!({ "question": question })).await
    }

    async fn problem(&mut self) -> Value {
        let path = format!("/api/workspaces/{}/examples", self.wid);
        self.client.call("GET", &path, Value::Null).await[0]["problem"].clone()
    }

    async fn exclude(&mut self, table: &str, column: Option<&str>) {
        let path = format!("/api/workspaces/{}/knowledge", self.wid);
        let stored = self.client.call("GET", &path, Value::Null).await;
        let mut doc = stored["doc"].clone();
        let found = doc["tables"].as_array_mut().unwrap().iter_mut().find(|t| t["name"] == table).unwrap();
        match column {
            Some(column) => {
                let columns = found["columns"].as_array_mut().unwrap();
                columns.iter_mut().find(|c| c["name"] == column).unwrap()["excluded"] = true.into();
            }
            None => found["excluded"] = true.into(),
        }
        self.client.call("PUT", &path, json!({ "version": stored["version"], "doc": doc })).await;
    }

    fn requests(&self) -> usize {
        self.model.lock().unwrap().requests.len()
    }

    fn executed(&self) -> Vec<String> {
        self.executed.lock().unwrap().clone()
    }

    fn count(&self, query: &str) -> usize {
        self.store.connect().unwrap().query_row(query, [], |r| r.get::<_, i64>(0)).unwrap() as usize
    }
}

#[tokio::test]
async fn a_hostile_saved_query_is_refused() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../samples/guard-corpus/corpus.json");
    let corpus: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for (kind, _) in KINDS {
        let mut app = app(kind).await;
        let attacks: Vec<&str> = corpus[kind]["attack"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
        assert!(attacks.len() > 50, "{kind}: {}", attacks.len());
        for (i, sql) in attacks.iter().enumerate() {
            app.insert(&format!("attack {i}"), sql);
        }
        for (i, sql) in attacks.iter().enumerate() {
            let answer = app.ask(&format!("attack {i}")).await;

            assert_ne!(answer["model"], "saved", "{kind}: {sql}");
            assert_eq!(answer["assumptions"], json!([NO_LONGER]), "{kind}: {sql}");
        }
        assert_eq!(app.requests(), attacks.len(), "{kind}");
        let blocked = app.count("SELECT COUNT(*) FROM audit_log WHERE model='saved' AND verdict='blocked'");
        assert_eq!(blocked, attacks.len(), "{kind}");
        // Only the model's own query ever ran.
        let ran = app.executed();
        assert_eq!(ran.len(), attacks.len(), "{kind}");
        assert!(ran.iter().all(|sql| sql == &ran[0] && sql.contains("ord_ln")), "{kind}: {ran:?}");
    }
}

#[tokio::test]
async fn an_excluded_column_stops_a_saved_query() {
    for (kind, _) in KINDS {
        for (table, column) in [("cust_mst", Some("c_city")), ("cust_mst", None)] {
            let mut app = app(kind).await;
            app.insert("cities", "SELECT c_city FROM cust_mst");
            assert_eq!(app.ask("cities").await["model"], "saved", "{kind}");
            assert_eq!(app.problem().await, Value::Null, "{kind}");

            app.exclude(table, column).await;

            assert!(app.problem().await.is_string(), "{kind} {column:?}");
            let answer = app.ask("cities").await;
            assert_eq!(answer["assumptions"], json!([NO_LONGER]), "{kind} {column:?}: {answer}");
            assert_eq!(app.requests(), 1, "{kind}");
            assert_eq!(app.executed().len(), 2, "the saved run before, then the model's: {kind}");
            assert!(!app.executed()[1].contains("c_city"), "{kind}");
        }
    }
}

#[tokio::test]
async fn a_saved_star_query_returns_no_excluded_column() {
    for (kind, _) in KINDS {
        let mut app = app(kind).await;
        app.insert("all customers", "SELECT * FROM cust_mst");
        app.ask("all customers").await;
        app.exclude("cust_mst", Some("c_city")).await;

        let answer = app.ask("all customers").await;

        assert_eq!((answer["model"].as_str(), answer["status"].as_str()), (Some("saved"), Some("answered")), "{kind}: {answer}");
        assert_eq!(app.requests(), 0, "{kind}");
        let ran = app.executed();
        // What runs is the guard's text of this moment, never the stored one.
        assert!(ran[1].contains("c_nm") && !ran[1].contains("c_city"), "{kind}: {}", ran[1]);
    }
}

/// A question saved with hand-written SQL: the real guard stands in front of the store.
#[tokio::test]
async fn a_typed_write_or_blocked_statement_is_not_stored() {
    let bad = [
        "DELETE FROM ord_ln",
        "UPDATE ord_ln SET qty = 0",
        "INSERT INTO ord_ln (qty) VALUES (1)",
        "DROP TABLE ord_ln",
        "SELECT COUNT(*) FROM ord_ln; DELETE FROM ord_ln",
        "SELECT * FROM salary",
    ];
    for (kind, _) in KINDS {
        let mut app = app(kind).await;
        let path = format!("/api/workspaces/{}/examples", app.wid);
        for sql in bad {
            let body = json!({ "question": "How many lines?", "sql": sql }).to_string().into_bytes();

            let (status, answer) = app.client.send("POST", &path, "application/json", body).await;

            assert_eq!((status.as_u16(), answer["error"]["code"].as_str()), (422, Some("NOT_SAVEABLE")), "{kind}: {sql}");
        }
        assert!(app.executed().is_empty(), "{kind}");
        assert_eq!(app.count("SELECT COUNT(*) FROM examples"), 0, "{kind}");
        assert_eq!(app.count("SELECT COUNT(*) FROM audit_log WHERE verdict='blocked'"), bad.len(), "{kind}");

        app.client.call("POST", &path, json!({ "question": "How many lines?", "sql": MODEL_SQL })).await;
        assert_eq!(app.ask("how many lines").await["model"], "saved", "{kind}");
        assert_eq!(app.requests(), 0, "{kind}");
    }
}
