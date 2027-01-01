//! PostgreSQL. Walls around a statement: the server prepares it first (so it is one statement), a read-only
//! transaction, a statement timeout, `search_path` public and always a rollback.

use std::pin::pin;
use std::time::{Duration, Instant};

use dbsc_core::{
    AllowedObjects, BoxFuture, ConnectionSecret, DbKind, GuardLimits, GuardResult, KnowledgeModel, PrivilegeReport, QueryColumn,
    QueryLimits, QueryResult, RunPlace, SafeSql, TargetDatabase, TargetDbError,
};
use dbsc_guard::Cut;
use futures_util::TryStreamExt;
use futures_util::future::{Either, select};
use sqlx::postgres::types::Oid;
use sqlx::postgres::{PgConnectOptions, PgConnection, PgRow, PgSslMode};
use sqlx::{AssertSqlSafe, Column, ConnectOptions, Connection, Executor, Row, SqlSafeStr, Statement, ValueRef};
use tokio::sync::oneshot;

use crate::schema::{self, ColumnRow};
use crate::{
    CANNOT_SHOW, COMMAND_TIMEOUT, END_TIMEOUT, TableColumns, format, in_own_task, is_stopped, keep_row, returned_error, safe,
    stopped_before_the_statement, too_slow, unchanged, unreachable_server,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Between two cancels of a stopped statement.
const CANCEL_AGAIN: Duration = Duration::from_secs(2);

pub struct PostgresDatabase {
    limits: GuardLimits,
}

impl PostgresDatabase {
    pub fn new(limits: GuardLimits) -> Self {
        Self { limits }
    }
}

impl TargetDatabase for PostgresDatabase {
    fn kind(&self) -> DbKind {
        DbKind::Postgres
    }

    fn check_read_only<'a>(&'a self, secret: &'a ConnectionSecret) -> BoxFuture<'a, Result<PrivilegeReport, TargetDbError>> {
        Box::pin(async move {
            let mut db = connect(secret).await?;
            // Only the server's own names while checking: nothing in `public` can stand in for a catalog's.
            sqlx::raw_sql("SET search_path TO pg_catalog").execute(&mut db).await.map_err(|e| failed(&e))?;
            let report = account(&mut db).await?;
            db.close().await.ok();
            Ok(report)
        })
    }

    fn introspect<'a>(&'a self, secret: &'a ConnectionSecret) -> BoxFuture<'a, Result<KnowledgeModel, TargetDbError>> {
        Box::pin(async move {
            let mut db = connect(secret).await?;
            // The search_path of a run: `format_type` writes a type's schema by it, and a run compares the two texts.
            sqlx::raw_sql("SET search_path TO pg_catalog").execute(&mut db).await.map_err(|e| failed(&e))?;
            let columns = rows(&mut db, COLUMNS_SQL)
                .await?
                .iter()
                .map(|row| ColumnRow {
                    schema: text(row, 0),
                    table: text(row, 1),
                    table_comment: text(row, 2),
                    column: text(row, 3),
                    data_type: text(row, 4),
                    column_comment: text(row, 5),
                    pk: text(row, 6) == "t",
                })
                .collect();
            let keys = rows(&mut db, FOREIGN_KEYS_SQL).await?.iter().map(|row| (text(row, 0), text(row, 1))).collect();
            db.close().await.ok();
            Ok(schema::build(DbKind::Postgres, columns, keys))
        })
    }

    fn guard(&self, sql: &str, allowed: &AllowedObjects) -> GuardResult {
        dbsc_guard::check(self.kind(), sql, allowed, &self.limits)
    }

    fn execute<'a>(
        &'a self,
        secret: &'a ConnectionSecret,
        sql: &'a SafeSql,
        limits: QueryLimits,
        place: RunPlace,
    ) -> BoxFuture<'a, Result<QueryResult, TargetDbError>> {
        let (secret, sql) = (secret.clone(), sql.clone());
        Box::pin(in_own_task(place, move |stopped| statement(secret, sql, limits, stopped)))
    }
}

/// One run, in its own task. On `stopped` the statement is cancelled from a second connection, and this one is read
/// until the server has answered that the statement ended.
async fn statement(
    secret: ConnectionSecret,
    sql: SafeSql,
    limits: QueryLimits,
    mut stopped: oneshot::Receiver<()>,
) -> Result<QueryResult, TargetDbError> {
    let mut db = connect(&secret).await?;
    tokio::time::timeout(COMMAND_TIMEOUT, begin(&mut db)).await.map_err(|_| unreachable_server())??;
    check_before_run(&mut db, &sql).await?;
    let query = sqlx::query_scalar::<_, i32>("SELECT pg_catalog.pg_backend_pid()").fetch_one(&mut db);
    let pid = tokio::time::timeout(COMMAND_TIMEOUT, query).await.map_err(|_| unreachable_server())?.map_err(|e| failed(&e))?;
    if is_stopped(&mut stopped) {
        return Err(stopped_before_the_statement());
    }
    let run = pin!(run_and_roll_back(db, &sql, limits));
    match select(run, stopped).await {
        Either::Left((result, _)) => result,
        Either::Right((_, run)) => match select(run, pin!(cancel(&secret, pid))).await {
            Either::Left((result, _)) => result,
            Either::Right(((), run)) => run.await,
        },
    }
}

/// Cancels what backend `pid` runs, at most 3 times: one cancel can arrive between two statements. When none can be
/// sent (the account's `CONNECTION LIMIT`, for example), `statement_timeout` still ends the statement, and the log says
/// so.
async fn cancel(secret: &ConnectionSecret, pid: i32) {
    let mut sent = false;
    for attempt in 1..=3 {
        if let Ok(mut db) = connect(secret).await {
            let query = sqlx::query("SELECT pg_catalog.pg_cancel_backend($1)").bind(pid).execute(&mut db);
            sent |= matches!(tokio::time::timeout(COMMAND_TIMEOUT, query).await, Ok(Ok(_)));
            tokio::time::timeout(END_TIMEOUT, db.close()).await.ok();
        }
        // Before the last wait: the statement can end during it, and this is then dropped.
        if attempt == 3 && !sent {
            tracing::warn!("No cancel could be sent to PostgreSQL. The statement may run until its time limit.");
        }
        tokio::time::sleep(CANCEL_AGAIN).await;
    }
}

/// The account may use the database: what it can write, and which functions it could run without naming them.
async fn account(db: &mut PgConnection) -> Result<PrivilegeReport, TargetDbError> {
    let superuser = rows(db, SUPERUSER_SQL).await?;
    let (write_rights, row_functions) = if superuser.first().is_some_and(|row| text(row, 0) == "t") {
        (vec!["superuser".to_string()], Vec::new())
    } else {
        let rights = rows(db, RIGHTS_SQL).await?.iter().map(|row| text(row, 0)).collect();
        let mut functions = Vec::new();
        for query in [ROW_FUNCTIONS_SQL, OPERATOR_FUNCTIONS_SQL] {
            functions.extend(rows(db, query).await?.iter().map(|row| text(row, 0)));
        }
        (rights, functions)
    };
    Ok(PrivilegeReport { write_rights, row_functions, case_sensitive: None })
}

/// The read-only transaction every run is made in.
pub(crate) async fn begin(db: &mut PgConnection) -> Result<(), TargetDbError> {
    let timeout = COMMAND_TIMEOUT.as_millis();
    for setting in [
        "BEGIN".to_string(),
        "SET TRANSACTION READ ONLY".to_string(),
        format!("SET LOCAL statement_timeout = {timeout}"),
        "SET LOCAL search_path TO pg_catalog".to_string(),
    ] {
        sqlx::raw_sql(AssertSqlSafe(setting)).execute(&mut *db).await.map_err(|e| failed(&e))?;
    }
    Ok(())
}

/// The walls of ADR 0004, on the query's own connection and inside its read-only transaction: the account check, then
/// the columns of every table the statement reads against the catalog. Nothing is cached.
async fn check_before_run(db: &mut PgConnection, sql: &SafeSql) -> Result<(), TargetDbError> {
    if let Some(reason) = account(db).await?.refusal() {
        return Err(safe(reason, ""));
    }
    let schemas: Vec<&str> = sql.tables().iter().map(|t| t.schema.as_str()).collect();
    let names: Vec<&str> = sql.tables().iter().map(|t| t.name.as_str()).collect();
    let query = sqlx::query(READABLE_COLUMNS_SQL).bind(schemas).bind(names).fetch_all(db);
    let listed = tokio::time::timeout(COMMAND_TIMEOUT, query).await.map_err(|_| unreachable_server())?;
    let mut found = TableColumns::new();
    for row in listed.map_err(|e| failed(&e))? {
        let read = |i| row.try_get::<String, _>(i).map_err(|e| failed(&e));
        found.entry((read(0)?, read(1)?)).or_default().push((read(2)?, read(3)?));
    }
    unchanged(sql.tables(), &found)
}

/// Runs the statement in the transaction `begin` opened, and always rolls back. It makes no check of its own.
pub(crate) async fn run_and_roll_back(
    mut db: PgConnection,
    sql: &SafeSql,
    limits: QueryLimits,
) -> Result<QueryResult, TargetDbError> {
    // The server's statement_timeout ends the query; this is for a server that has stopped answering.
    let patience = Duration::from_secs(limits.timeout_seconds.saturating_add(5));
    let result = tokio::time::timeout(patience, run(&mut db, sql, limits))
        .await
        .map_err(|_| too_slow(limits.timeout_seconds, "57014"))?
        // Returning drops the connection, and the server rolls back.
        .map_err(|e| query_failed(&e, limits.timeout_seconds))?;
    let end = async {
        if result.truncated {
            // Rows are still on the way: closing the socket stops the query and rolls back.
            db.close_hard().await.ok();
        } else {
            sqlx::raw_sql("ROLLBACK").execute(&mut db).await.ok();
            db.close().await.ok();
        }
    };
    tokio::time::timeout(END_TIMEOUT, end).await.ok();
    Ok(result)
}

async fn run(db: &mut PgConnection, sql: &SafeSql, limits: QueryLimits) -> Result<QueryResult, sqlx::Error> {
    let timeout = limits.timeout_seconds.saturating_mul(1000);
    for setting in [format!("SET LOCAL statement_timeout = {timeout}"), "SET LOCAL search_path TO public".to_string()] {
        sqlx::raw_sql(AssertSqlSafe(setting)).execute(&mut *db).await?;
    }
    let started = Instant::now();
    let (shown, sql) = prepared(db, sql).await?;

    let mut rows = Vec::new();
    let mut bytes = 0;
    let mut truncated = false;
    // The text protocol: values arrive as PostgreSQL writes them.
    let mut stream = pin!(sqlx::raw_sql(AssertSqlSafe(sql.as_str().to_owned())).fetch(&mut *db));
    while let Some(row) = stream.try_next().await? {
        if rows.len() == limits.max_rows {
            truncated = true;
            break;
        }
        let cells = shown.iter().enumerate().map(|(i, column)| cell(&row, i, column.oid, column.element)).collect();
        if !keep_row(&mut rows, &mut bytes, cells) {
            truncated = true;
            break;
        }
    }
    let columns = shown.into_iter().map(|column| column.column).collect();
    Ok(QueryResult { columns, rows, truncated, ms: started.elapsed().as_millis() as u64 })
}

/// The statement's columns, and the statement that runs: itself, or inside the guard's wrapper that cuts its large
/// cells in the server (ADR 0004, M4).
async fn prepared(db: &mut PgConnection, sql: &SafeSql) -> Result<(Vec<ShownColumn>, SafeSql), sqlx::Error> {
    // Preparing makes the server refuse more than one statement, which the text protocol would accept.
    let statement = (&mut *db).prepare(AssertSqlSafe(sql.as_str().to_owned()).into_sql_str()).await?;
    let shown = column_types(db, statement.columns()).await?;
    let cuts: Vec<(&str, Cut)> = shown.iter().map(|column| (column.column.name.as_str(), column.cut)).collect();
    let run = dbsc_guard::cut_large_cells(sql, &cuts);
    Ok((shown, run))
}

/// What a run sends for `sql`, so that the server truth test can compare it on its own connection.
#[doc(hidden)]
pub async fn postgres_sql_to_run(db: &mut PgConnection, sql: &SafeSql) -> Result<SafeSql, sqlx::Error> {
    Ok(prepared(db, sql).await?.1)
}

struct ShownColumn {
    column: QueryColumn,
    oid: u32,
    /// The element type of an array, else 0.
    element: u32,
    cut: Cut,
}

/// Type names as PostgreSQL writes them. A column read from a table keeps its length or precision; a computed one has
/// none, because the driver does not pass it on.
async fn column_types(db: &mut PgConnection, columns: &[sqlx::postgres::PgColumn]) -> Result<Vec<ShownColumn>, sqlx::Error> {
    let oids: Vec<Oid> = columns.iter().map(|c| c.type_info().oid().unwrap_or(Oid(705))).collect();
    let tables: Vec<Oid> = columns.iter().map(|c| c.relation_id().unwrap_or(Oid(0))).collect();
    let attributes: Vec<i16> = columns.iter().map(|c| c.relation_attribute_no().unwrap_or(0)).collect();
    let types = sqlx::query(TYPES_SQL).bind(&oids).bind(tables).bind(attributes).fetch_all(db).await?;
    columns
        .iter()
        .zip(oids)
        .zip(types)
        .map(|((column, oid), row)| {
            Ok(ShownColumn {
                column: QueryColumn { name: column.name().to_string(), type_name: row.try_get(0)? },
                oid: oid.0,
                element: row.try_get::<Oid, _>(1)?.0,
                cut: match row.try_get::<i32, _>(2)? {
                    0 => Cut::No,
                    2 => Cut::Bytes,
                    _ => Cut::Text,
                },
            })
        })
        .collect()
}

fn cell(row: &PgRow, index: usize, oid: u32, element: u32) -> Option<String> {
    let Ok(value) = row.try_get_raw(index) else { return Some(CANNOT_SHOW.into()) };
    if value.is_null() {
        return None;
    }
    Some(value.as_str().map_or_else(|_| CANNOT_SHOW.into(), |text| format::postgres_cell(oid, element, text)))
}

/// A column of a text-protocol row; NULL reads as empty.
fn text(row: &PgRow, index: usize) -> String {
    row.try_get_raw(index).ok().filter(|v| !v.is_null()).and_then(|v| v.as_str().ok().map(str::to_owned)).unwrap_or_default()
}

async fn rows(db: &mut PgConnection, sql: &'static str) -> Result<Vec<PgRow>, TargetDbError> {
    match tokio::time::timeout(COMMAND_TIMEOUT, sqlx::raw_sql(sql).fetch_all(db)).await {
        Ok(result) => result.map_err(|e| failed(&e)),
        Err(_) => Err(unreachable_server()),
    }
}

pub(crate) async fn connect(secret: &ConnectionSecret) -> Result<PgConnection, TargetDbError> {
    let tls = match (secret.use_tls, secret.trust_cert) {
        (false, _) => PgSslMode::Disable,
        (true, true) => PgSslMode::Require,
        (true, false) => PgSslMode::VerifyFull,
    };
    let options = PgConnectOptions::new_without_pgpass()
        .host(&secret.host)
        .port(secret.port)
        .database(&secret.database)
        .username(&secret.username)
        .password(&secret.password)
        .ssl_mode(tls)
        .disable_statement_logging();
    // One limit for the sign-in and the settings: a run holds its place while it connects.
    let open = async {
        let mut db = options.connect().await.map_err(|e| failed(&e))?;
        // The driver asks for UTC, which would move `current_date`.
        sqlx::query("SELECT pg_catalog.set_config('TimeZone', $1, false)").bind(local_time_zone()).execute(&mut db).await.ok();
        sqlx::raw_sql("SET bytea_output = 'hex'").execute(&mut db).await.map_err(|e| failed(&e))?;
        // Stops a statement soon after its connection closed (the app is gone, or a result was cut). Some server
        // platforms cannot; the statement timeout still ends it there.
        sqlx::raw_sql("SET client_connection_check_interval = 1000").execute(&mut db).await.ok();
        Ok(db)
    };
    tokio::time::timeout(CONNECT_TIMEOUT, open).await.map_err(|_| unreachable_server())?
}

/// This computer's zone, by name where the system gives one, else as a fixed offset.
fn local_time_zone() -> String {
    let linked = std::fs::read_link("/etc/localtime").ok();
    let named = linked.as_ref().and_then(|path| path.to_str()?.split_once("zoneinfo/").map(|(_, name)| name.to_string()));
    std::env::var("TZ").ok().filter(|zone| !zone.is_empty()).or(named).unwrap_or_else(|| {
        let offset = chrono::Local::now().format("%:z").to_string();
        // POSIX form: the name in brackets, then the offset with its sign turned round.
        let turned = if let Some(rest) = offset.strip_prefix('+') { format!("-{rest}") } else { offset.replacen('-', "+", 1) };
        format!("<{offset}>{turned}")
    })
}

fn code_of(error: &sqlx::Error) -> Option<(String, String)> {
    let error = error.as_database_error()?;
    Some((error.code()?.into_owned(), error.message().to_string()))
}

/// A problem while connecting, checking the account or reading the schema.
fn failed(error: &sqlx::Error) -> TargetDbError {
    match code_of(error) {
        None => unreachable_server(),
        Some((code, _)) => match code.as_str() {
            "28P01" | "28000" => safe("The database refused the user name or password.", code),
            "3D000" => safe("That database does not exist.", code),
            _ => returned_error(&code),
        },
    }
}

/// A problem while running a statement. 42501 (no permission) and 25006 (write in a read-only transaction) are not
/// worth a retry: rewriting will not help.
fn query_failed(error: &sqlx::Error, seconds: u64) -> TargetDbError {
    match code_of(error) {
        None => unreachable_server(),
        Some((code, _)) if code == "57014" => too_slow(seconds, &code),
        Some((code, message)) => TargetDbError {
            detail: Some(message),
            retryable: !matches!(code.as_str(), "42501" | "25006"),
            ..returned_error(&code)
        },
    }
}

// The third column says what the server cuts (ADR 0004, M4): 0 nothing, 1 the text, 2 the bytes of a bytea. Nothing
// of a fixed length, and not `numeric`; not `inet` and `cidr` either, which are short and whose cast to text writes
// them differently; not `char(n)`, whose cast to text drops its spaces. A `char` without a length (bpchar with no
// modifier) is cut when it is a table's column; a computed one cannot be told from `char(n)` and is left alone.
const TYPES_SQL: &str = "
SELECT format_type(c.type_oid, CASE WHEN a.atttypid = c.type_oid THEN a.atttypmod END),
       CASE WHEN t.typcategory = 'A' THEN t.typelem ELSE 0::oid END,
       CASE WHEN t.typlen >= 0 OR c.type_oid IN (1700, 869, 650) THEN 0
            WHEN c.type_oid = 1042 THEN CASE WHEN a.atttypid = c.type_oid AND a.atttypmod < 0 THEN 1 ELSE 0 END
            WHEN c.type_oid = 17 THEN 2
            ELSE 1 END
FROM unnest($1::oid[], $2::oid[], $3::int2[]) WITH ORDINALITY AS c(type_oid, table_oid, attribute, n)
JOIN pg_type t ON t.oid = c.type_oid
LEFT JOIN pg_attribute a ON a.attrelid = c.table_oid AND a.attnum = c.attribute
ORDER BY c.n";

// The reference's statements, verbatim.
// Every role the account belongs to counts, because it can SET ROLE to it.
const SUPERUSER_SQL: &str = "SELECT rolsuper FROM pg_roles WHERE rolname = current_user";

const RIGHTS_SQL: &str = r#"
WITH me AS (SELECT oid, rolname, rolsuper, rolcreatedb, rolcreaterole, rolreplication, rolbypassrls
            FROM pg_roles WHERE pg_has_role(current_user, oid, 'MEMBER')),
ns AS (SELECT oid, nspname FROM pg_namespace WHERE nspname !~ '^pg_' AND nspname <> 'information_schema'),
rel AS (SELECT c.oid, c.relkind, c.relowner, ns.nspname || '.' || c.relname AS name FROM pg_class c JOIN ns ON ns.oid = c.relnamespace)
SELECT 'role ' || rolname || ' has elevated attributes' FROM me
  WHERE rolsuper OR rolcreatedb OR rolcreaterole OR rolreplication OR rolbypassrls
UNION ALL SELECT 'member of ' || rolname FROM me
  WHERE rolname IN ('pg_write_server_files', 'pg_read_server_files', 'pg_execute_server_program', 'pg_write_all_data', 'pg_signal_backend', 'pg_create_subscription')
UNION ALL SELECT 'CREATE on database' WHERE EXISTS (SELECT 1 FROM me WHERE has_database_privilege(me.oid, current_database(), 'CREATE'))
UNION ALL SELECT 'CREATE on schema ' || nspname FROM ns WHERE EXISTS (SELECT 1 FROM me WHERE has_schema_privilege(me.oid, ns.oid, 'CREATE'))
UNION ALL SELECT p || ' on ' || rel.name FROM rel CROSS JOIN unnest(ARRAY['INSERT','UPDATE','DELETE','TRUNCATE']) AS p
  WHERE rel.relkind IN ('r','p','v','m','f') AND EXISTS (SELECT 1 FROM me WHERE has_table_privilege(me.oid, rel.oid, p)
        OR (p IN ('INSERT','UPDATE') AND has_any_column_privilege(me.oid, rel.oid, p)))
UNION ALL SELECT 'UPDATE on sequence ' || rel.name FROM rel
  WHERE CASE WHEN rel.relkind = 'S' THEN EXISTS (SELECT 1 FROM me WHERE has_sequence_privilege(me.oid, rel.oid, 'UPDATE')) ELSE false END
UNION ALL SELECT 'owns ' || rel.name FROM rel WHERE EXISTS (SELECT 1 FROM me WHERE me.oid = rel.relowner)
LIMIT 50
"#;

// Functions in `public` that one argument can call and whose first parameter could take a row (ADR 0004): a
// composite, a domain over one, record, "any" or a polymorphic type; defaults cover the other parameters, and a lone
// VARIADIC parameter takes its element type.
const ROW_FUNCTIONS_SQL: &str = r#"
WITH RECURSIVE row_types(oid) AS (
    SELECT t.oid FROM pg_type t WHERE t.typtype = 'c' OR (t.typtype = 'p' AND (t.typname = 'record' OR t.typname LIKE 'any%'))
  UNION
    SELECT d.oid FROM pg_type d JOIN row_types r ON d.typbasetype = r.oid WHERE d.typtype = 'd'),
me AS (SELECT oid FROM pg_roles WHERE pg_has_role(current_user, oid, 'MEMBER'))
SELECT p.oid::regprocedure::text
FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
WHERE n.nspname = 'public' AND p.prokind <> 'p' AND p.pronargs >= 1 AND p.pronargs - p.pronargdefaults <= 1
  AND CASE WHEN p.pronargs = 1 AND p.provariadic <> 0 THEN p.provariadic ELSE p.proargtypes[0] END
      IN (SELECT oid FROM row_types)
  AND EXISTS (SELECT 1 FROM me WHERE has_function_privilege(me.oid, p.oid, 'EXECUTE'))
ORDER BY 1
LIMIT 50
"#;

// Functions that run without their name being written (re-check A, N-W1): behind an operator in `public`, which
// `search_path` public reaches, or behind a cast somebody made (oid 16384 on: after initdb, extensions too). Printed
// SQL can use both. Refused only when the function is SECURITY DEFINER and the account can execute it: a function with
// the caller's rights reads what the account may read, and refusing those would shut out common extensions.
const OPERATOR_FUNCTIONS_SQL: &str = r#"
WITH me AS (SELECT oid FROM pg_roles WHERE pg_has_role(current_user, oid, 'MEMBER')),
reached AS (
    SELECT o.oprcode::oid AS function, 'operator ' || o.oid::regoperator::text AS by_what
    FROM pg_operator o JOIN pg_namespace n ON n.oid = o.oprnamespace WHERE n.nspname = 'public'
  UNION ALL
    SELECT c.castfunc, 'cast from ' || format_type(c.castsource, NULL) || ' to ' || format_type(c.casttarget, NULL)
    FROM pg_cast c WHERE c.oid >= 16384)
SELECT r.function::regprocedure::text || ' behind the ' || r.by_what
FROM reached r JOIN pg_proc p ON p.oid = r.function
WHERE p.prosecdef AND EXISTS (SELECT 1 FROM me WHERE has_function_privilege(me.oid, p.oid, 'EXECUTE'))
ORDER BY 1
LIMIT 50
"#;

// The columns of the named tables as `COLUMNS_SQL` would list them now.
const READABLE_COLUMNS_SQL: &str = r#"
SELECT n.nspname::text, c.relname::text, a.attname::text, format_type(a.atttypid, a.atttypmod)
FROM unnest($1::text[], $2::text[]) AS read(schema_name, table_name)
JOIN pg_namespace n ON n.nspname = read.schema_name
JOIN pg_class c ON c.relnamespace = n.oid AND c.relname = read.table_name
JOIN pg_attribute a ON a.attrelid = c.oid
WHERE c.relkind IN ('r','p','v','m','f') AND NOT c.relispartition AND a.attnum > 0 AND NOT a.attisdropped
  AND has_schema_privilege(n.oid, 'USAGE') AND has_column_privilege(c.oid, a.attnum, 'SELECT')
ORDER BY 1, 2, a.attnum
"#;

const COLUMNS_SQL: &str = r#"
SELECT n.nspname::text AS SchemaName, c.relname::text AS TableName, COALESCE(obj_description(c.oid, 'pg_class'), '') AS TableComment,
       a.attname::text AS ColumnName, format_type(a.atttypid, a.atttypmod) AS DataType,
       COALESCE(col_description(c.oid, a.attnum), '') AS ColumnComment,
       EXISTS (SELECT 1 FROM pg_index i WHERE i.indrelid = c.oid AND i.indisprimary AND a.attnum = ANY(i.indkey)) AS IsPk
FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace JOIN pg_attribute a ON a.attrelid = c.oid
WHERE c.relkind IN ('r','p','v','m','f') AND NOT c.relispartition AND a.attnum > 0 AND NOT a.attisdropped
  AND n.nspname !~ '^pg_' AND n.nspname <> 'information_schema'
  AND has_schema_privilege(n.oid, 'USAGE') AND has_column_privilege(c.oid, a.attnum, 'SELECT')
ORDER BY 1, 2, a.attnum
"#;

const FOREIGN_KEYS_SQL: &str = r#"
SELECT fn.nspname || '.' || f.relname || '.' || fa.attname AS FromColumn, tn.nspname || '.' || t.relname || '.' || ta.attname AS ToColumn
FROM pg_constraint k CROSS JOIN LATERAL unnest(k.conkey, k.confkey) AS cols(f, t)
JOIN pg_class f ON f.oid = k.conrelid JOIN pg_namespace fn ON fn.oid = f.relnamespace
JOIN pg_class t ON t.oid = k.confrelid JOIN pg_namespace tn ON tn.oid = t.relnamespace
JOIN pg_attribute fa ON fa.attrelid = f.oid AND fa.attnum = cols.f
JOIN pg_attribute ta ON ta.attrelid = t.oid AND ta.attnum = cols.t
WHERE k.contype = 'f' ORDER BY 1, 2
"#;
