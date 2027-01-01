//! The walls below the account check: PostgreSQL's read-only transaction and SQL Server's rollback. The account check
//! refuses a writing account before a run, so these go round it, through the transaction code a run uses, as the
//! administrator, so that nothing but the wall stops the write. Built only with this crate's unit tests
//! (`src/lib.rs`). Scratch databases `dbsc_truth_walls_below_*` are created and dropped; `shop` is not touched.

use std::time::Duration;

use dbsc_core::{ConnectionSecret, QueryLimits, SafeSql};
use sqlx::Connection;

use crate::{postgres, sqlserver};

const LIMITS: QueryLimits = QueryLimits { max_rows: 10, timeout_seconds: 30 };
const DATABASE: &str = "dbsc_truth_walls_below";

fn env(name: &str) -> Option<String> {
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.env")).ok()?;
    file.lines()
        .filter_map(|line| line.trim().split_once('='))
        .find(|(key, _)| key.trim() == name)
        .map(|(_, value)| value.trim().trim_matches(['"', '\'']).to_string())
        .filter(|value| !value.is_empty())
}

/// The administrator's way into a sample server, or `None` (printed as SKIPPED).
async fn administrator(port: u16, user: &str, password: &str, database: &str, tls: bool) -> Option<ConnectionSecret> {
    let reachable = matches!(
        tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(("127.0.0.1", port))).await,
        Ok(Ok(_))
    );
    let (true, Some(password)) = (reachable, env(password)) else {
        eprintln!("SKIPPED: the sample database on 127.0.0.1:{port} is down, or its password is not in .env");
        return None;
    };
    Some(ConnectionSecret {
        host: "127.0.0.1".into(),
        port,
        database: database.into(),
        username: user.into(),
        password,
        use_tls: tls,
        trust_cert: tls,
    })
}

fn unchecked(sql: &str) -> SafeSql {
    SafeSql::from_guard(sql.into(), Vec::new())
}

async fn pg(secret: &ConnectionSecret, sql: &'static str) -> Option<String> {
    let mut db = postgres::connect(secret).await.expect("admin connection");
    let row = sqlx::raw_sql(sql).fetch_optional(&mut db).await.expect(sql);
    db.close().await.ok();
    row.map(|row| {
        let value = sqlx::Row::try_get_raw(&row, 0).expect("value");
        value.as_str().expect("text").to_string()
    })
}

#[tokio::test]
async fn r3172_postgres_read_only_transaction_stops_an_administrator() {
    let Some(server) = administrator(55432, "postgres", "DEMO_PG_PASSWORD", "postgres", false).await else { return };
    let database = ConnectionSecret { database: DATABASE.into(), ..server.clone() };
    let drop = "DROP DATABASE IF EXISTS dbsc_truth_walls_below WITH (FORCE)";
    pg(&server, drop).await;
    pg(&server, "CREATE DATABASE dbsc_truth_walls_below").await;
    pg(&database, "CREATE TABLE cust_mst (c_id int)").await;
    pg(
        &database,
        "CREATE FUNCTION public.dbsc_write() RETURNS int LANGUAGE sql AS 'INSERT INTO public.cust_mst VALUES (1); SELECT 1'",
    )
    .await;

    let mut outcomes = Vec::new();
    for sql in ["INSERT INTO cust_mst VALUES (1)", "CREATE TABLE dbsc_left (x int)", "SELECT public.dbsc_write()"] {
        let mut db = postgres::connect(&database).await.expect("admin connection");
        postgres::begin(&mut db).await.expect("begin");
        outcomes.push(postgres::run_and_roll_back(db, &unchecked(sql), LIMITS).await.map(drop_result).map_err(|e| e.code));
    }
    let rows = pg(&database, "SELECT count(*) FROM cust_mst").await;
    let left = pg(&database, "SELECT to_regclass('public.dbsc_left') IS NULL").await;
    pg(&server, drop).await;

    assert_eq!(outcomes, vec![Err("25006".to_string()); 3], "refused by the read-only transaction");
    assert_eq!((rows.as_deref(), left.as_deref()), (Some("0"), Some("t")));
}

fn drop_result(_: dbsc_core::QueryResult) {}

/// A batch on one connection; returns the first cell of the first row, if any.
async fn ms(secret: &ConnectionSecret, sql: &str) -> Option<i32> {
    let mut db = sqlserver::connect(secret).await.expect("admin connection");
    let results = db.simple_query(sql.to_string()).await.expect(sql).into_results().await.expect(sql);
    results.first().and_then(|rows| rows.first()).and_then(|row| row.get(0))
}

#[tokio::test]
async fn r3172_sql_server_run_always_rolls_back() {
    let Some(server) = administrator(51433, "sa", "DEMO_MSSQL_SA_PASSWORD", "master", true).await else { return };
    let database = ConnectionSecret { database: DATABASE.into(), ..server.clone() };
    let drop = "IF DB_ID('dbsc_truth_walls_below') IS NOT NULL BEGIN ALTER DATABASE dbsc_truth_walls_below SET SINGLE_USER \
                WITH ROLLBACK IMMEDIATE; DROP DATABASE dbsc_truth_walls_below END";
    ms(&server, drop).await;
    ms(&server, "CREATE DATABASE dbsc_truth_walls_below").await;
    ms(&database, "CREATE TABLE cust_mst (c_id int)").await;

    let db = sqlserver::connect(&database).await.expect("admin connection");
    // The count is read in the same transaction: the write did happen before the end of the run.
    let inside = sqlserver::run_and_roll_back(
        db,
        &unchecked("INSERT INTO cust_mst VALUES (1); SELECT COUNT(*) FROM cust_mst"),
        LIMITS,
        std::future::pending::<()>(),
    )
    .await;
    let after = ms(&database, "SELECT COUNT(*) FROM cust_mst").await;
    ms(&server, drop).await;

    assert_eq!(inside.expect("the write runs").rows, [[Some("1".to_string())]]);
    assert_eq!(after, Some(0), "rolled back");
}
