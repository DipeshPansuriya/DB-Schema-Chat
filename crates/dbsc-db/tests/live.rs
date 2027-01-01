//! The real databases (old: `LiveDbTests.cs`; mapping in `../TESTS.md`). Needs `docker compose up -d` and the project
//! `.env`; without them each test prints SKIPPED and passes. Nothing here writes to `shop`: writes and grants happen
//! in a scratch database that the test creates and drops. Tests take turns (one lock), so that the memory and
//! running-statement checks see only their own work.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use dbsc_core::{
    AllowedObjects, ConnectionSecret, DbKind, GuardLimits, QueryLimits, QueryResult, SafeSql, TargetDatabase, TargetDbError,
};
use dbsc_db::{PostgresDatabase, SqlServerDatabase};
use futures_util::FutureExt;
use sqlx::Connection;
use tokio_util::compat::TokioAsyncWriteCompatExt;

struct Counting;
static ALLOCATED: AtomicU64 = AtomicU64::new(0);

// SAFETY: hands every call to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size() as u64, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn env(name: &str) -> Option<String> {
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.env")).ok()?;
    file.lines()
        .filter_map(|line| line.trim().split_once('='))
        .find(|(key, _)| key.trim() == name)
        .map(|(_, value)| value.trim().trim_matches(['"', '\'']).to_string())
        .filter(|value| !value.is_empty())
}

struct Target {
    kind: DbKind,
    database: Arc<dyn TargetDatabase>,
    read_only: ConnectionSecret,
    admin: ConnectionSecret,
}

impl Target {
    fn postgres(&self) -> bool {
        self.kind == DbKind::Postgres
    }

    async fn run(&self, secret: &ConnectionSecret, sql: &str, rows: usize, seconds: u64) -> Result<QueryResult, TargetDbError> {
        let limits = QueryLimits { max_rows: rows, timeout_seconds: seconds };
        self.database.execute(secret, &SafeSql::from_guard(sql.into(), Vec::new()), limits, Box::new(())).await
    }

    async fn first_cell(&self, secret: &ConnectionSecret, sql: &str) -> String {
        self.run(secret, sql, 1, 30).await.unwrap().rows[0][0].clone().unwrap()
    }

    /// Statements of the read-only account still running on the server whose text or command matches `what`.
    async fn running(&self, what: &str) -> String {
        let sql = if self.postgres() {
            format!(
                "SELECT count(*) FROM pg_stat_activity WHERE usename = 'dbsc_ro' AND state <> 'idle' AND query LIKE '%{what}%'"
            )
        } else {
            "SELECT COUNT(*) FROM sys.dm_exec_requests r JOIN sys.dm_exec_sessions s ON s.session_id = r.session_id \
             WHERE s.login_name = 'dbsc_ro'"
                .into()
        };
        admin_cell(&self.admin, self.postgres(), &sql).await
    }
}

/// One value read as the administrator, outside the code under test: `execute` refuses an account that can write.
async fn admin_cell(admin: &ConnectionSecret, postgres: bool, sql: &str) -> String {
    if postgres {
        let options = sqlx::postgres::PgConnectOptions::new_without_pgpass()
            .host(&admin.host)
            .port(admin.port)
            .database(&admin.database)
            .username(&admin.username)
            .password(&admin.password)
            .ssl_mode(sqlx::postgres::PgSslMode::Disable);
        let mut db = sqlx::PgConnection::connect_with(&options).await.expect("admin connection");
        let query = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql.to_string()));
        let value = query.fetch_one(&mut db).await.expect("admin query");
        db.close().await.unwrap();
        value.to_string()
    } else {
        let mut config = tiberius::Config::new();
        config.host(&admin.host);
        config.port(admin.port);
        config.database(&admin.database);
        config.authentication(tiberius::AuthMethod::sql_server(&admin.username, &admin.password));
        config.trust_cert();
        let tcp = tokio::net::TcpStream::connect((admin.host.as_str(), admin.port)).await.unwrap();
        let mut db = tiberius::Client::connect(config, tcp.compat_write()).await.expect("admin connection");
        let row = db.simple_query(sql.to_string()).await.expect("admin query").into_row().await.expect("admin row");
        row.expect("a row").get::<i32, _>(0).expect("a number").to_string()
    }
}

/// `None`, with the reason printed, when the sample database or its password is not there.
async fn target(kind: DbKind) -> Option<Target> {
    let postgres = kind == DbKind::Postgres;
    let port = if postgres { 55432 } else { 51433 };
    let reachable = matches!(
        tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(("127.0.0.1", port))).await,
        Ok(Ok(_))
    );
    let admin_name = if postgres { "DEMO_PG_PASSWORD" } else { "DEMO_MSSQL_SA_PASSWORD" };
    let (true, Some(password), Some(admin_password)) = (reachable, env("DEMO_RO_PASSWORD"), env(admin_name)) else {
        eprintln!(
            "SKIPPED: the {} sample database on 127.0.0.1:{port} is down, or DEMO_RO_PASSWORD / {admin_name} is not in .env",
            kind.id()
        );
        return None;
    };
    let read_only = ConnectionSecret {
        host: "127.0.0.1".into(),
        port,
        database: "shop".into(),
        username: "dbsc_ro".into(),
        password,
        use_tls: !postgres,
        trust_cert: !postgres,
    };
    let admin = ConnectionSecret {
        username: if postgres { "postgres" } else { "sa" }.into(),
        password: admin_password,
        ..read_only.clone()
    };
    let database: Arc<dyn TargetDatabase> = if postgres {
        Arc::new(PostgresDatabase::new(GuardLimits::default()))
    } else {
        Arc::new(SqlServerDatabase::new(GuardLimits::default()))
    };
    Some(Target { kind, database, read_only, admin })
}

/// One test on each database: `name::postgres` and `name::sql_server`.
macro_rules! live {
    ($name:ident, $t:ident, $body:block) => {
        mod $name {
            use super::*;

            async fn body($t: Target) $body

            #[tokio::test]
            async fn postgres() {
                let _turn = ONE_AT_A_TIME.lock().await;
                if let Some(t) = target(DbKind::Postgres).await {
                    body(t).await;
                }
            }

            #[tokio::test]
            async fn sql_server() {
                let _turn = ONE_AT_A_TIME.lock().await;
                if let Some(t) = target(DbKind::SqlServer).await {
                    body(t).await;
                }
            }
        }
    };
}

/// Set-up statements as the administrator, outside the code under test. An error names the statement by number only,
/// because a statement may hold a password.
async fn admin_batch(admin: &ConnectionSecret, postgres: bool, statements: &[String]) {
    if postgres {
        let options = sqlx::postgres::PgConnectOptions::new_without_pgpass()
            .host(&admin.host)
            .port(admin.port)
            .database(&admin.database)
            .username(&admin.username)
            .password(&admin.password)
            .ssl_mode(sqlx::postgres::PgSslMode::Disable);
        let mut db = sqlx::PgConnection::connect_with(&options).await.expect("admin connection");
        for (n, sql) in statements.iter().enumerate() {
            let done = sqlx::raw_sql(sqlx::AssertSqlSafe(sql.clone())).execute(&mut db).await;
            assert!(done.is_ok(), "admin statement {n} failed: {}", done.err().unwrap());
        }
        db.close().await.unwrap();
    } else {
        let mut config = tiberius::Config::new();
        config.host(&admin.host);
        config.port(admin.port);
        config.database(&admin.database);
        config.authentication(tiberius::AuthMethod::sql_server(&admin.username, &admin.password));
        config.trust_cert();
        let tcp = tokio::net::TcpStream::connect((admin.host.as_str(), admin.port)).await.unwrap();
        let mut db = tiberius::Client::connect(config, tcp.compat_write()).await.expect("admin connection");
        for (n, sql) in statements.iter().enumerate() {
            let done = match db.simple_query(sql.clone()).await {
                Ok(stream) => stream.into_results().await.map(drop),
                Err(error) => Err(error),
            };
            assert!(done.is_ok(), "admin statement {n} failed: {}", done.err().unwrap());
        }
    }
}

/// A scratch database holding `cust_mst`, and a login `dbsc_scratch_user` that may only read it. Dropped again even
/// when `test` panics.
async fn in_scratch<F>(t: &Target, name: &str, test: F)
where
    F: AsyncFnOnce(ConnectionSecret, ConnectionSecret),
{
    in_database(t, &format!("dbsc_scratch_{name}"), test).await;
}

/// `in_scratch` with the database's whole name; its reader is `<name>_user`.
async fn in_database<F>(t: &Target, database: &str, test: F)
where
    F: AsyncFnOnce(ConnectionSecret, ConnectionSecret),
{
    let database = database.to_string();
    let user = format!("{database}_user");
    let password = t.read_only.password.replace('\'', "''"); // already meets the complexity rule
    let admin = ConnectionSecret { database: database.clone(), ..t.admin.clone() };
    let reader = ConnectionSecret { username: user.clone(), password: t.read_only.password.clone(), ..admin.clone() };
    let server = ConnectionSecret { database: if t.postgres() { "postgres" } else { "master" }.into(), ..t.admin.clone() };
    let table = "CREATE TABLE cust_mst (c_id int PRIMARY KEY, c_nm varchar(60), c_city varchar(40), c_seg varchar(10))";

    let (drop_all, create, inside): (Vec<String>, Vec<String>, Vec<String>) = if t.postgres() {
        (
            vec![format!("DROP DATABASE IF EXISTS {database} WITH (FORCE)"), format!("DROP ROLE IF EXISTS {user}")],
            vec![format!("CREATE DATABASE {database}"), format!("CREATE ROLE {user} LOGIN PASSWORD '{password}'")],
            vec![table.into(), format!("GRANT SELECT ON cust_mst TO {user}")],
        )
    } else {
        (
            vec![
                format!("IF DB_ID('{database}') IS NOT NULL ALTER DATABASE {database} SET SINGLE_USER WITH ROLLBACK IMMEDIATE"),
                format!("IF DB_ID('{database}') IS NOT NULL DROP DATABASE {database}"),
                format!("IF SUSER_ID('{user}') IS NOT NULL DROP LOGIN {user}"),
            ],
            vec![format!("CREATE DATABASE {database}"), format!("CREATE LOGIN {user} WITH PASSWORD = '{password}'")],
            vec![table.into(), format!("CREATE USER {user} FOR LOGIN {user}"), format!("GRANT SELECT ON cust_mst TO {user}")],
        )
    };

    admin_batch(&server, t.postgres(), &drop_all).await;
    admin_batch(&server, t.postgres(), &create).await;
    admin_batch(&admin, t.postgres(), &inside).await;
    let outcome = std::panic::AssertUnwindSafe(test(admin, reader)).catch_unwind().await;
    admin_batch(&server, t.postgres(), &drop_all).await;
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

fn texts(row: &[Option<String>]) -> Vec<&str> {
    row.iter().map(|cell| cell.as_deref().unwrap_or("<null>")).collect()
}

fn type_names(result: &QueryResult) -> Vec<&str> {
    result.columns.iter().map(|c| c.type_name.as_str()).collect()
}

live!(admin_account_is_refused_and_read_only_account_passes, t, {
    let admin = t.database.check_read_only(&t.admin).await.unwrap();
    assert!(!admin.read_only(), "{:?}", admin.write_rights);
    let report = t.database.check_read_only(&t.read_only).await.unwrap();
    assert_eq!(report.write_rights, Vec::<String>::new());
    assert_eq!(report.case_sensitive, if t.postgres() { None } else { Some(false) });
});

live!(one_column_update_grant_is_enough_to_refuse, t, {
    in_scratch(&t, "grant", async |admin, reader| {
        let before = t.database.check_read_only(&reader).await.unwrap();
        assert_eq!(before.write_rights, Vec::<String>::new());
        let user = &reader.username;
        let grant = if t.postgres() {
            format!("GRANT UPDATE (c_nm) ON cust_mst TO {user}")
        } else {
            format!("GRANT UPDATE ON cust_mst (c_nm) TO {user}")
        };
        admin_batch(&admin, t.postgres(), &[grant]).await;
        let report = t.database.check_read_only(&reader).await.unwrap();
        assert!(report.write_rights.iter().any(|r| r.contains("UPDATE")), "{:?}", report.write_rights);
    })
    .await;
});

/// A function the account check lets through (it takes no row) and that writes with its owner's rights: what is left
/// to stop it is the run's read-only transaction.
const WRITER: &str = "CREATE FUNCTION public.dbsc_write() RETURNS int LANGUAGE sql SECURITY DEFINER \
                      AS 'INSERT INTO cust_mst VALUES (999) RETURNING c_id'";

// ADR 0004: the account is checked before every run, so an administrator's statement does not reach the database.
live!(an_admin_write_that_skipped_the_guard_is_refused_before_it_runs, t, {
    in_scratch(&t, "write", async |admin, reader| {
        for sql in ["INSERT INTO cust_mst VALUES (999,'x','y','z')", "CREATE TABLE dbsc_left (x int)"] {
            let refused = t.run(&admin, sql, 500, 30).await.unwrap_err();
            assert!(refused.message.starts_with("This account can change data."), "{sql}: {}", refused.message);
        }
        assert_eq!(t.first_cell(&reader, "SELECT COUNT(*) FROM cust_mst").await, "0");
        let tables = "SELECT COUNT(*) FROM information_schema.tables WHERE table_name = 'dbsc_left'";
        assert_eq!(admin_cell(&admin, t.postgres(), tables).await, "0");
        if t.postgres() {
            admin_batch(&admin, true, &[WRITER.to_string()]).await;
            let stopped = t.run(&reader, "SELECT public.dbsc_write()", 500, 30).await.unwrap_err();
            assert_eq!(stopped.code, "25006", "refused by the read-only transaction");
            assert_eq!(t.first_cell(&reader, "SELECT COUNT(*) FROM cust_mst").await, "0");
        }
    })
    .await;
});

live!(a_second_statement_cannot_leave_the_read_only_transaction, t, {
    if t.postgres() {
        in_scratch(&t, "multi", async |admin, reader| {
            admin_batch(&admin, true, &[WRITER.to_string()]).await;
            assert!(t.run(&reader, "COMMIT; SELECT public.dbsc_write()", 500, 30).await.is_err());
            assert_eq!(t.first_cell(&reader, "SELECT COUNT(*) FROM cust_mst").await, "0");
        })
        .await;
    }
});

live!(introspection_reads_tables_keys_joins_and_comments, t, {
    let model = t.database.introspect(&t.read_only).await.unwrap();
    assert_eq!(model.dialect, t.kind.id());
    let mut names: Vec<_> = model.tables.iter().map(|table| table.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["cust_mst", "ord_hdr", "ord_ln", "pay_txn", "prd_mst", "v_order_total"]);

    let orders = model.tables.iter().find(|table| table.name == "ord_hdr").unwrap();
    assert_eq!(orders.schema, if t.postgres() { "public" } else { "dbo" });
    assert_eq!(orders.meaning, "Order header, one row per order");
    let columns: Vec<_> = orders.columns.iter().map(|c| (c.name.as_str(), c.type_name.as_str(), c.pk)).collect();
    let (integer, day, flag) = if t.postgres() { ("integer", "date", "character(1)") } else { ("int", "date", "char(1)") };
    assert_eq!(
        columns,
        [("o_id", integer, true), ("c_id", integer, false), ("o_dt", day, false), ("ship_dt", day, false), ("sts", flag, false)]
    );
    assert_eq!(orders.columns[4].meaning, "N=New, S=Shipped, C=Cancelled, R=Returned");

    let customers = model.tables.iter().find(|table| table.name == "cust_mst").unwrap();
    let text = if t.postgres() { "character varying(60)" } else { "varchar(60)" };
    assert_eq!(customers.columns[1].type_name, text);
    let products = model.tables.iter().find(|table| table.name == "prd_mst").unwrap();
    let price = if t.postgres() { "numeric(10,2)" } else { "decimal(10,2)" };
    assert_eq!(products.columns.last().unwrap().type_name, price);

    let schema = &orders.schema;
    let joins: Vec<_> = model.joins.iter().map(|j| format!("{} > {}", j.from, j.to)).collect();
    // pay_txn has no foreign key on purpose.
    assert_eq!(
        joins,
        [("ord_hdr.c_id", "cust_mst.c_id"), ("ord_ln.o_id", "ord_hdr.o_id"), ("ord_ln.p_id", "prd_mst.p_id")]
            .map(|(from, to)| format!("{schema}.{from} > {schema}.{to}"))
    );
    assert!(model.joins.iter().all(|j| j.origin == "fk" && j.confirmed && j.kind == "many-to-one"));
});

live!(wrong_password_gives_a_safe_message, t, {
    let wrong = ConnectionSecret { password: "MARKER-wrong".into(), ..t.read_only.clone() };
    let error = t.database.check_read_only(&wrong).await.unwrap_err();
    assert!(error.message.contains("refused"), "{error:?}");
    assert!(!format!("{error:?}{:?}", error.detail).contains("MARKER"));
});

live!(a_server_that_is_not_there_gives_a_safe_message, t, {
    let nowhere = ConnectionSecret { port: 1, ..t.read_only.clone() };
    let error = t.database.introspect(&nowhere).await.unwrap_err();
    assert_eq!(error.message, "Could not reach the database. Check host, port and TLS options.");
    assert!(!error.retryable);
});

live!(rows_are_capped_and_formatted, t, {
    let sql = "SELECT o_id, o_dt, ship_dt, sts FROM ord_hdr ORDER BY o_id";
    let result = t.run(&t.read_only, sql, 3, 30).await.unwrap();
    assert_eq!(result.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["o_id", "o_dt", "ship_dt", "sts"]);
    let types = if t.postgres() { ["integer", "date", "date", "character(1)"] } else { ["int", "date", "date", "char"] };
    assert_eq!(type_names(&result), types);
    assert_eq!(result.rows.len(), 3);
    assert!(result.truncated);
    assert_eq!(texts(&result.rows[0][..2]), ["1", "2026-01-12"]);
    let all = t.run(&t.read_only, "SELECT c_id FROM cust_mst", 500, 30).await.unwrap();
    assert!(!all.truncated);
    let exact = t.run(&t.read_only, "SELECT c_id FROM cust_mst", 50, 30).await.unwrap();
    assert!(!exact.truncated && exact.rows.len() == 50);
    let none = t.run(&t.read_only, "SELECT c_id FROM cust_mst WHERE c_id < 0", 500, 30).await.unwrap();
    assert_eq!((none.columns.len(), none.rows.len()), (1, 0));
});

live!(every_kind_of_value_is_shown_as_the_reference_showed_it, t, {
    // (expression, type name, text shown)
    let long = "x".repeat(2000) + "...";
    let cases: Vec<(&str, &str, Option<&str>)> = if t.postgres() {
        vec![
            ("true", "boolean", Some("True")),
            ("false", "boolean", Some("False")),
            ("-0.05::numeric(10,2)", "numeric", Some("-0.05")),
            ("1.5::float8", "double precision", Some("1.5")),
            ("1e20::float8", "double precision", Some("1E+20")),
            ("1.1::real", "real", Some("1.1")),
            (r"'\x000aff'::bytea", "bytea", Some("0x000AFF")),
            ("DATE '2026-01-12'", "date", Some("2026-01-12")),
            ("TIMESTAMP '2026-01-12 10:00:00.997654'", "timestamp without time zone", Some("2026-01-12 10:00:00.997")),
            ("TIMESTAMPTZ '2026-01-12 10:00:00+05:30'", "timestamp with time zone", Some("2026-01-12 04:30:00")),
            ("TIME '13:45:30.5'", "time without time zone", Some("13:45:30.5000000")),
            ("ARRAY[1,2,NULL]", "integer[]", Some("1, 2, ")),
            ("ARRAY['a b','c,d']", "text[]", Some("a b, c,d")),
            ("NULL::int", "integer", None),
            ("repeat('x', 3000)", "text", Some(&long)),
            ("INTERVAL '1 mon 2 days'", "interval", Some("1 mon 2 days")),
            (r#"'{"a": 1}'::jsonb"#, "jsonb", Some(r#"{"a": 1}"#)),
            ("'A0EEBC99-9C0B-4EF8-BB6D-6BB9BD380A11'::uuid", "uuid", Some("a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11")),
        ]
    } else {
        vec![
            ("CAST(1 AS bit)", "bit", Some("True")),
            ("CAST(255 AS tinyint)", "tinyint", Some("255")),
            ("CAST(-2 AS smallint)", "smallint", Some("-2")),
            ("CAST(3 AS int)", "int", Some("3")),
            ("CAST(9000000000 AS bigint)", "bigint", Some("9000000000")),
            ("CAST(-0.05 AS decimal(10,2))", "decimal", Some("-0.05")),
            ("CAST(12.5 AS numeric(10,3))", "numeric", Some("12.500")),
            ("CAST(1234.5 AS money)", "money", Some("1234.5000")),
            ("CAST(-7.25 AS smallmoney)", "money", Some("-7.2500")),
            ("CAST(1.5 AS float)", "float", Some("1.5")),
            ("CAST(1.1 AS real)", "real", Some("1.1")),
            ("0x000AFF", "varbinary", Some("0x000AFF")),
            ("CAST('2026-01-12' AS date)", "date", Some("2026-01-12")),
            ("CAST('2026-01-12T10:00:00.997' AS datetime)", "datetime", Some("2026-01-12 10:00:00.997")),
            ("CAST('2026-01-12T10:00:00' AS smalldatetime)", "smalldatetime", Some("2026-01-12 10:00:00")),
            ("CAST('2026-01-12T10:00:00.1234567' AS datetime2)", "datetime2", Some("2026-01-12 10:00:00.123")),
            ("CAST('13:45:30.5' AS time)", "time", Some("13:45:30.5000000")),
            ("CAST('2026-01-12 10:00:00 +05:30' AS datetimeoffset)", "datetimeoffset", Some("01/12/2026 10:00:00 +05:30")),
            (
                "CAST('6F9619FF-8B86-D011-B42D-00C04FC964FF' AS uniqueidentifier)",
                "uniqueidentifier",
                Some("6f9619ff-8b86-d011-b42d-00c04fc964ff"),
            ),
            ("NCHAR(233) + N'x'", "nvarchar", Some("\u{e9}x")),
            ("CAST(NULL AS int)", "int", None),
            ("REPLICATE(CAST('x' AS varchar(max)), 3000)", "varchar", Some(&long)),
            ("CAST(CAST(5 AS int) AS sql_variant)", "sql_variant", Some("5")),
            ("hierarchyid::Parse('/1/')", "udt", Some("0x58")),
        ]
    };
    let list: Vec<_> = cases.iter().enumerate().map(|(n, case)| format!("{} AS c{n}", case.0)).collect();
    let result = t.run(&t.read_only, &format!("SELECT {}", list.join(", ")), 5, 30).await.unwrap();
    for (n, (expression, type_name, shown)) in cases.iter().enumerate() {
        assert_eq!((result.columns[n].type_name.as_str(), result.rows[0][n].as_deref()), (*type_name, *shown), "{expression}");
    }
});

live!(a_slow_query_stops_at_the_timeout_and_frees_the_session, t, {
    // Sent straight to the executor: the guard would never let these through.
    let sql = if t.postgres() { "SELECT pg_sleep(10)" } else { "WAITFOR DELAY '00:00:10'" };
    let started = Instant::now();
    let error = t.run(&t.read_only, sql, 500, 1).await.unwrap_err();
    assert_eq!(error.message, "The query ran longer than the time limit of 1 seconds.");
    assert!(!error.retryable);
    assert!(started.elapsed() < Duration::from_secs(8), "{:?}", started.elapsed());
    assert_eq!(t.running("pg_sleep(10)").await, "0");
});

live!(a_dropped_request_frees_the_session, t, {
    let sql = if t.postgres() { "SELECT pg_sleep(20)" } else { "WAITFOR DELAY '00:00:20'" };
    {
        let mut call = std::pin::pin!(t.run(&t.read_only, sql, 500, 30));
        assert!(tokio::time::timeout(Duration::from_secs(4), &mut call).await.is_err(), "still waiting when dropped");
        assert_eq!(t.running("pg_sleep(20)").await, "1", "the server is running it");
    }
    let started = Instant::now();
    while t.running("pg_sleep(20)").await != "0" {
        assert!(started.elapsed() < Duration::from_secs(8), "the statement is still running on the server");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
});

// R-8: dropping the call stops the statement on the server, and the run's place is free only when it has ended. A
// light statement, which would end by itself after 6 seconds.
live!(r3298_r8_a_dropped_run_is_stopped_and_frees_its_place, t, {
    let text = if t.postgres() { "SELECT pg_sleep(6)" } else { "WAITFOR DELAY '00:00:06'" };
    let sql = SafeSql::from_guard(text.into(), Vec::new());
    let limits = QueryLimits { max_rows: 1, timeout_seconds: 30 };
    // The place is a sender: its receiver answers only once the place is dropped.
    let (place, mut freed) = tokio::sync::oneshot::channel::<()>();
    {
        let mut call = std::pin::pin!(t.database.execute(&t.read_only, &sql, limits, Box::new(place)));
        assert!(tokio::time::timeout(Duration::from_secs(2), &mut call).await.is_err(), "still waiting when dropped");
        assert_eq!(t.running("pg_sleep(6)").await, "1", "the server is running it");
        assert!(freed.try_recv().is_err_and(|e| e == tokio::sync::oneshot::error::TryRecvError::Empty));
    }
    // Both are well before the statement would have ended by itself.
    let dropped = Instant::now();
    assert!(tokio::time::timeout(Duration::from_secs(2), freed).await.is_ok(), "the place was not freed");
    while t.running("pg_sleep(6)").await != "0" {
        assert!(dropped.elapsed() < Duration::from_secs(3), "the statement is still running on the server");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
});

live!(a_huge_series_ends_at_the_timeout_and_releases_the_connection, t, {
    if !t.postgres() {
        return;
    }
    // Past the guard on purpose. In the select list the rows stream, so the time limit is what ends it. Never write
    // this as FROM generate_series: that is buffered to temporary files first and can exhaust the server's memory.
    let sql = "SELECT count(*) FROM (SELECT generate_series(1::bigint, 1000000000)) huge";
    let started = Instant::now();
    let error = t.run(&t.read_only, sql, 500, 1).await.unwrap_err();
    assert!(error.message.contains("time limit"), "{error:?}");
    assert!(started.elapsed() < Duration::from_secs(8));
    assert_eq!(t.running(") huge").await, "0");
    assert_eq!(t.first_cell(&t.read_only, "SELECT 1").await, "1");
    let allowed = AllowedObjects { case_sensitive: Some(false), ..AllowedObjects::default() };
    assert!(t.database.guard(sql, &allowed).is_err());
});

live!(a_huge_result_is_cut_at_the_cap_without_being_loaded, t, {
    // No LIMIT and no TOP in the SQL: the app itself stops at the cap and says so.
    let sql = "SELECT a.o_id FROM ord_hdr a CROSS JOIN ord_hdr b CROSS JOIN ord_hdr c";
    let before = ALLOCATED.load(Ordering::Relaxed);
    let result = t.run(&t.read_only, sql, 500, 30).await.unwrap();
    assert_eq!(result.rows.len(), 500);
    assert!(result.truncated);
    assert!(ALLOCATED.load(Ordering::Relaxed) - before < 200_000_000);
    let started = Instant::now();
    while t.running("CROSS JOIN ord_hdr c").await != "0" {
        assert!(started.elapsed() < Duration::from_secs(8), "the cut query is still running on the server");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
});

live!(a_database_error_says_whether_it_is_worth_a_retry, t, {
    let error = t.run(&t.read_only, "SELECT nope FROM cust_mst", 1, 30).await.unwrap_err();
    assert!(error.retryable);
    assert!(error.detail.as_deref().unwrap().contains("nope"), "{:?}", error.detail);
    assert_eq!(error.code, if t.postgres() { "42703" } else { "207" });
    assert_eq!(error.message, format!("The database returned error {}.", error.code));

    // No right to write: rewriting the query will not help.
    let insert = "INSERT INTO cust_mst VALUES (999,'x','y','z')";
    let denied = t.run(&t.read_only, insert, 1, 30).await.unwrap_err();
    assert_eq!((denied.code.as_str(), denied.retryable), (if t.postgres() { "25006" } else { "229" }, false));
});

live!(an_error_after_the_first_rows_is_still_an_error, t, {
    let sql = "SELECT 1 / (25 - c_id) FROM cust_mst ORDER BY c_id";
    let error = t.run(&t.read_only, sql, 500, 30).await.unwrap_err();
    assert_eq!(error.code, if t.postgres() { "22012" } else { "8134" });
});

live!(newly_allowed_constructs_run, t, {
    // The guard allows these; the database runs them.
    let cases: &[(&str, usize)] = if t.postgres() {
        &[
            ("SELECT m::date FROM generate_series(DATE '2026-01-01', DATE '2026-03-01', INTERVAL '1 month') m", 3),
            ("SELECT * FROM (VALUES (1), (2)) v(n)", 2),
            ("SELECT count(*) FROM ord_hdr WHERE o_dt + make_interval(hours => 1) > o_dt", 1),
        ]
    } else {
        &[("SELECT value FROM GENERATE_SERIES(1, 3)", 3), ("SELECT * FROM (VALUES (1), (2)) v(n)", 2)]
    };
    let model = t.database.introspect(&t.read_only).await.unwrap();
    let orders = model.tables.iter().find(|table| table.name == "ord_hdr").unwrap();
    let name = if t.postgres() { "public.ord_hdr" } else { "dbo.ord_hdr" }.to_string();
    let columns = orders.columns.iter().map(|c| c.name.clone()).collect();
    let types = orders.columns.iter().map(|c| (c.name.clone(), c.type_name.clone())).collect();
    let allowed = AllowedObjects {
        tables: vec![name.clone()],
        types: [(name.clone(), types)].into(),
        columns: Some([(name, columns)].into()),
        case_sensitive: Some(false),
        ..AllowedObjects::default()
    };
    for (sql, rows) in cases {
        let safe = t.database.guard(sql, &allowed).unwrap_or_else(|no| panic!("{sql}: {}", no.reason));
        let limits = QueryLimits { max_rows: 500, timeout_seconds: 30 };
        let result = t.database.execute(&t.read_only, &safe, limits, Box::new(())).await;
        assert_eq!(result.unwrap().rows.len(), *rows, "{}", safe.as_str());
    }
});

live!(an_unwanted_server_certificate_or_missing_tls_is_refused, t, {
    // The PostgreSQL sample has no TLS; the SQL Server sample signs its own certificate.
    let strict = ConnectionSecret { use_tls: true, trust_cert: false, ..t.read_only.clone() };
    let error = t.database.check_read_only(&strict).await.unwrap_err();
    assert_eq!(error.message, "Could not reach the database. Check host, port and TLS options.");
});

live!(the_session_has_this_computers_time_zone, t, {
    if t.postgres() {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        assert_eq!(t.first_cell(&t.read_only, "SELECT CURRENT_DATE").await, today);
        let zone = t.first_cell(&t.read_only, "SELECT current_setting('TimeZone')").await;
        let link = std::fs::read_link("/etc/localtime").unwrap();
        assert!(link.to_str().unwrap().ends_with(&zone), "{zone}");
    }
});

live!(sql_server_refuses_an_account_whose_default_schema_is_not_dbo, t, {
    if !t.postgres() {
        in_scratch(&t, "schema", async |admin, reader| {
            let user = &reader.username;
            admin_batch(&admin, false, &["CREATE SCHEMA other".into(), format!("ALTER USER {user} WITH DEFAULT_SCHEMA = other")])
                .await;
            let error = t.run(&reader, "SELECT COUNT(*) FROM dbo.cust_mst", 1, 30).await.unwrap_err();
            assert_eq!(error.message, "The read-only user's default schema must be dbo.");
        })
        .await;
    }
});

// ADR 0004, M3 (b): `c_seg` of `shop` is left out of what this test offers to the guard; nothing in the database changes.
live!(m3_select_star_omits_the_column, t, {
    let report = t.database.check_read_only(&t.read_only).await.unwrap();
    let model = t.database.introspect(&t.read_only).await.unwrap();
    let mut allowed = AllowedObjects { case_sensitive: report.case_sensitive, ..Default::default() };
    let mut offered = std::collections::HashMap::new();
    for table in model.tables.iter().filter(|table| ["cust_mst", "ord_hdr"].contains(&table.name.as_str())) {
        let name = format!("{}.{}", table.schema, table.name);
        let every: Vec<String> = table.columns.iter().map(|c| c.name.clone()).collect();
        offered.insert(name.clone(), every.iter().filter(|c| *c != "c_seg").cloned().collect::<Vec<_>>());
        allowed.catalog.insert(name.clone(), every);
        allowed.types.insert(name.clone(), table.columns.iter().map(|c| (c.name.clone(), c.type_name.clone())).collect());
        allowed.tables.push(name);
    }
    allowed.columns = Some(offered);
    let schema = if t.postgres() { "public" } else { "dbo" };
    assert!(allowed.catalog[&format!("{schema}.cust_mst")].contains(&"c_seg".to_string()), "shop.cust_mst has c_seg");

    let mut statements = vec![
        "SELECT * FROM cust_mst",
        "SELECT c.* FROM cust_mst c",
        "SELECT * FROM (SELECT * FROM cust_mst) d",
        "WITH w AS (SELECT * FROM cust_mst) SELECT * FROM w",
        "SELECT * FROM ord_hdr o JOIN cust_mst c ON c.c_id = o.c_id",
    ];
    if t.postgres() {
        statements.extend([
            "SELECT * FROM ord_hdr JOIN cust_mst USING (c_id)",
            "SELECT * FROM ord_hdr NATURAL JOIN cust_mst",
            "SELECT * FROM cust_mst AS a(one, two)",
        ]);
    }
    let limits = QueryLimits { max_rows: 5, timeout_seconds: 30 };
    for sql in statements {
        let safe = t.database.guard(sql, &allowed).unwrap_or_else(|r| panic!("{sql}: {}", r.reason));
        let result =
            t.database.execute(&t.read_only, &safe, limits, Box::new(())).await.unwrap_or_else(|e| panic!("{sql}: {e:?}"));
        let names: Vec<&str> = result.columns.iter().map(|c| c.name.as_str()).collect();
        assert!(!result.rows.is_empty() && names.len() > 2, "{sql}: {names:?}");
        assert!(!names.contains(&"c_seg"), "{sql}: {names:?}");
        println!("{} {sql} -> {names:?}", t.kind.id());
    }
    let mut refused = vec!["SELECT c_seg FROM cust_mst", "SELECT c_id FROM cust_mst WHERE c_seg = 'x'"];
    if t.postgres() {
        refused.extend(["SELECT cust_mst FROM cust_mst", "SELECT row_to_json(c) FROM cust_mst c"]);
    }
    for sql in refused {
        let reason = t.database.guard(sql, &allowed).expect_err(sql).reason;
        println!("{} {sql} -> refused: {reason}", t.kind.id());
    }
});

// ADR 0004, M4: bytes per row. Scratch databases are `dbsc_truth_m4_*`, made and dropped by the test.

async fn pg_admin(admin: &ConnectionSecret) -> sqlx::PgConnection {
    let options = sqlx::postgres::PgConnectOptions::new_without_pgpass()
        .host(&admin.host)
        .port(admin.port)
        .database(&admin.database)
        .username(&admin.username)
        .password(&admin.password)
        .ssl_mode(sqlx::postgres::PgSslMode::Disable);
    sqlx::PgConnection::connect_with(&options).await.expect("admin connection")
}

async fn ms_admin(admin: &ConnectionSecret) -> tiberius::Client<tokio_util::compat::Compat<tokio::net::TcpStream>> {
    let mut config = tiberius::Config::new();
    config.host(&admin.host);
    config.port(admin.port);
    config.database(&admin.database);
    config.authentication(tiberius::AuthMethod::sql_server(&admin.username, &admin.password));
    config.trust_cert();
    let tcp = tokio::net::TcpStream::connect((admin.host.as_str(), admin.port)).await.unwrap();
    tiberius::Client::connect(config, tcp.compat_write()).await.expect("admin connection")
}

/// Runs `sql` with one text parameter, so that a large value is sent as it is and never built by the server.
async fn admin_with_text(admin: &ConnectionSecret, postgres: bool, sql: &str, value: &str) {
    if postgres {
        let mut db = pg_admin(admin).await;
        sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).bind(value).execute(&mut db).await.expect("admin insert");
        db.close().await.unwrap();
    } else {
        let mut db = ms_admin(admin).await;
        db.execute(sql.to_string(), &[&value]).await.expect("admin insert");
    }
}

async fn grant_select(admin: &ConnectionSecret, postgres: bool, user: &str, tables: &[&str]) {
    let grants: Vec<String> = tables.iter().map(|table| format!("GRANT SELECT ON {table} TO {user}")).collect();
    admin_batch(admin, postgres, &grants).await;
}

/// The statement as written, read directly by the test: every value as the server's text.
async fn unwrapped(reader: &ConnectionSecret, postgres: bool, sql: &str) -> Vec<Vec<Option<String>>> {
    if postgres {
        let mut db = pg_admin(reader).await;
        let found = sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string())).fetch_all(&mut db).await.expect("direct read");
        let rows = found
            .iter()
            .map(|row| {
                use sqlx::{Row as _, ValueRef as _};
                (0..row.len())
                    .map(|i| {
                        let value = row.try_get_raw(i).unwrap();
                        (!value.is_null()).then(|| value.as_str().unwrap().to_string())
                    })
                    .collect()
            })
            .collect();
        db.close().await.unwrap();
        rows
    } else {
        let mut db = ms_admin(reader).await;
        let found = db.simple_query(sql.to_string()).await.expect("direct read").into_first_result().await.expect("rows");
        found
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|value| match value {
                        tiberius::ColumnData::String(text) => text.map(|t| t.into_owned()),
                        tiberius::ColumnData::I32(n) => n.map(|n| n.to_string()),
                        other => panic!("a type the order test does not read: {other:?}"),
                    })
                    .collect()
            })
            .collect()
    }
}

live!(m4_large_cell_arrives_cut, t, {
    in_database(&t, "dbsc_truth_m4_cell", async |admin, reader| {
        let postgres = t.postgres();
        let kind = if postgres { "text" } else { "varchar(max)" };
        admin_batch(&admin, postgres, &[format!("CREATE TABLE big (v {kind})")]).await;
        grant_select(&admin, postgres, &reader.username, &["big"]).await;
        let parameter = if postgres { "$1" } else { "@P1" };
        let stored = "x".repeat(10 * 1024 * 1024);
        admin_with_text(&admin, postgres, &format!("INSERT INTO big VALUES ({parameter})"), &stored).await;
        drop(stored);

        let before = ALLOCATED.load(Ordering::Relaxed);
        let result = t.run(&reader, "SELECT v FROM big", 500, 30).await.unwrap();
        let taken = ALLOCATED.load(Ordering::Relaxed) - before;
        println!("{} m4: {taken} bytes allocated for a run over a stored 10 MB value", t.kind.id());
        assert_eq!(result.rows, [[Some("x".repeat(2000) + "...")]]);
        assert!(!result.truncated, "the cell is cut, not the result");
        assert_eq!(
            (result.columns[0].name.as_str(), result.columns[0].type_name.as_str()),
            ("v", if postgres { "text" } else { "varchar" })
        );
        assert!(taken < 4_000_000, "the large value travelled to the app: {taken} bytes allocated");
    })
    .await;
});

live!(m4_result_stops_at_16_mb, t, {
    in_database(&t, "dbsc_truth_m4_total", async |admin, reader| {
        let postgres = t.postgres();
        let kind = if postgres { "text" } else { "nvarchar(2000)" };
        let numbers: Vec<String> = (0..500).map(|n| format!("({n})")).collect();
        admin_batch(
            &admin,
            postgres,
            &[
                format!("CREATE TABLE wide (v {kind})"),
                "CREATE TABLE n (i int)".into(),
                format!("INSERT INTO n VALUES {}", numbers.join(",")),
            ],
        )
        .await;
        grant_select(&admin, postgres, &reader.username, &["wide", "n"]).await;
        let parameter = if postgres { "$1" } else { "@P1" };
        // 2,000 characters of three bytes each: 6,000 bytes a cell, 48,000 a row, 24 MB in 500 rows.
        admin_with_text(&admin, postgres, &format!("INSERT INTO wide VALUES ({parameter})"), &"\u{20ac}".repeat(2000)).await;

        let sql = "SELECT v, v, v, v, v, v, v, v FROM wide CROSS JOIN n";
        let result = t.run(&reader, sql, 500, 30).await.unwrap();
        let bytes: usize = result.rows.iter().flatten().flatten().map(String::len).sum();
        println!("{} m4: {} rows, {bytes} bytes of cell text", t.kind.id(), result.rows.len());
        assert!(result.truncated, "marked as cut");
        assert_eq!(result.rows.len(), 16 * 1024 * 1024 / 48_000);
        assert!(bytes <= 16 * 1024 * 1024 && bytes > 16 * 1024 * 1024 - 48_000, "{bytes}");

        let small = t.run(&reader, "SELECT v FROM wide CROSS JOIN n", 500, 30).await.unwrap();
        assert!(!small.truncated && small.rows.len() == 500, "3 MB is under the limit");
    })
    .await;
});

live!(m4_order_is_kept_through_the_wrapper, t, {
    in_database(&t, "dbsc_truth_m4_order", async |admin, reader| {
        let postgres = t.postgres();
        let text = if postgres { "text" } else { "nvarchar(40)" };
        // 3,000 rows with many ties in `city` and `score`; `name` is text, so the PostgreSQL wrapper applies.
        let values: Vec<String> =
            (0..3000).map(|n| format!("({n}, 'name {:04}', 'city {}', {})", (n * 7919) % 3000, n % 7, n % 11)).collect();
        let mut set_up = vec![format!("CREATE TABLE people (id int PRIMARY KEY, name {text}, city {text}, score int)")];
        set_up.extend(values.chunks(1000).map(|chunk| format!("INSERT INTO people VALUES {}", chunk.join(","))));
        if postgres {
            // Parallel plans, which return rows in no fixed order unless the statement asks for one.
            let database = &admin.database;
            set_up.extend(
                ["parallel_setup_cost = 0", "parallel_tuple_cost = 0", "min_parallel_table_scan_size = 0"]
                    .map(|setting| format!("ALTER DATABASE {database} SET {setting}")),
            );
            set_up.push("ANALYZE people".into());
        }
        admin_batch(&admin, postgres, &set_up).await;
        grant_select(&admin, postgres, &reader.username, &["people"]).await;
        let model = t.database.introspect(&reader).await.unwrap();
        let report = t.database.check_read_only(&reader).await.unwrap();
        let table = model.tables.iter().find(|table| table.name == "people").unwrap();
        let name = format!("{}.people", table.schema);
        let allowed = AllowedObjects {
            tables: vec![name.clone()],
            columns: Some([(name.clone(), table.columns.iter().map(|c| c.name.clone()).collect())].into()),
            types: [(name, table.columns.iter().map(|c| (c.name.clone(), c.type_name.clone())).collect())].into(),
            case_sensitive: report.case_sensitive,
            ..AllowedObjects::default()
        };

        let mut statements = vec![
            "SELECT id, name, city FROM people ORDER BY city, score DESC, id DESC",
            "SELECT name, city FROM people ORDER BY score, id",
            "SELECT DISTINCT city, score FROM people ORDER BY score DESC, city",
            "SELECT city, name FROM people WHERE score = 3 UNION SELECT city, name FROM people WHERE score = 4 ORDER BY city, name",
            "SELECT city FROM people UNION ALL SELECT name FROM people ORDER BY 1",
            "SELECT city FROM people INTERSECT SELECT city FROM people WHERE score = 1 ORDER BY city DESC",
            "SELECT name FROM people EXCEPT SELECT name FROM people WHERE score < 5 ORDER BY name DESC",
            "WITH w AS (SELECT name, city, id FROM people) SELECT name, city FROM w ORDER BY city DESC, id",
        ];
        if postgres {
            statements.extend([
                "SELECT id, name FROM people ORDER BY city, id LIMIT 100 OFFSET 250",
                "SELECT name FROM people ORDER BY name DESC LIMIT 20",
                "SELECT DISTINCT ON (city) city, name FROM people ORDER BY city, score DESC, id",
                "SELECT name, city FROM people ORDER BY length(name), name, id OFFSET 2900",
                "SELECT city, count(*) AS n, max(name) AS last FROM people GROUP BY city ORDER BY n DESC, city",
                "SELECT name, row_number() OVER (ORDER BY city, id) AS at FROM people ORDER BY at DESC",
                "SELECT name FROM people ORDER BY city, id FETCH FIRST 30 ROWS ONLY",
                "(SELECT name FROM people ORDER BY id LIMIT 5) UNION ALL (SELECT name FROM people ORDER BY id DESC LIMIT 5)",
            ]);
        } else {
            statements.extend([
                "SELECT id, name FROM people ORDER BY city, id OFFSET 250 ROWS FETCH NEXT 100 ROWS ONLY",
                "SELECT TOP (20) name FROM people ORDER BY name DESC",
            ]);
        }
        let limits = QueryLimits { max_rows: 10_000, timeout_seconds: 60 };
        let mut tried = 0;
        for sql in statements {
            let safe = t.database.guard(sql, &allowed).unwrap_or_else(|no| panic!("{sql}: {}", no.reason));
            let direct = unwrapped(&reader, postgres, safe.as_str()).await;
            let shown = t.database.execute(&reader, &safe, limits, Box::new(())).await.unwrap_or_else(|e| panic!("{sql}: {e:?}"));
            assert!(!direct.is_empty(), "{sql}");
            let at = direct.iter().zip(&shown.rows).position(|(a, b)| a != b);
            assert_eq!((shown.rows.len(), at), (direct.len(), None), "{sql}\n{}", safe.as_str());
            tried += 1;
        }
        println!("{} m4: the order held in {tried} of {tried} statements", t.kind.id());
    })
    .await;
});

/// Name, type name and shown text of each column of the only row.
fn shown(result: &QueryResult) -> Vec<(&str, &str, Option<&str>)> {
    assert_eq!(result.rows.len(), 1);
    let columns = result.columns.iter().zip(&result.rows[0]);
    columns.map(|(column, cell)| (column.name.as_str(), column.type_name.as_str(), cell.as_deref())).collect()
}

/// (column type, value written into it, type name shown, text shown). The column's name is `c` and its number.
type Stored = (&'static str, &'static str, &'static str, Option<&'static str>);

// What the app showed before the wrapper, for a normal-size value of every kind.
const PG_STORED: &[Stored] = &[
    ("smallint", "-2", "smallint", Some("-2")),
    ("integer", "3", "integer", Some("3")),
    ("bigint", "9000000000", "bigint", Some("9000000000")),
    ("numeric(10,2)", "-0.05", "numeric(10,2)", Some("-0.05")),
    ("numeric", "123456789012345678901234567890.5000", "numeric", Some("123456789012345678901234567890.5000")),
    ("real", "1.1", "real", Some("1.1")),
    ("double precision", "1e20", "double precision", Some("1E+20")),
    ("double precision", "'NaN'", "double precision", Some("NaN")),
    ("money", "1234.5", "money", Some("$1,234.50")),
    ("boolean", "true", "boolean", Some("True")),
    ("date", "'2026-01-12'", "date", Some("2026-01-12")),
    ("time", "'13:45:30.5'", "time without time zone", Some("13:45:30.5000000")),
    ("timetz", "'13:45:30+05:30'", "time with time zone", Some("13:45:30+05:30")),
    ("timestamp", "'2026-01-12 10:00:00.997654'", "timestamp without time zone", Some("2026-01-12 10:00:00.997")),
    ("timestamptz", "'2026-01-12 10:00:00+05:30'", "timestamp with time zone", Some("2026-01-12 04:30:00")),
    ("interval", "'1 mon 2 days'", "interval", Some("1 mon 2 days")),
    ("uuid", "'A0EEBC99-9C0B-4EF8-BB6D-6BB9BD380A11'", "uuid", Some("a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11")),
    ("text", "'two  spaces, a \"quote\", a \\ and trailing   '", "text", Some("two  spaces, a \"quote\", a \\ and trailing   ")),
    ("text", "''", "text", Some("")),
    ("text", "NULL", "text", None),
    ("text", "U&'caf\\00e9 \\+01F600'", "text", Some("caf\u{e9} \u{1F600}")),
    ("varchar(40)", "'ab  '", "character varying(40)", Some("ab  ")),
    ("char(6)", "'ab'", "character(6)", Some("ab    ")),
    // The one difference from before: a `char` column without a length is cut in the server, and its cast to text
    // drops the trailing spaces.
    ("bpchar", "'ab  '", "bpchar", Some("ab")),
    ("name", "'a_name'", "name", Some("a_name")),
    ("\"char\"", "'z'", "\"char\"", Some("z")),
    ("json", "'{\"a\":  1}'", "json", Some("{\"a\":  1}")),
    ("jsonb", "'{\"a\":  1}'", "jsonb", Some("{\"a\": 1}")),
    ("xml", "'<a b=\"1\">x</a>'", "xml", Some("<a b=\"1\">x</a>")),
    ("bytea", "'\\x000aff'", "bytea", Some("0x000AFF")),
    ("bytea", "'\\x'", "bytea", Some("0x")),
    ("bytea", "NULL", "bytea", None),
    ("inet", "'192.168.0.1'", "inet", Some("192.168.0.1")),
    ("inet", "'::1/64'", "inet", Some("::1/64")),
    ("cidr", "'10.0.0.0/8'", "cidr", Some("10.0.0.0/8")),
    ("macaddr", "'08:00:2b:01:02:03'", "macaddr", Some("08:00:2b:01:02:03")),
    ("bit(4)", "B'1010'", "bit(4)", Some("1010")),
    ("varbit", "B'101'", "bit varying", Some("101")),
    ("oid", "42", "oid", Some("42")),
    ("int4range", "'[1,5)'", "int4range", Some("[1,5)")),
    ("point", "'(1,2)'", "point", Some("(1,2)")),
    ("path", "'[(0,0),(1,1)]'", "path", Some("[(0,0),(1,1)]")),
    ("tsvector", "'b a'", "tsvector", Some("'a' 'b'")),
    ("mood", "'happy'", "mood", Some("happy")),
    ("pair", "ROW(1, 'x y')", "pair", Some("(1,\"x y\")")),
    ("short_text", "'domain'", "text", Some("domain")),
    ("integer[]", "'{1,2,NULL}'", "integer[]", Some("1, 2, ")),
    ("integer[]", "'{}'", "integer[]", Some("")),
    ("integer[]", "'{{1,2},{3,4}}'", "integer[]", Some("1, 2, 3, 4")),
    ("integer[]", "'[0:1]={7,8}'", "integer[]", Some("7, 8")),
    ("text[]", "ARRAY['a b', 'c,d', NULL, 'NULL', 'q\"u']", "text[]", Some("a b, c,d, , NULL, q\"u")),
    ("char(3)[]", "ARRAY['a', 'b']", "character(3)[]", Some("a  , b  ")),
    ("boolean[]", "'{t,f}'", "boolean[]", Some("True, False")),
    ("timestamp[]", "ARRAY['2026-01-12 10:00:00.5'::timestamp]", "timestamp without time zone[]", Some("2026-01-12 10:00:00.5")),
    ("bytea[]", "ARRAY['\\x000aff'::bytea]", "bytea[]", Some("0x000AFF")),
    ("inet[]", "ARRAY['192.168.0.1'::inet]", "inet[]", Some("192.168.0.1")),
    ("numeric[]", "ARRAY[1.50]", "numeric[]", Some("1.50")),
];

/// A text column of exactly the shown length, and values one past it, to see where the cut mark starts.
const PG_EDGES: &str = "SELECT repeat('x', 2000) AS at_limit, repeat('x', 2001) AS past_limit, repeat('x', 3000) AS long, \
    decode(repeat('ab', 70), 'hex') AS bytes, ARRAY[repeat('y', 3000)] AS long_array, 'c' || NULL AS nothing, \
    1 AS \"a\"\"b\", 'same' AS twin, 'name' AS twin, concat('x') AS \"Mixed Case\", 'y'::char(3) AS padded";

const MS_STORED: &[Stored] = &[
    ("bit", "1", "bit", Some("True")),
    ("tinyint", "255", "tinyint", Some("255")),
    ("int", "3", "int", Some("3")),
    ("bigint", "9000000000", "bigint", Some("9000000000")),
    ("decimal(10,2)", "-0.05", "decimal", Some("-0.05")),
    ("money", "1234.5", "money", Some("1234.5000")),
    ("float", "1.5", "float", Some("1.5")),
    ("date", "'2026-01-12'", "date", Some("2026-01-12")),
    ("datetime", "'2026-01-12T10:00:00.997'", "datetime", Some("2026-01-12 10:00:00.997")),
    ("datetime2", "'2026-01-12T10:00:00.1234567'", "datetime2", Some("2026-01-12 10:00:00.123")),
    ("time", "'13:45:30.5'", "time", Some("13:45:30.5000000")),
    ("datetimeoffset", "'2026-01-12 10:00:00 +05:30'", "datetimeoffset", Some("01/12/2026 10:00:00 +05:30")),
    (
        "uniqueidentifier",
        "'6F9619FF-8B86-D011-B42D-00C04FC964FF'",
        "uniqueidentifier",
        Some("6f9619ff-8b86-d011-b42d-00c04fc964ff"),
    ),
    ("char(6)", "'ab'", "char", Some("ab    ")),
    ("varchar(40)", "'ab  '", "varchar", Some("ab  ")),
    ("nvarchar(40)", "N'caf\u{e9}'", "nvarchar", Some("caf\u{e9}")),
    ("varchar(max)", "'max text'", "varchar", Some("max text")),
    ("nvarchar(max)", "N'max ntext'", "nvarchar", Some("max ntext")),
    ("text", "'old text'", "text", Some("old text")),
    ("ntext", "N'old ntext'", "ntext", Some("old ntext")),
    ("varbinary(max)", "0x000AFF", "varbinary", Some("0x000AFF")),
    ("image", "0x000AFF", "image", Some("0x000AFF")),
    ("sql_variant", "CAST(5 AS int)", "sql_variant", Some("5")),
    ("hierarchyid", "'/1/'", "udt", Some("0x58")),
    ("nvarchar(max)", "NULL", "nvarchar", None),
];

live!(m4_column_names_types_and_values_unchanged_by_the_wrapper, t, {
    in_database(&t, "dbsc_truth_m4_types", async |admin, reader| {
        let postgres = t.postgres();
        let cases = if postgres { PG_STORED } else { MS_STORED };
        let columns: Vec<String> = cases.iter().enumerate().map(|(n, case)| format!("c{n} {}", case.0)).collect();
        let values: Vec<&str> = cases.iter().map(|case| case.1).collect();
        let mut set_up = Vec::new();
        if postgres {
            set_up.extend([
                "CREATE TYPE mood AS ENUM ('happy', 'sad')".to_string(),
                "CREATE TYPE pair AS (n int, s text)".to_string(),
                "CREATE DOMAIN short_text AS text CHECK (length(VALUE) < 20)".to_string(),
            ]);
        }
        set_up.push(format!("CREATE TABLE kinds ({})", columns.join(", ")));
        set_up.push(format!("INSERT INTO kinds VALUES ({})", values.join(", ")));
        admin_batch(&admin, postgres, &set_up).await;
        grant_select(&admin, postgres, &reader.username, &["kinds"]).await;

        let result = t.run(&reader, "SELECT * FROM kinds", 500, 30).await.unwrap();
        let names: Vec<String> = (0..cases.len()).map(|n| format!("c{n}")).collect();
        let expected: Vec<_> = names.iter().zip(cases).map(|(name, case)| (name.as_str(), case.2, case.3)).collect();
        assert_eq!(shown(&result).len(), expected.len());
        for (found, wanted) in shown(&result).into_iter().zip(expected) {
            assert_eq!(found, wanted);
        }

        if postgres {
            let result = t.run(&reader, PG_EDGES, 500, 30).await.unwrap();
            let at_limit = "x".repeat(2000);
            let cut = at_limit.clone() + "...";
            let bytes = format!("0x{}", "AB".repeat(64));
            let array = "y".repeat(2000) + "...";
            assert_eq!(
                shown(&result),
                [
                    ("at_limit", "text", Some(at_limit.as_str())),
                    ("past_limit", "text", Some(cut.as_str())),
                    ("long", "text", Some(cut.as_str())),
                    ("bytes", "bytea", Some(bytes.as_str())),
                    ("long_array", "text[]", Some(array.as_str())),
                    ("nothing", "text", None),
                    ("a\"b", "integer", Some("1")),
                    ("twin", "text", Some("same")),
                    ("twin", "text", Some("name")),
                    ("Mixed Case", "text", Some("x")),
                    ("padded", "character", Some("y  ")),
                ]
            );
            // A value of an array that the server cut is marked, also when what is left joins to under 2,000 units.
            let items = "SELECT array_agg('a b'::text) AS many FROM generate_series(1, 380)";
            let many = t.run(&reader, items, 5, 30).await.unwrap().rows[0][0].clone().unwrap();
            assert!(many.starts_with("a b, a b") && many.ends_with("..."), "{many}");
        }
    })
    .await;
});

// What `SET TEXTSIZE 8192` cuts on this server, measured with the driver alone. The values are stored, 20,000 bytes
// or characters each: past the limit, and small.
#[tokio::test]
async fn m4_sql_server_textsize_types() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let Some(t) = target(DbKind::SqlServer).await else { return };
    in_database(&t, "dbsc_truth_m4_textsize", async |admin, _| {
        let table = "CREATE TABLE sizes (a varchar(max), b nvarchar(max), c text, d ntext, e varbinary(max), f image, \
                     g xml, h varchar(8000), i nvarchar(4000))";
        admin_batch(&admin, false, &[table.to_string()]).await;
        let text = "x".repeat(20_000);
        let insert = "INSERT INTO sizes VALUES (@P1, @P1, @P1, @P1, CAST(CAST(@P1 AS varchar(max)) AS varbinary(max)), \
                      CAST(CAST(@P1 AS varchar(max)) AS varbinary(max)), N'<a>' + @P1 + N'</a>', LEFT(@P1, 8000), \
                      LEFT(@P1, 4000))";
        admin_with_text(&admin, false, insert, &text).await;

        let mut db = ms_admin(&admin).await;
        db.simple_query("SET TEXTSIZE 8192").await.unwrap().into_results().await.unwrap();
        let row = db.simple_query("SELECT * FROM sizes").await.unwrap().into_row().await.unwrap().expect("a row");
        // Characters for text, bytes for binary.
        let lengths: Vec<(String, usize)> = row
            .cells()
            .map(|(column, value)| {
                let length = match value {
                    tiberius::ColumnData::String(v) => v.as_ref().map_or(0, |v| v.chars().count()),
                    tiberius::ColumnData::Binary(v) => v.as_ref().map_or(0, |v| v.len()),
                    tiberius::ColumnData::Xml(v) => v.as_ref().map_or(0, |v| v.as_ref().as_ref().chars().count()),
                    other => panic!("{other:?}"),
                };
                (column.name().to_string(), length)
            })
            .collect();
        println!("sql_server TEXTSIZE 8192 returns: {lengths:?}");
        let lengths: Vec<usize> = lengths.iter().map(|(_, length)| *length).collect();
        assert_eq!(lengths, [8192, 4096, 8192, 4096, 8192, 8192, 20_007, 8000, 4000]);

        // A two-unit character across the cut.
        admin_batch(&admin, false, &["CREATE TABLE pairs (v nvarchar(max))".to_string()]).await;
        for (lead, label) in [("a", "split"), ("", "whole")] {
            admin_batch(&admin, false, &["DELETE FROM pairs".to_string()]).await;
            admin_with_text(&admin, false, "INSERT INTO pairs VALUES (@P1)", &format!("{lead}{}", "\u{1F600}".repeat(3000)))
                .await;
            let mut db = ms_admin(&admin).await;
            db.simple_query("SET TEXTSIZE 8192").await.unwrap().into_results().await.unwrap();
            let read = match db.simple_query("SELECT v FROM pairs").await {
                Ok(stream) => stream.into_row().await.map(|_| ()),
                Err(error) => Err(error),
            };
            println!("sql_server TEXTSIZE pair {label}: {read:?}");
        }
        // Through the app: the run fails closed and says why. The whole value is not fetched to get round it.
        let reader = ConnectionSecret {
            username: "dbsc_truth_m4_textsize_user".into(),
            password: t.read_only.password.clone(),
            database: admin.database.clone(),
            ..t.read_only.clone()
        };
        admin_batch(&admin, false, &["DELETE FROM pairs".to_string()]).await;
        let value = format!("a{}", "\u{1F600}".repeat(3000));
        admin_with_text(&admin, false, "INSERT INTO pairs VALUES (@P1)", &value).await;
        grant_select(&admin, false, &reader.username, &["pairs"]).await;
        let error = t.run(&reader, "SELECT v FROM dbo.pairs", 5, 30).await.unwrap_err();
        assert!(error.message.starts_with("A long value in this result was cut inside one character"), "{error:?}");
        assert!(!error.retryable);
        admin_batch(&admin, false, &["CREATE TABLE utf (v varchar(max) COLLATE Latin1_General_100_CI_AS_SC_UTF8)".to_string()])
            .await;
        admin_with_text(&admin, false, "INSERT INTO utf VALUES (@P1)", &format!("a{}", "\u{20ac}".repeat(6000))).await;
        let mut db = ms_admin(&admin).await;
        db.simple_query("SET TEXTSIZE 8192").await.unwrap().into_results().await.unwrap();
        let read = match db.simple_query("SELECT v FROM utf").await {
            Ok(stream) => stream
                .into_row()
                .await
                .map(|row| row.and_then(|r| r.get::<&str, _>(0).map(|v| (v.chars().count(), v.chars().last())))),
            Err(error) => Err(error),
        };
        println!("sql_server TEXTSIZE utf8 varchar: {read:?}");
    })
    .await;
}

/// L-6: `SET TEXTSIZE` does not cut `xml`, so a result column of that type is not fetched at all.
#[tokio::test]
async fn r3204_l6_sql_server_xml_result_columns_are_refused() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let Some(t) = target(DbKind::SqlServer).await else { return };
    in_database(&t, "dbsc_truth_r3215_xml", async |admin, _| {
        admin_batch(&admin, false, &["CREATE TABLE notes (id int, g xml)".to_string()]).await;
        admin_batch(&admin, false, &["CREATE TABLE empty_notes (g xml)".to_string()]).await;
        let insert = "INSERT INTO notes VALUES (1, N'<a>' + @P1 + N'</a>')";
        admin_with_text(&admin, false, insert, &"x".repeat(20_000)).await;
        admin_batch(&admin, false, &["INSERT INTO notes VALUES (2, N'<a>short</a>')".to_string()]).await;
        let reader = ConnectionSecret {
            username: "dbsc_truth_r3215_xml_user".into(),
            password: t.read_only.password.clone(),
            database: admin.database.clone(),
            ..t.read_only.clone()
        };
        grant_select(&admin, false, &reader.username, &["notes", "empty_notes"]).await;

        for sql in ["SELECT g FROM dbo.notes", "SELECT id, g AS t FROM dbo.notes", "SELECT g FROM dbo.empty_notes"] {
            let error = t.run(&reader, sql, 5, 30).await.unwrap_err();
            assert_eq!(
                error.message,
                "A column of type xml is not sent. Leave it out, or cast it, for example CAST(col AS nvarchar(1000)); the \
                 database refuses a value longer than that.",
                "{sql}"
            );
            assert!(!error.retryable);
        }
        let cast = "SELECT CAST(g AS nvarchar(1000)) AS g FROM dbo.notes WHERE id = ";
        let result = t.run(&reader, &format!("{cast}2"), 5, 30).await.unwrap();
        assert_eq!(result.rows[0][0].as_deref(), Some("<a>short</a>"));
        // A longer one is an error of the server, not a cut value.
        let error = t.run(&reader, &format!("{cast}1"), 5, 30).await.unwrap_err();
        assert!(error.message.starts_with("The database returned error "), "{error:?}");
    })
    .await;
}
