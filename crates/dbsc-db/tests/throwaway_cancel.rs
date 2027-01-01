//! Does PostgreSQL really stop a LONG statement when its run is dropped or times out (ADR 0004, section 18;
//! PLAN.md 11.9, "Cancel on a live server")? Ignored tests: they run by name, against a THROW-AWAY server only, never
//! against the sample servers.
//!
//! Runner steps, in this order, from the workspace root:
//!
//! ```text
//! docker run -d --rm --name dbsc-throwaway-pg --memory 256m --memory-swap 256m --cpus 1 \
//!     -e POSTGRES_HOST_AUTH_METHOD=trust -p 127.0.0.1:55439:5432 3950ad7c3148 -c temp_file_limit=64MB
//! until docker exec dbsc-throwaway-pg pg_isready -h 127.0.0.1 -U postgres; do sleep 1; done
//! docker exec dbsc-throwaway-pg psql -h 127.0.0.1 -U postgres -v ON_ERROR_STOP=1 \
//!     -c "REVOKE CREATE ON SCHEMA public FROM PUBLIC" \
//!     -c "CREATE ROLE dbsc_probe LOGIN" \
//!     -c "CREATE ROLE dbsc_capped LOGIN CONNECTION LIMIT 2"
//! DBSC_THROWAWAY_PG_HOST=127.0.0.1 DBSC_THROWAWAY_PG_PORT=55439 DBSC_THROWAWAY_PG_DB=postgres \
//!     DBSC_THROWAWAY_PG_USER=dbsc_probe DBSC_THROWAWAY_PG_PASSWORD= \
//!     cargo test -p dbsc-db --offline --locked --test throwaway_cancel -- --ignored --test-threads=1 --nocapture
//! docker stop dbsc-throwaway-pg
//! ```
//!
//! The two roles are needed because a run refuses an account that can write (so not `postgres`). The tests create
//! nothing. `dbsc_capped` is the fixed second account of the last test: with a watcher and the run it has no
//! connection left for a cancel.
//!
//! The statement is handed to `PostgresDatabase::execute` with `SafeSql::from_guard`, as `live.rs` does: the guard is
//! not the subject here. The series is in the select list on purpose: there PostgreSQL makes one row at a time, while
//! `FROM generate_series(..)` first stores every row, in temp files.

use std::pin::Pin;
use std::time::{Duration, Instant};

use dbsc_core::{ConnectionSecret, GuardLimits, QueryLimits, QueryResult, SafeSql, TargetDatabase, TargetDbError};
use dbsc_db::PostgresDatabase;
use sqlx::ConnectOptions;
use sqlx::postgres::{PgConnectOptions, PgConnection, PgSslMode};
use tokio::sync::oneshot;
use tokio::sync::oneshot::error::TryRecvError;
use tokio::time::{sleep, timeout};

const SERIES: &str = "generate_series(1, 2000000000)";
const LONG: &str = "SELECT count(*) FROM (SELECT generate_series(1, 2000000000)) AS s";
/// How long the server may take to stop the statement.
const STOPPED_WITHIN: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(100);
const RUNNING: &str = "FROM pg_stat_activity WHERE usename = current_user AND pid <> pg_backend_pid() \
    AND state = 'active' AND position($1 in query) > 0";

type Call<'a> = Pin<Box<dyn Future<Output = Result<QueryResult, TargetDbError>> + Send + 'a>>;

/// The throw-away server, from the environment. Fails, never skips, and refuses the sample servers.
fn target() -> ConnectionSecret {
    let need = |name: &str| {
        std::env::var(name)
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| panic!("{name} is not set. Read the runner steps at the top of throwaway_cancel.rs."))
    };
    let host = need("DBSC_THROWAWAY_PG_HOST");
    let port: u16 = need("DBSC_THROWAWAY_PG_PORT").parse().expect("DBSC_THROWAWAY_PG_PORT is not a port number");
    let database = need("DBSC_THROWAWAY_PG_DB");
    let username = need("DBSC_THROWAWAY_PG_USER");
    let sample_name = ["shop", "bigshop"].iter().any(|sample| database.eq_ignore_ascii_case(sample));
    assert!(
        port != 55432 && port != 51433 && !sample_name,
        "REFUSED: port {port} or database {database} is a sample server. These tests run on a throw-away server only."
    );
    let password = std::env::var("DBSC_THROWAWAY_PG_PASSWORD").unwrap_or_default();
    ConnectionSecret { host, port, database, username, password, use_tls: false, trust_cert: false }
}

async fn connect(secret: &ConnectionSecret) -> Result<PgConnection, sqlx::Error> {
    PgConnectOptions::new_without_pgpass()
        .host(&secret.host)
        .port(secret.port)
        .database(&secret.database)
        .username(&secret.username)
        .password(&secret.password)
        .ssl_mode(PgSslMode::Disable)
        .disable_statement_logging()
        .connect()
        .await
}

/// A connection of the same account that only reads `pg_stat_activity`. No statement of the account may run yet.
async fn watcher(secret: &ConnectionSecret) -> PgConnection {
    let mut db = connect(secret).await.unwrap_or_else(|_| panic!("cannot connect to {secret} as {}", secret.username));
    assert_eq!(running(&mut db).await, 0, "a statement of an earlier run is still on the server");
    db
}

async fn running(db: &mut PgConnection) -> i64 {
    let sql = sqlx::AssertSqlSafe(format!("SELECT count(*) {RUNNING}"));
    sqlx::query_scalar(sql).bind(SERIES).fetch_one(db).await.expect("reading pg_stat_activity")
}

/// Ends what a failed test would leave running.
async fn clean_up(db: &mut PgConnection) {
    let sql = sqlx::AssertSqlSafe(format!("SELECT pg_cancel_backend(pid) {RUNNING}"));
    sqlx::query(sql).bind(SERIES).execute(db).await.ok();
}

/// Starts the call and polls it until the server shows the statement as active, and still does a second later.
async fn wait_until_active(call: &mut Call<'_>, db: &mut PgConnection, started: Instant) {
    while running(db).await == 0 {
        assert!(started.elapsed() < STOPPED_WITHIN, "the statement never showed as active");
        if let Ok(result) = timeout(POLL, call.as_mut()).await {
            panic!("the call ended before the statement was seen: {:?}", result.map(|r| r.rows));
        }
    }
    println!("seen active after {} ms", started.elapsed().as_millis());
    assert!(timeout(Duration::from_secs(1), call.as_mut()).await.is_err(), "the call ended within a second");
    assert_eq!(running(db).await, 1, "the statement does not work for long");
}

/// Waits until no backend runs the statement and the run place is free.
async fn wait_until_gone(db: &mut PgConnection, freed: &mut oneshot::Receiver<()>, since: Instant) {
    loop {
        let left = running(db).await;
        let free = matches!(freed.try_recv(), Err(TryRecvError::Closed));
        if left == 0 && free {
            break;
        }
        if since.elapsed() >= STOPPED_WITHIN {
            clean_up(db).await;
            panic!("after {STOPPED_WITHIN:?}: {left} backend(s) still run the statement, run place free: {free}");
        }
        sleep(POLL).await;
    }
    println!("gone after {} ms, run place free", since.elapsed().as_millis());
}

#[tokio::test]
#[ignore = "needs a throw-away PostgreSQL; see the top of the file"]
async fn throwaway_a_dropped_long_statement_is_stopped_on_the_server() {
    let secret = target();
    let mut db = watcher(&secret).await;
    let database = PostgresDatabase::new(GuardLimits::default());
    let sql = SafeSql::from_guard(LONG.into(), Vec::new());
    // Longer than the whole test, so only a cancel can stop the statement in time.
    let limits = QueryLimits { max_rows: 1, timeout_seconds: 60 };
    // The place is a sender: its receiver answers only once the place is dropped.
    let (place, mut freed) = oneshot::channel::<()>();

    println!("started");
    let mut call: Call<'_> = database.execute(&secret, &sql, limits, Box::new(place));
    wait_until_active(&mut call, &mut db, Instant::now()).await;
    assert_eq!(freed.try_recv(), Err(TryRecvError::Empty), "the run holds its place");
    drop(call);
    println!("dropped");
    wait_until_gone(&mut db, &mut freed, Instant::now()).await;
}

#[tokio::test]
#[ignore = "needs a throw-away PostgreSQL; see the top of the file"]
async fn throwaway_the_time_limit_stops_a_long_statement() {
    let secret = target();
    let mut db = watcher(&secret).await;
    let database = PostgresDatabase::new(GuardLimits::default());
    let sql = SafeSql::from_guard(LONG.into(), Vec::new());
    let limits = QueryLimits { max_rows: 1, timeout_seconds: 3 };
    let (place, mut freed) = oneshot::channel::<()>();

    println!("started, time limit 3 s");
    let started = Instant::now();
    let mut call: Call<'_> = database.execute(&secret, &sql, limits, Box::new(place));
    wait_until_active(&mut call, &mut db, started).await;
    let error = timeout(STOPPED_WITHIN, call).await.expect("no answer").expect_err("the statement ran to its end");
    assert_eq!(error.code, "57014", "{}", error.message);
    assert_eq!(error.message, "The query ran longer than the time limit of 3 seconds.");
    // The client's own patience is the limit and 5 seconds more: an answer before that is the server's.
    assert!(started.elapsed() < Duration::from_secs(7), "{:?}", started.elapsed());
    println!("time limit error after {} ms", started.elapsed().as_millis());
    wait_until_gone(&mut db, &mut freed, Instant::now()).await;
}

#[tokio::test]
#[ignore = "needs a throw-away PostgreSQL; see the top of the file"]
async fn throwaway_a_statement_that_ignores_cancel_is_ended_by_the_server_timeout() {
    // No cancel can be sent: the watcher and the run take both connections the account may have.
    let secret = ConnectionSecret { username: "dbsc_capped".into(), ..target() };
    let mut db = watcher(&secret).await;
    let database = PostgresDatabase::new(GuardLimits::default());
    let sql = SafeSql::from_guard(LONG.into(), Vec::new());
    let limits = QueryLimits { max_rows: 1, timeout_seconds: 8 };
    let (place, mut freed) = oneshot::channel::<()>();

    println!("started, time limit 8 s, no connection left for a cancel");
    let mut call: Call<'_> = database.execute(&secret, &sql, limits, Box::new(place));
    wait_until_active(&mut call, &mut db, Instant::now()).await;
    let third = connect(&secret).await;
    assert!(third.is_err(), "dbsc_capped must have CONNECTION LIMIT 2");
    drop(call);
    let dropped = Instant::now();
    println!("dropped");

    sleep(Duration::from_secs(3)).await;
    assert_eq!(running(&mut db).await, 1, "something stopped it although no cancel could be sent");
    assert_eq!(freed.try_recv(), Err(TryRecvError::Empty), "the run keeps its place while the statement runs");
    println!("still active {} ms after the drop, run place held", dropped.elapsed().as_millis());
    wait_until_gone(&mut db, &mut freed, dropped).await;
}
