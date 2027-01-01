//! SQL Server. It has no read-only transaction, so the walls are the account check, the guard, a lock timeout, a time
//! limit and always a rollback (PLAN.md D4).

use std::pin::pin;
use std::time::{Duration, Instant};

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use dbsc_core::{
    AllowedObjects, BoxFuture, ConnectionSecret, DbKind, GuardLimits, GuardResult, KnowledgeModel, PrivilegeReport, QueryColumn,
    QueryLimits, QueryResult, RunPlace, SafeSql, TargetDatabase, TargetDbError,
};
use futures_util::TryStreamExt;
use futures_util::future::{Either, select};
use tiberius::{AuthMethod, Client, ColumnData, ColumnType, Config, EncryptionLevel, FromSql, QueryItem, Row};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

use crate::schema::{self, ColumnRow};
use crate::{
    CANNOT_SHOW, COMMAND_TIMEOUT, END_TIMEOUT, TableColumns, format, in_own_task, is_stopped, keep_row, returned_error, safe,
    stopped_before_the_statement, too_slow, unchanged, unreachable_server,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Bytes, so 4,096 characters of `nvarchar(max)`: more than the 2,000 a cell shows.
const TEXTSIZE: u32 = 8192;

const SPLIT_CHARACTER: &str = "A long value in this result was cut inside one character (an emoji, for example), so the \
    result cannot be read. Ask without that column.";

type Server = Client<Compat<TcpStream>>;

pub struct SqlServerDatabase {
    limits: GuardLimits,
}

impl SqlServerDatabase {
    pub fn new(limits: GuardLimits) -> Self {
        Self { limits }
    }
}

impl TargetDatabase for SqlServerDatabase {
    fn kind(&self) -> DbKind {
        DbKind::SqlServer
    }

    fn check_read_only<'a>(&'a self, secret: &'a ConnectionSecret) -> BoxFuture<'a, Result<PrivilegeReport, TargetDbError>> {
        Box::pin(async move {
            let mut db = connect(secret).await?;
            let write_rights = write_rights(&mut db).await?;
            let collation = rows(&mut db, COLLATION_SQL).await?.first().map(|row| string(row, 0)).filter(|c| !c.is_empty());
            db.close().await.ok();
            Ok(PrivilegeReport {
                write_rights,
                row_functions: Vec::new(),
                case_sensitive: format::case_rule(collation.as_deref()),
            })
        })
    }

    fn introspect<'a>(&'a self, secret: &'a ConnectionSecret) -> BoxFuture<'a, Result<KnowledgeModel, TargetDbError>> {
        Box::pin(async move {
            let mut db = connect(secret).await?;
            let columns = rows(&mut db, COLUMNS_SQL)
                .await?
                .iter()
                .map(|row| ColumnRow {
                    schema: string(row, 0),
                    table: string(row, 1),
                    table_comment: string(row, 2),
                    column: string(row, 3),
                    data_type: string(row, 4),
                    column_comment: string(row, 5),
                    pk: matches!(row.try_get::<bool, _>(6), Ok(Some(true))),
                })
                .collect();
            let keys = rows(&mut db, FOREIGN_KEYS_SQL).await?.iter().map(|row| (string(row, 0), string(row, 1))).collect();
            db.close().await.ok();
            Ok(schema::build(DbKind::SqlServer, columns, keys))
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

/// One run, in its own task.
async fn statement(
    secret: ConnectionSecret,
    sql: SafeSql,
    limits: QueryLimits,
    mut stopped: oneshot::Receiver<()>,
) -> Result<QueryResult, TargetDbError> {
    let mut db = connect(&secret).await?;
    // The guard reads an unqualified name as dbo.name, so the account must resolve it the same way.
    let schema = rows(&mut db, DEFAULT_SCHEMA_SQL).await?;
    if schema.first().map(|row| string(row, 0)).as_deref() != Some("dbo") && secret.username != "sa" {
        return Err(safe("The read-only user's default schema must be dbo.", ""));
    }
    check_before_run(&mut db, &sql).await?;
    if is_stopped(&mut stopped) {
        return Err(stopped_before_the_statement());
    }
    run_and_roll_back(db, &sql, limits, stopped).await
}

async fn write_rights(db: &mut Server) -> Result<Vec<String>, TargetDbError> {
    Ok(rows(db, RIGHTS_SQL).await?.iter().map(|row| string(row, 0)).collect())
}

/// The walls of ADR 0004, on the query's own connection: the account check, then the columns of every table the
/// statement reads against the catalog. Nothing is cached.
async fn check_before_run(db: &mut Server, sql: &SafeSql) -> Result<(), TargetDbError> {
    let report = PrivilegeReport { write_rights: write_rights(db).await?, ..PrivilegeReport::default() };
    if let Some(reason) = report.refusal() {
        return Err(safe(reason, ""));
    }
    let mut found = TableColumns::new();
    for table in sql.tables() {
        let query = async {
            db.query(READABLE_COLUMNS_SQL, &[&table.schema.as_str(), &table.name.as_str()]).await?.into_first_result().await
        };
        let listed = tokio::time::timeout(COMMAND_TIMEOUT, query).await.map_err(|_| unreachable_server())?;
        let columns = listed.map_err(|e| failed(&e))?.iter().map(|row| (string(row, 0), string(row, 1))).collect();
        found.insert((table.schema.clone(), table.name.clone()), columns);
    }
    unchanged(sql.tables(), &found)
}

/// Runs the statement in a transaction of its own and always rolls back. It makes no check of its own. `stopped`
/// answers when nobody waits for the result any more.
pub(crate) async fn run_and_roll_back(
    mut db: Server,
    sql: &SafeSql,
    limits: QueryLimits,
    stopped: impl Future + Unpin,
) -> Result<QueryResult, TargetDbError> {
    let limit = Duration::from_secs(limits.timeout_seconds);
    let started = tokio::time::Instant::now();
    // The app's own timer is the statement's time limit: SQL Server has none for a session. `None`: the statement was
    // stopped or ran too long, and may still run.
    let outcome = {
        let run = pin!(run(&mut db, sql, limits));
        match tokio::time::timeout(limit, select(run, stopped)).await {
            Ok(Either::Left((done, _))) => Some(done),
            Ok(Either::Right(_)) | Err(_) => None,
        }
    };
    // Nothing of a refused result is read: dropping the connection ends the statement and rolls back.
    if let Some(Ok(None)) = outcome {
        return Err(safe(XML_RESULT, ""));
    }
    // A cut, stopped or timed-out statement is still running: tell the server to stop it. If anything here fails,
    // dropping the connection ends the statement and rolls back.
    let running = match &outcome {
        Some(Ok(result)) => result.as_ref().is_some_and(|result| result.truncated),
        Some(Err(_)) => false,
        None => true,
    };
    let ended = matches!(tokio::time::timeout(END_TIMEOUT, end(db, running)).await, Ok(Ok(())));
    if running && !ended {
        tracing::warn!("SQL Server did not confirm that a statement ended. It may still run.");
    }
    // The server did not confirm that a stopped statement ended: its place is held until the time limit, and longer.
    if outcome.is_none() && !ended {
        tokio::time::sleep_until(held_until(started, limit, tokio::time::Instant::now())).await;
    }
    match outcome {
        Some(Ok(Some(result))) => Ok(result),
        Some(Ok(None)) => Err(safe(XML_RESULT, "")),
        Some(Err(error)) => Err(query_failed(&error, limits.timeout_seconds)),
        // Also the answer of a stopped run, which nobody reads.
        None => Err(too_slow(limits.timeout_seconds, "-2")),
    }
}

/// How long a place is still held after the time limit when the server did not confirm a stop. Chosen, not measured.
const UNCONFIRMED_HOLD: Duration = Duration::from_secs(30);

/// Until when a stop that the server did not confirm keeps the place (ADR 0004, section 18).
fn held_until(started: tokio::time::Instant, limit: Duration, now: tokio::time::Instant) -> tokio::time::Instant {
    (started + limit).max(now) + UNCONFIRMED_HOLD
}

/// `SET TEXTSIZE` does not cut `xml`, so a result with such a column is not fetched (ADR 0004, M4).
/// The advice is a cast the guard allows: it refuses `nvarchar(max)`.
const XML_RESULT: &str = "A column of type xml is not sent. Leave it out, or cast it, for example CAST(col AS nvarchar(1000)); \
                          the database refuses a value longer than that.";

/// `None`: a column of the result is `xml`, seen before any row is read.
async fn run(db: &mut Server, sql: &SafeSql, limits: QueryLimits) -> tiberius::Result<Option<QueryResult>> {
    db.begin_transaction().await?;
    let lock = limits.timeout_seconds.saturating_mul(1000).min(i32::MAX as u64);
    // TEXTSIZE: the server sends at most this many bytes of a `max`, `text`, `ntext` or `image` value (ADR 0004, M4).
    // `xml` is not cut by it, so such a column is refused below.
    db.simple_query(format!("SET LOCK_TIMEOUT {lock}; SET TEXTSIZE {TEXTSIZE}")).await?.into_results().await?;

    let started = Instant::now();
    let mut stream = pin!(db.simple_query(sql.as_str()).await?);
    let described: Vec<(String, ColumnType)> =
        stream.columns().await?.unwrap_or_default().iter().map(|c| (c.name().to_string(), c.column_type())).collect();
    if described.iter().any(|(_, kind)| *kind == ColumnType::Xml) {
        return Ok(None);
    }
    let mut type_names: Vec<&str> = described.iter().map(|(_, kind)| type_name(*kind, None)).collect();
    let mut rows = Vec::new();
    let mut bytes = 0;
    let mut truncated = false;
    while let Some(item) = stream.try_next().await? {
        let QueryItem::Row(row) = item else { continue };
        if rows.len() == limits.max_rows {
            truncated = true;
            break;
        }
        if rows.is_empty() {
            type_names = row.cells().map(|(column, value)| type_name(column.column_type(), Some(value))).collect();
        }
        let cells = row.cells().map(|(column, value)| cell(column.column_type(), value)).collect();
        if !keep_row(&mut rows, &mut bytes, cells) {
            truncated = true;
            break;
        }
    }
    let columns = described
        .into_iter()
        .zip(type_names)
        .map(|((name, _), type_name)| QueryColumn { name, type_name: type_name.to_string() })
        .collect();
    Ok(Some(QueryResult { columns, rows, truncated, ms: started.elapsed().as_millis() as u64 }))
}

/// `Ok`: a statement that was still running has ended, because the server has acknowledged the attention signal.
async fn end(mut db: Server, running: bool) -> tiberius::Result<()> {
    // The driver stops reading at the end of the first message, and the server's acknowledgement of a statement that it
    // has not answered yet is in the next one. A second call reads that one (seen on the sample server).
    if running && db.cancel_query().await.is_err() {
        db.cancel_query().await?;
    }
    // Dropping the connection rolls back too.
    db.rollback_transaction().await.ok();
    db.close().await.ok();
    Ok(())
}

/// The name SQL Server gives the type, without length or precision, as the reference showed it. The value tells
/// `smalldatetime` from `datetime`; a CLR type's own name is not passed on by the driver.
fn type_name(kind: ColumnType, value: Option<&ColumnData<'_>>) -> &'static str {
    use ColumnType as T;
    match kind {
        T::Bit | T::Bitn => "bit",
        T::Int1 => "tinyint",
        T::Int2 => "smallint",
        T::Null | T::Int4 | T::Intn => "int",
        T::Int8 => "bigint",
        T::Float4 => "real",
        T::Float8 | T::Floatn => "float",
        T::Money => "money",
        T::Money4 => "smallmoney",
        T::Datetime4 => "smalldatetime",
        T::Datetimen if matches!(value, Some(ColumnData::SmallDateTime(_))) => "smalldatetime",
        T::Datetime | T::Datetimen => "datetime",
        T::Daten => "date",
        T::Timen => "time",
        T::Datetime2 => "datetime2",
        T::DatetimeOffsetn => "datetimeoffset",
        T::Guid => "uniqueidentifier",
        T::Decimaln => "decimal",
        T::Numericn => "numeric",
        T::BigVarBin => "varbinary",
        T::BigBinary => "binary",
        T::Image => "image",
        T::BigVarChar => "varchar",
        T::BigChar => "char",
        T::Text => "text",
        T::NVarchar => "nvarchar",
        T::NChar => "nchar",
        T::NText => "ntext",
        T::Xml => "xml",
        T::Udt => "udt",
        T::SSVariant => "sql_variant",
    }
}

fn cell(kind: ColumnType, value: &ColumnData<'static>) -> Option<String> {
    use ColumnData as D;
    let money = matches!(kind, ColumnType::Money | ColumnType::Money4);
    match value {
        D::U8(v) => v.map(|v| v.to_string()),
        D::I16(v) => v.map(|v| v.to_string()),
        D::I32(v) => v.map(|v| v.to_string()),
        D::I64(v) => v.map(|v| v.to_string()),
        D::F32(v) => v.map(format::float32),
        // The driver turns money into a float: exact to about 15 digits.
        D::F64(v) if money => v.map(|v| format!("{v:.4}")),
        D::F64(v) => v.map(format::float64),
        D::Bit(v) => v.map(|v| if v { "True" } else { "False" }.to_string()),
        D::String(v) => v.as_deref().map(format::cut),
        D::Guid(v) => v.map(|v| v.to_string()),
        D::Binary(v) => v.as_deref().map(format::hex),
        D::Numeric(v) => v.map(|v| format::decimal(v.value(), v.scale())),
        D::Xml(v) => v.as_deref().map(|v| format::cut(v.as_ref())),
        // Ticks of 1/300 s, rounded to milliseconds as .NET rounds them.
        D::DateTime(v) => v.map(|v| since_1900(i64::from(v.days()), (i64::from(v.seconds_fragments()) * 10 + 1) / 3)),
        D::SmallDateTime(v) => v.map(|v| since_1900(i64::from(v.days()), i64::from(v.seconds_fragments()) * 60_000)),
        D::Time(v) => v.and_then(|_| converted(value, format::time_span as fn(NaiveTime) -> String)),
        D::Date(v) => v.and_then(|_| converted(value, format::date as fn(NaiveDate) -> String)),
        D::DateTime2(v) => v.and_then(|_| converted(value, format::timestamp as fn(NaiveDateTime) -> String)),
        D::DateTimeOffset(v) => v.and_then(|_| converted(value, format::offset_timestamp as fn(DateTime<FixedOffset>) -> String)),
    }
}

fn since_1900(days: i64, millis: i64) -> String {
    let start = NaiveDate::from_ymd_opt(1900, 1, 1).and_then(|d| d.and_hms_opt(0, 0, 0));
    let moment =
        TimeDelta::try_days(days).zip(TimeDelta::try_milliseconds(millis)).and_then(|(d, m)| start?.checked_add_signed(d + m));
    moment.map_or_else(|| CANNOT_SHOW.into(), format::timestamp)
}

fn converted<'a, T: FromSql<'a>>(value: &'a ColumnData<'static>, show: fn(T) -> String) -> Option<String> {
    Some(match T::from_sql(value) {
        Ok(Some(v)) => show(v),
        _ => CANNOT_SHOW.into(),
    })
}

/// A string column; NULL reads as empty.
fn string(row: &Row, index: usize) -> String {
    row.try_get::<&str, _>(index).ok().flatten().unwrap_or_default().to_string()
}

async fn rows(db: &mut Server, sql: &'static str) -> Result<Vec<Row>, TargetDbError> {
    let query = async { db.simple_query(sql).await?.into_first_result().await };
    match tokio::time::timeout(COMMAND_TIMEOUT, query).await {
        Ok(result) => result.map_err(|e| failed(&e)),
        Err(_) => Err(unreachable_server()),
    }
}

pub(crate) async fn connect(secret: &ConnectionSecret) -> Result<Server, TargetDbError> {
    let attempt = async {
        match open(secret, &secret.host, secret.port).await {
            // Azure SQL may answer with another address to use.
            Err(tiberius::error::Error::Routing { host, port }) => open(secret, &host, port).await,
            other => other,
        }
    };
    match tokio::time::timeout(CONNECT_TIMEOUT, attempt).await {
        Ok(result) => result.map_err(|e| failed(&e)),
        Err(_) => Err(unreachable_server()),
    }
}

async fn open(secret: &ConnectionSecret, host: &str, port: u16) -> tiberius::Result<Server> {
    let mut config = Config::new();
    config.host(host);
    config.port(port);
    config.database(&secret.database);
    config.authentication(AuthMethod::sql_server(&secret.username, &secret.password));
    // Without TLS the sign-in is still encrypted; the data after it is not.
    config.encryption(if secret.use_tls { EncryptionLevel::Required } else { EncryptionLevel::Off });
    if secret.trust_cert {
        config.trust_cert();
    }
    let tcp = TcpStream::connect((host, port)).await?;
    tcp.set_nodelay(true)?;
    Client::connect(config, tcp.compat_write()).await
}

fn server_error(error: &tiberius::error::Error) -> Option<(u32, u8, &str)> {
    match error {
        tiberius::error::Error::Server(e) => Some((e.code(), e.class(), e.message())),
        _ => None,
    }
}

/// A problem while connecting, checking the account or reading the schema.
fn failed(error: &tiberius::error::Error) -> TargetDbError {
    match server_error(error) {
        Some((code @ (18456 | 4060), ..)) => {
            safe("The database refused the user name, password or database name.", code.to_string())
        }
        // The server answered; class 20 and up is a connection failure.
        Some((code, 11..=19, _)) => returned_error(&code.to_string()),
        _ => unreachable_server(),
    }
}

/// A problem while running a statement. 229, 230 and 262 (no permission) are not worth a retry.
fn query_failed(error: &tiberius::error::Error, seconds: u64) -> TargetDbError {
    // `TEXTSIZE` counts bytes, so it can cut a two-unit character in half, and the driver then refuses the answer.
    if matches!(error, tiberius::error::Error::Protocol(what) if what.contains("invalid UTF-16")) {
        return safe(SPLIT_CHARACTER, "");
    }
    match server_error(error) {
        Some((1222, ..)) => too_slow(seconds, "-2"),
        Some((code, class, message)) if class < 20 => TargetDbError {
            detail: Some(message.to_string()),
            retryable: !matches!(code, 229 | 230 | 262),
            ..returned_error(&code.to_string())
        },
        _ => unreachable_server(),
    }
}

// The reference's statements, verbatim.
const RIGHTS_SQL: &str = r#"
SELECT 'server role ' + r FROM (VALUES ('sysadmin'),('serveradmin'),('securityadmin'),('processadmin'),('setupadmin'),('bulkadmin'),('diskadmin'),('dbcreator')) v(r)
  WHERE IS_SRVROLEMEMBER(r) = 1
UNION ALL SELECT 'database role ' + r FROM (VALUES ('db_owner'),('db_datawriter'),('db_ddladmin'),('db_securityadmin'),('db_accessadmin')) v(r)
  WHERE IS_ROLEMEMBER(r) = 1
UNION ALL SELECT permission_name COLLATE DATABASE_DEFAULT + ' on server' FROM sys.fn_my_permissions(NULL, 'SERVER')
  WHERE permission_name LIKE 'ALTER%' OR permission_name LIKE 'CREATE%'
     OR permission_name IN ('CONTROL SERVER','ADMINISTER BULK OPERATIONS','IMPERSONATE ANY LOGIN','UNSAFE ASSEMBLY','SHUTDOWN')
UNION ALL SELECT permission_name COLLATE DATABASE_DEFAULT + ' on database' FROM sys.fn_my_permissions(NULL, 'DATABASE')
  WHERE permission_name LIKE 'ALTER%' OR permission_name LIKE 'CREATE%'
     OR permission_name IN ('INSERT','UPDATE','DELETE','EXECUTE','CONTROL','TAKE OWNERSHIP')
UNION ALL SELECT p + ' on schema ' + s.name COLLATE DATABASE_DEFAULT FROM sys.schemas s CROSS JOIN (VALUES ('INSERT'),('UPDATE'),('DELETE'),('ALTER'),('EXECUTE')) v(p)
  WHERE s.name NOT IN ('sys','INFORMATION_SCHEMA') AND HAS_PERMS_BY_NAME(QUOTENAME(s.name), 'SCHEMA', p) = 1
UNION ALL SELECT p + ' on ' + SCHEMA_NAME(o.schema_id) COLLATE DATABASE_DEFAULT + '.' + o.name COLLATE DATABASE_DEFAULT FROM sys.objects o
  CROSS JOIN (VALUES ('INSERT'),('UPDATE'),('DELETE'),('ALTER'),('EXECUTE')) v(p)
  WHERE o.is_ms_shipped = 0 AND o.type IN ('U','V','P','PC','FN','FS','SO')
    AND HAS_PERMS_BY_NAME(QUOTENAME(SCHEMA_NAME(o.schema_id)) + '.' + QUOTENAME(o.name), 'OBJECT', p) = 1
UNION ALL SELECT d.permission_name COLLATE DATABASE_DEFAULT + ' granted' FROM sys.database_permissions d JOIN sys.user_token t ON t.principal_id = d.grantee_principal_id
  WHERE d.state IN ('G','W') AND (d.class <> 1 OR d.major_id > 0)
    AND d.permission_name IN ('INSERT','UPDATE','DELETE','ALTER','EXECUTE','CONTROL','IMPERSONATE','TAKE OWNERSHIP')
"#;

/// A column's type as the catalog stores it. One text for introspection and the check before a run, which compares them.
macro_rules! column_type {
    () => {
        r#"ty.name + CASE
         WHEN ty.name IN ('char','varchar','binary','varbinary') THEN '(' + CASE c.max_length WHEN -1 THEN 'max' ELSE CAST(c.max_length AS varchar(10)) END + ')'
         WHEN ty.name IN ('nchar','nvarchar') THEN '(' + CASE c.max_length WHEN -1 THEN 'max' ELSE CAST(c.max_length / 2 AS varchar(10)) END + ')'
         WHEN ty.name IN ('decimal','numeric') THEN '(' + CAST(c.precision AS varchar(10)) + ',' + CAST(c.scale AS varchar(10)) + ')'
         ELSE '' END"#
    };
}

const COLUMNS_SQL: &str = concat!(
    r#"
SELECT s.name AS SchemaName, o.name AS TableName, COALESCE(CAST(te.value AS nvarchar(4000)), '') AS TableComment, c.name AS ColumnName,
       "#,
    column_type!(),
    r#" AS DataType,
       COALESCE(CAST(ce.value AS nvarchar(4000)), '') AS ColumnComment,
       CAST(CASE WHEN EXISTS (SELECT 1 FROM sys.indexes i JOIN sys.index_columns ic ON ic.object_id = i.object_id AND ic.index_id = i.index_id
             WHERE i.object_id = o.object_id AND i.is_primary_key = 1 AND ic.column_id = c.column_id) THEN 1 ELSE 0 END AS bit) AS IsPk
FROM sys.objects o
JOIN sys.schemas s ON s.schema_id = o.schema_id
JOIN sys.columns c ON c.object_id = o.object_id
JOIN sys.types ty ON ty.user_type_id = c.user_type_id
LEFT JOIN sys.extended_properties te ON te.class = 1 AND te.major_id = o.object_id AND te.minor_id = 0 AND te.name = 'MS_Description'
LEFT JOIN sys.extended_properties ce ON ce.class = 1 AND ce.major_id = o.object_id AND ce.minor_id = c.column_id AND ce.name = 'MS_Description'
WHERE o.type IN ('U','V') AND o.is_ms_shipped = 0
  AND HAS_PERMS_BY_NAME(QUOTENAME(s.name) + '.' + QUOTENAME(o.name), 'OBJECT', 'SELECT', QUOTENAME(c.name), 'COLUMN') = 1
ORDER BY s.name, o.name, c.column_id
"#
);

// The columns of one table as `COLUMNS_SQL` would list them now.
const READABLE_COLUMNS_SQL: &str = concat!(
    r#"
SELECT c.name, "#,
    column_type!(),
    r#"
FROM sys.objects o
JOIN sys.schemas s ON s.schema_id = o.schema_id
JOIN sys.columns c ON c.object_id = o.object_id
JOIN sys.types ty ON ty.user_type_id = c.user_type_id
WHERE s.name = @P1 AND o.name = @P2 AND o.type IN ('U','V') AND o.is_ms_shipped = 0
  AND HAS_PERMS_BY_NAME(QUOTENAME(s.name) + '.' + QUOTENAME(o.name), 'OBJECT', 'SELECT', QUOTENAME(c.name), 'COLUMN') = 1
ORDER BY c.column_id
"#
);

const FOREIGN_KEYS_SQL: &str = r#"
SELECT SCHEMA_NAME(f.schema_id) + '.' + f.name + '.' + fc.name AS FromColumn, SCHEMA_NAME(t.schema_id) + '.' + t.name + '.' + tc.name AS ToColumn
FROM sys.foreign_key_columns k
JOIN sys.objects f ON f.object_id = k.parent_object_id
JOIN sys.columns fc ON fc.object_id = k.parent_object_id AND fc.column_id = k.parent_column_id
JOIN sys.objects t ON t.object_id = k.referenced_object_id
JOIN sys.columns tc ON tc.object_id = k.referenced_object_id AND tc.column_id = k.referenced_column_id
ORDER BY 1, 2
"#;

const DEFAULT_SCHEMA_SQL: &str = "SELECT SCHEMA_NAME()";
const COLLATION_SQL: &str = "SELECT CAST(DATABASEPROPERTYEX(DB_NAME(), 'Collation') AS nvarchar(128))";

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::Instant;

    use super::held_until;

    /// K-6: 30 seconds more, counted from the time limit or from now, whichever is later.
    #[test]
    fn b4_k6_an_unconfirmed_stop_holds_the_place_longer() {
        let started = Instant::now();
        let after = |seconds| started + Duration::from_secs(seconds);
        let limit = Duration::from_secs(60);
        // Stopped by the caller before the time limit: from the limit.
        assert_eq!(held_until(started, limit, after(5)), after(90));
        // The time limit passed and the cancel took more time: from now.
        assert_eq!(held_until(started, limit, after(65)), after(95));
    }
}
