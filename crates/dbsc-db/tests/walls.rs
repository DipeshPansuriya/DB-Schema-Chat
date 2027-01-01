//! ADR 0004 (H1 c, M1): the walls a run has of its own, on the real databases. Every change of rights or of the schema
//! happens in a database `dbsc_truth_walls_*` that the test creates with the administrator and drops again; `shop` is
//! not touched. Needs `docker compose up -d` and the project `.env`; without them each test prints SKIPPED and passes.

use std::collections::HashMap;
use std::time::Duration;

use dbsc_core::{
    AllowedObjects, ConnectionSecret, DbKind, GuardLimits, QueryLimits, QueryResult, SCHEMA_CHANGED, SafeSql, TargetDatabase,
    TargetDbError,
};
use dbsc_db::{PostgresDatabase, SqlServerDatabase};
use futures_util::FutureExt;
use sqlx::Connection;
use tokio_util::compat::TokioAsyncWriteCompatExt;

/// The sample servers are small and shared: one test at a time.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn env(name: &str) -> Option<String> {
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.env")).ok()?;
    file.lines()
        .filter_map(|line| line.trim().split_once('='))
        .find(|(key, _)| key.trim() == name)
        .map(|(_, value)| value.trim().trim_matches(['"', '\'']).to_string())
        .filter(|value| !value.is_empty())
}

/// A scratch database that `dbsc_ro` may only read, the administrator's and the reader's way into it.
struct Scratch {
    kind: DbKind,
    database: Box<dyn TargetDatabase>,
    admin: ConnectionSecret,
    reader: ConnectionSecret,
}

impl Scratch {
    fn postgres(&self) -> bool {
        self.kind == DbKind::Postgres
    }

    async fn admin(&self, statements: &[&str]) {
        batch(&self.admin, self.postgres(), statements).await;
    }

    /// The statement as the guard prints it for what introspection reads now: the workspace's catalog.
    async fn read_schema_and_guard(&self, sql: &str) -> SafeSql {
        let allowed = self.read_schema().await;
        self.database.guard(sql, &allowed).expect(sql)
    }

    async fn read_schema(&self) -> AllowedObjects {
        let report = self.database.check_read_only(&self.reader).await.expect("account check");
        let model = self.database.introspect(&self.reader).await.expect("introspection");
        let mut columns = HashMap::new();
        let mut types = HashMap::new();
        for table in &model.tables {
            let name = format!("{}.{}", table.schema, table.name);
            columns.insert(name.clone(), table.columns.iter().map(|c| c.name.clone()).collect());
            types.insert(name, table.columns.iter().map(|c| (c.name.clone(), c.type_name.clone())).collect());
        }
        AllowedObjects {
            tables: columns.keys().cloned().collect(),
            catalog: columns.clone(),
            columns: Some(columns),
            types,
            case_sensitive: report.case_sensitive,
        }
    }

    async fn run(&self, sql: &SafeSql) -> Result<QueryResult, TargetDbError> {
        self.database.execute(&self.reader, sql, QueryLimits { max_rows: 10, timeout_seconds: 30 }, Box::new(())).await
    }
}

/// Set-up statements of the administrator. An error names the statement by number only.
async fn batch(admin: &ConnectionSecret, postgres: bool, statements: &[&str]) {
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
            let done = sqlx::raw_sql(sqlx::AssertSqlSafe((*sql).to_string())).execute(&mut db).await;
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
            let done = match db.simple_query((*sql).to_string()).await {
                Ok(stream) => stream.into_results().await.map(drop),
                Err(error) => Err(error),
            };
            assert!(done.is_ok(), "admin statement {n} failed: {}", done.err().unwrap());
        }
    }
}

/// Runs `test` in a new database `dbsc_truth_walls_<name>` holding `cust_mst`, and drops it again.
async fn in_scratch<F>(kind: DbKind, name: &str, table: &str, test: F)
where
    F: AsyncFnOnce(&Scratch),
{
    let postgres = kind == DbKind::Postgres;
    let port = if postgres { 55432 } else { 51433 };
    let reachable = matches!(
        tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(("127.0.0.1", port))).await,
        Ok(Ok(_))
    );
    let admin_name = if postgres { "DEMO_PG_PASSWORD" } else { "DEMO_MSSQL_SA_PASSWORD" };
    let (true, Some(password), Some(admin_password)) = (reachable, env("DEMO_RO_PASSWORD"), env(admin_name)) else {
        eprintln!("SKIPPED: the {} sample database on 127.0.0.1:{port} is down, or its passwords are not in .env", kind.id());
        return;
    };
    let database = format!("dbsc_truth_walls_{name}");
    let server = ConnectionSecret {
        host: "127.0.0.1".into(),
        port,
        database: if postgres { "postgres" } else { "master" }.into(),
        username: if postgres { "postgres" } else { "sa" }.into(),
        password: admin_password,
        use_tls: !postgres,
        trust_cert: !postgres,
    };
    let scratch = Scratch {
        kind,
        database: if postgres {
            Box::new(PostgresDatabase::new(GuardLimits::default()))
        } else {
            Box::new(SqlServerDatabase::new(GuardLimits::default()))
        },
        admin: ConnectionSecret { database: database.clone(), ..server.clone() },
        reader: ConnectionSecret { database: database.clone(), username: "dbsc_ro".into(), password, ..server.clone() },
    };
    let drop = if postgres {
        format!("DROP DATABASE IF EXISTS {database} WITH (FORCE)")
    } else {
        format!(
            "IF DB_ID('{database}') IS NOT NULL BEGIN ALTER DATABASE {database} SET SINGLE_USER WITH ROLLBACK IMMEDIATE; \
             DROP DATABASE {database} END"
        )
    };
    batch(&server, postgres, &[&drop, &format!("CREATE DATABASE {database}")]).await;
    let outcome = std::panic::AssertUnwindSafe(async {
        let grant = if postgres {
            "GRANT SELECT ON ALL TABLES IN SCHEMA public TO dbsc_ro"
        } else {
            "CREATE USER dbsc_ro FOR LOGIN dbsc_ro; GRANT SELECT ON SCHEMA::dbo TO dbsc_ro"
        };
        scratch.admin(&[table, grant]).await;
        test(&scratch).await;
    })
    .catch_unwind()
    .await;
    batch(&server, postgres, &[&drop]).await;
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

/// A column the catalog has and the database no longer has turns `c.row_to_json` into a call of `row_to_json(c)`.
#[tokio::test]
async fn h1_dropped_column_fails_the_run() {
    let _turn = ONE_AT_A_TIME.lock().await;
    for kind in [DbKind::Postgres, DbKind::SqlServer] {
        let table = "CREATE TABLE cust_mst (c_id int, c_nm varchar(60), row_to_json int)";
        in_scratch(kind, "dropped", table, async |s| {
            s.admin(&["INSERT INTO cust_mst VALUES (1, 'a', 2)"]).await;
            let safe = s.read_schema_and_guard("SELECT c.row_to_json FROM cust_mst c").await;
            assert_eq!(s.run(&safe).await.expect("unchanged").rows, [[Some("2".to_string())]]);

            // Another table changes: what the statement reads did not.
            s.admin(&["CREATE TABLE other (x int)"]).await;
            assert!(s.run(&safe).await.is_ok());

            s.admin(&["ALTER TABLE cust_mst DROP COLUMN row_to_json"]).await;
            let error = s.run(&safe).await.expect_err("the column is gone");
            assert_eq!((error.message.as_str(), error.retryable), (SCHEMA_CHANGED, false));

            let safe = s.read_schema_and_guard("SELECT c_id FROM cust_mst").await;
            assert!(s.run(&safe).await.is_ok(), "read again, it runs");
            s.admin(&["ALTER TABLE cust_mst ADD added int"]).await;
            assert_eq!(s.run(&safe).await.expect_err("a new column").message, SCHEMA_CHANGED);

            s.admin(&["DROP TABLE cust_mst"]).await;
            assert_eq!(s.run(&safe).await.expect_err("the table is gone").message, SCHEMA_CHANGED);
        })
        .await;
    }
}

/// The guard leaves a cast to `numeric` unsized only over a column the catalog calls a number (finding C-2), so a column
/// whose type changed after the schema was read must stop the run. `other_mst` has, on PostgreSQL, a type of the
/// database's own: its text must be the same at introspection and before a run, or an unchanged table would be refused.
#[tokio::test]
async fn r3192_changed_column_type_fails_the_run() {
    let _turn = ONE_AT_A_TIME.lock().await;
    for kind in [DbKind::Postgres, DbKind::SqlServer] {
        let table = "CREATE TABLE cust_mst (c_id int, c_ref int, c_nm varchar(60))";
        in_scratch(kind, "types", table, async |s| {
            s.admin(&["INSERT INTO cust_mst VALUES (1, 2, 'a')"]).await;
            if s.postgres() {
                s.admin(&[
                    "CREATE TYPE mood AS ENUM ('ok')",
                    "CREATE DOMAIN code AS text",
                    "CREATE TABLE other_mst (o_id int, o_mood mood, o_codes code[])",
                    "GRANT SELECT ON other_mst TO dbsc_ro",
                ])
                .await;
            } else {
                s.admin(&["CREATE TABLE other_mst (o_id int, o_nm nvarchar(max), o_amt decimal(12,3))"]).await;
            }
            let safe = s.read_schema_and_guard("SELECT CAST(c_ref AS numeric) FROM cust_mst").await;
            let other = s.read_schema_and_guard("SELECT o_id FROM other_mst").await;
            assert!(s.run(&safe).await.is_ok(), "unchanged");
            s.run(&other).await.expect("unchanged, with types of its own");

            // A catalog from a data folder without types counts as a change.
            let mut untyped = s.read_schema().await;
            untyped.types.clear();
            let untyped = s.database.guard("SELECT c_id FROM cust_mst", &untyped).expect("guard");
            assert_eq!(s.run(&untyped).await.expect_err("no types").message, SCHEMA_CHANGED);

            // Same names, another type.
            let text = if s.postgres() { "text" } else { "varchar(60)" };
            let column = if s.postgres() { "c_ref TYPE" } else { "c_ref" };
            s.admin(&[&format!("ALTER TABLE cust_mst ALTER COLUMN {column} {text}")]).await;
            let error = s.run(&safe).await.expect_err("the column is no longer a number");
            assert_eq!((error.message.as_str(), error.retryable), (SCHEMA_CHANGED, false));
            assert!(s.run(&other).await.is_ok(), "another table did not change");

            let safe = s.read_schema_and_guard("SELECT c_ref FROM cust_mst").await;
            assert!(s.run(&safe).await.is_ok(), "read again, it runs");
            // Only the length changes: the type text differs.
            let column = if s.postgres() { "c_nm TYPE" } else { "c_nm" };
            s.admin(&[&format!("ALTER TABLE cust_mst ALTER COLUMN {column} varchar(80)")]).await;
            assert_eq!(s.run(&safe).await.expect_err("a longer column").message, SCHEMA_CHANGED);
        })
        .await;
    }
}

#[tokio::test]
async fn h1_row_function_in_public_is_refused() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let table = "CREATE TABLE cust_mst (c_id int, c_nm varchar(60))";
    in_scratch(DbKind::Postgres, "functions", table, async |s| {
        let safe = s.read_schema_and_guard("SELECT c_id FROM cust_mst").await;
        let body = "LANGUAGE sql AS 'SELECT 1'";
        // None of these can be called as `row.name`.
        s.admin(&[
            &format!("CREATE FUNCTION public.ok_int(int) RETURNS int {body}"),
            &format!("CREATE FUNCTION public.ok_two(public.cust_mst, int) RETURNS int {body}"),
            &format!("CREATE FUNCTION public.ok_none() RETURNS int {body}"),
            &format!("CREATE FUNCTION public.ok_revoked(public.cust_mst) RETURNS int {body}"),
            "REVOKE EXECUTE ON FUNCTION public.ok_revoked(public.cust_mst) FROM PUBLIC",
        ])
        .await;
        let report = s.database.check_read_only(&s.reader).await.unwrap();
        assert_eq!(report.row_functions, Vec::<String>::new());
        assert!(s.run(&safe).await.is_ok());

        s.admin(&[
            &format!("CREATE FUNCTION public.f_table(public.cust_mst) RETURNS int {body}"),
            "CREATE FUNCTION public.f_record(record) RETURNS int LANGUAGE plpgsql AS 'BEGIN RETURN 1; END'",
            "CREATE FUNCTION public.f_element(anyelement) RETURNS int LANGUAGE plpgsql AS 'BEGIN RETURN 1; END'",
            "CREATE FUNCTION public.f_any(\"any\") RETURNS regtype LANGUAGE internal AS 'pg_typeof'",
            &format!("CREATE FUNCTION public.f_default(public.cust_mst, int DEFAULT 1) RETURNS int {body}"),
            "CREATE DOMAIN public.cust_domain AS public.cust_mst",
            &format!("CREATE FUNCTION public.f_domain(public.cust_domain) RETURNS int {body}"),
            &format!("CREATE FUNCTION public.f_variadic(VARIADIC public.cust_mst[]) RETURNS int {body}"),
        ])
        .await;
        let expected = [
            "public.f_any(\"any\")",
            "public.f_default(public.cust_mst,integer)",
            "public.f_domain(public.cust_domain)",
            "public.f_element(anyelement)",
            "public.f_record(record)",
            "public.f_table(public.cust_mst)",
            "public.f_variadic(public.cust_mst[])",
        ];
        let report = s.database.check_read_only(&s.reader).await.unwrap();
        assert_eq!(report.row_functions, expected);
        assert_eq!(report.write_rights, Vec::<String>::new());

        let error = s.run(&safe).await.expect_err("the account can call them");
        assert!(!error.retryable);
        for part in expected.iter().copied().chain(["Revoke EXECUTE", "also from PUBLIC"]) {
            assert!(error.message.contains(part), "{part}: {}", error.message);
        }

        // Doing what the message says lets the account in again.
        let revoke: Vec<_> = expected.iter().map(|f| format!("REVOKE EXECUTE ON FUNCTION {f} FROM PUBLIC, dbsc_ro")).collect();
        s.admin(&revoke.iter().map(String::as_str).collect::<Vec<_>>()).await;
        assert!(s.run(&safe).await.is_ok());
    })
    .await;
}

/// Re-check A, N-W1: an operator or a cast calls its function without the function's name, so an account that can run a
/// SECURITY DEFINER one is refused too. The operator and the function of the report.
#[tokio::test]
async fn r3172_nw1_security_definer_operator_or_cast_is_refused() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let table = "CREATE TABLE cust_mst (c_id int, c_nm varchar(60))";
    in_scratch(DbKind::Postgres, "operators", table, async |s| {
        let safe = s.read_schema_and_guard("SELECT c_id FROM cust_mst").await;
        let definer = "LANGUAGE sql SECURITY DEFINER AS";
        s.admin(&[
            "CREATE TABLE secret (v text)",
            "REVOKE ALL ON secret FROM dbsc_ro",
            &format!(
                "CREATE FUNCTION public.reveal(public.cust_mst, int) RETURNS text {definer} 'SELECT v FROM public.secret LIMIT 1'"
            ),
            "CREATE OPERATOR public.+ (LEFTARG = public.cust_mst, RIGHTARG = int, FUNCTION = public.reveal)",
            // The function of the cast is not in `public`.
            "CREATE SCHEMA other",
            &format!("CREATE FUNCTION other.as_date(int) RETURNS date {definer} 'SELECT current_date'"),
            "CREATE CAST (int AS date) WITH FUNCTION other.as_date(int) AS IMPLICIT",
            // Revoked from everyone: no reason to refuse.
            &format!("CREATE FUNCTION public.kept(int, int) RETURNS int {definer} 'SELECT 1'"),
            "REVOKE EXECUTE ON FUNCTION public.kept(int, int) FROM PUBLIC",
            "CREATE OPERATOR public.|-| (LEFTARG = int, RIGHTARG = int, FUNCTION = public.kept)",
        ])
        .await;
        let report = s.database.check_read_only(&s.reader).await.unwrap();
        let expected = [
            "other.as_date(integer) behind the cast from integer to date",
            "public.reveal(public.cust_mst,integer) behind the operator public.+(public.cust_mst,integer)",
        ];
        assert_eq!(report.row_functions, expected);
        assert_eq!(report.write_rights, Vec::<String>::new());

        let error = s.run(&safe).await.expect_err("the account can reach them");
        assert!(!error.retryable);
        for part in expected.iter().copied().chain(["operator or a cast", "Revoke EXECUTE", "from PUBLIC"]) {
            assert!(error.message.contains(part), "{part}: {}", error.message);
        }
        assert!(!error.message.contains("whole row"), "{}", error.message);

        let revoke = ["other.as_date(int)", "public.reveal(public.cust_mst, int)"]
            .map(|f| format!("REVOKE EXECUTE ON FUNCTION {f} FROM PUBLIC, dbsc_ro"));
        s.admin(&revoke.iter().map(String::as_str).collect::<Vec<_>>()).await;
        assert!(s.run(&safe).await.is_ok());
    })
    .await;
}

/// An operator or cast function with the caller's rights reads only what the account may read: not refused, so that an
/// extension in `public` does not shut the database out.
#[tokio::test]
async fn r3172_nw1_caller_rights_operator_or_cast_is_allowed() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let table = "CREATE TABLE cust_mst (c_id int, c_nm varchar(60))";
    in_scratch(DbKind::Postgres, "invoker", table, async |s| {
        s.admin(&[
            "CREATE FUNCTION public.glue(int, text) RETURNS text LANGUAGE sql AS 'SELECT $2'",
            "CREATE OPERATOR public.|+| (LEFTARG = int, RIGHTARG = text, FUNCTION = public.glue)",
            "CREATE FUNCTION public.as_date(int) RETURNS date LANGUAGE sql AS 'SELECT current_date'",
            "CREATE CAST (int AS date) WITH FUNCTION public.as_date(int) AS IMPLICIT",
            "INSERT INTO cust_mst VALUES (1, 'a')",
        ])
        .await;
        let report = s.database.check_read_only(&s.reader).await.unwrap();
        assert_eq!(report.row_functions, Vec::<String>::new());
        assert_eq!(report.refusal(), None);
        let safe = s.read_schema_and_guard("SELECT c_id FROM cust_mst").await;
        assert_eq!(s.run(&safe).await.expect("runs").rows, [[Some("1".to_string())]]);
    })
    .await;
}

/// A series gives a value, not a row: the server reads its bare name as the number.
#[tokio::test]
async fn r3172_c1_a_series_name_is_its_value() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let table = "CREATE TABLE cust_mst (c_id int)";
    in_scratch(DbKind::Postgres, "series", table, async |s| {
        let safe = s
            .read_schema_and_guard(
                "SELECT CAST(g AS text) AS a, CAST(n AS text) AS b FROM generate_series(1, 2) g, generate_series(1, 1) AS t(n)",
            )
            .await;
        let rows = s.run(&safe).await.expect("runs").rows;
        assert_eq!(rows, [["1", "1"], ["2", "1"]].map(|row| row.map(|v| Some(v.to_string())).to_vec()));
    })
    .await;
}

#[tokio::test]
async fn m1_write_grant_after_connect_is_refused() {
    let _turn = ONE_AT_A_TIME.lock().await;
    for kind in [DbKind::Postgres, DbKind::SqlServer] {
        let table = "CREATE TABLE cust_mst (c_id int, c_nm varchar(60))";
        in_scratch(kind, "grant", table, async |s| {
            let safe = s.read_schema_and_guard("SELECT c_id FROM cust_mst").await;
            assert!(s.run(&safe).await.is_ok());

            s.admin(&["GRANT INSERT ON cust_mst TO dbsc_ro"]).await;

            let error = s.run(&safe).await.expect_err("rights were added after the connection was saved");
            assert!(error.message.contains("can change data") && error.message.contains("INSERT"), "{}", error.message);
            assert!(!error.retryable);
        })
        .await;
    }
}
