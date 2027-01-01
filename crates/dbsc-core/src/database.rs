//! A target database, as the rest of the app sees it.

use std::any::Any;
use std::collections::HashMap;
use std::fmt;

use crate::{BoxFuture, KnowledgeModel};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DbKind {
    Postgres,
    SqlServer,
}

impl DbKind {
    /// The form kept in the store and used by the API.
    pub fn id(self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::SqlServer => "sqlserver",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        [Self::Postgres, Self::SqlServer].into_iter().find(|kind| kind.id() == id)
    }

    pub fn prompt_rules(self) -> &'static str {
        match self {
            Self::Postgres => {
                "Write dates as DATE '2024-01-31'; add time with + INTERVAL '1 day'. Use date_trunc and ILIKE; LIMIT for a row limit. Cast text to a number as numeric(12,2). No string_agg, array_agg, arrays or JSON operators."
            }
            Self::SqlServer => {
                "Use [brackets] if needed, TOP (n) for a row limit (there is no LIMIT), DATEFROMPARTS and DATEADD. Write dates as '2024-01-31'. Write text that is not English as N'...'. Cast text to a number as decimal(12,2)."
            }
        }
    }
}

/// How to reach a target database. Deliberately not `Serialize`, and never prints the password.
#[derive(Clone)]
pub struct ConnectionSecret {
    pub host: String,
    pub port: u16,
    pub database: String,
    pub username: String,
    pub password: String,
    pub use_tls: bool,
    pub trust_cert: bool,
}

impl fmt::Display for ConnectionSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}/{}", self.host, self.port, self.database)
    }
}

impl fmt::Debug for ConnectionSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// The result of the account check.
#[derive(Debug, Clone, Default)]
pub struct PrivilegeReport {
    pub write_rights: Vec<String>,
    /// PostgreSQL only: functions in `public` that the account can execute and that take a whole row as their one
    /// argument. `x.name` calls such a function when `x` has no column `name` (ADR 0004). Also SECURITY DEFINER
    /// functions behind an operator or cast, each written "function behind the operator or cast".
    pub row_functions: Vec<String>,
    /// SQL Server only: the connected database's name rule; `None` when unknown.
    pub case_sensitive: Option<bool>,
}

impl PrivilegeReport {
    pub fn read_only(&self) -> bool {
        let Self { write_rights, row_functions, case_sensitive: _ } = self;
        write_rights.is_empty() && row_functions.is_empty()
    }

    /// Why the account may not be used, in words for the user; `None` when it may.
    pub fn refusal(&self) -> Option<String> {
        if !self.write_rights.is_empty() {
            let rights = self.write_rights.join(", ");
            return Some(format!("This account can change data. Connect with a read-only account. Rights: {rights}"));
        }
        let (behind, whole_row): (Vec<&str>, Vec<&str>) =
            self.row_functions.iter().map(String::as_str).partition(|f| f.contains(" behind the "));
        let mut reasons = Vec::new();
        if !whole_row.is_empty() {
            reasons.push(format!(
                "This account can run functions that take a whole row: {}. Revoke EXECUTE on them from this account, \
                 also from PUBLIC.",
                whole_row.join(", ")
            ));
        }
        if !behind.is_empty() {
            reasons.push(format!(
                "This account can run functions that an operator or a cast calls with their owner's rights (SECURITY \
                 DEFINER): {}. Revoke EXECUTE on them from this account and from PUBLIC, or ask the database owner.",
                behind.join(", ")
            ));
        }
        (!reasons.is_empty()).then(|| reasons.join(" "))
    }
}

/// What a query may read. Tables are "schema.table"; `columns` gives each table's real column names.
/// `case_sensitive` is the connected SQL Server database's name rule; `None` means unknown, and SQL Server SQL is
/// then refused.
#[derive(Debug, Clone, Default)]
pub struct AllowedObjects {
    pub tables: Vec<String>,
    pub columns: Option<HashMap<String, Vec<String>>>,
    /// Every column the stored catalog holds for a table, also those `columns` leaves out. A run compares these with
    /// the database. A table without an entry here is compared with its `columns`.
    pub catalog: HashMap<String, Vec<String>>,
    /// The catalog type of every column in `catalog`, by table and column, as the server writes it (`integer`,
    /// `text[]`). A column without a type here is taken to be neither text nor a number.
    pub types: HashMap<String, HashMap<String, String>>,
    pub case_sensitive: Option<bool>,
}

#[derive(Debug, Clone, Copy)]
pub struct QueryLimits {
    pub max_rows: usize,
    pub timeout_seconds: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct QueryColumn {
    pub name: String,
    #[serde(rename = "type")]
    pub type_name: String,
}

/// The most cell text, in bytes, one result holds; reading stops there (ADR 0004, M4).
pub const MAX_RESULT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct QueryResult {
    pub columns: Vec<QueryColumn>,
    pub rows: Vec<Vec<Option<String>>>,
    /// Rows were left out: the row limit or `MAX_RESULT_BYTES` was reached.
    pub truncated: bool,
    pub ms: u64,
}

/// What a run answers when a table it reads no longer has the columns and types of the catalog.
pub const SCHEMA_CHANGED: &str = "The database changed since its schema was read. Read the schema again.";

/// A table a statement reads, with the columns the catalog holds for it, in the database's order: each one's name and
/// type text as introspection stored it. The type is empty when the catalog has none, which matches no database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadTable {
    pub schema: String,
    pub name: String,
    pub columns: Vec<(String, String)>,
}

/// SQL the guard has parsed and written again itself: the only thing a database is asked to run. It carries the
/// tables it reads, so that running it can first check that they are still as the catalog has them.
#[derive(Debug, Clone)]
pub struct SafeSql {
    text: String,
    tables: Vec<ReadTable>,
}

impl SafeSql {
    /// For `dbsc-guard` and test fakes under `tests/` only; a test scans for other callers. `sql` is the guard's
    /// printed text, never the model's or the user's.
    #[doc(hidden)]
    pub fn from_guard(sql: String, tables: Vec<ReadTable>) -> Self {
        Self { text: sql, tables }
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn tables(&self) -> &[ReadTable] {
        &self.tables
    }
}

/// Why a statement is not run. `fixable`: a parse error or an unknown name, worth asking the model again.
/// Writes and banned functions are not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    pub reason: String,
    pub fixable: bool,
}

impl Rejection {
    pub fn new(reason: impl Into<String>) -> Self {
        Self { reason: reason.into(), fixable: false }
    }

    pub fn fixable(reason: impl Into<String>) -> Self {
        Self { reason: reason.into(), fixable: true }
    }
}

pub type GuardResult = Result<SafeSql, Rejection>;

/// A target database problem. `message` is safe to store and show; `detail` is the database's own text, which may
/// quote row values; `retryable` means a corrected query could work.
#[derive(Clone, thiserror::Error)]
#[error("{message}")]
pub struct TargetDbError {
    pub message: String,
    pub detail: Option<String>,
    /// The server's error code: SQLSTATE, or the SQL Server number. Empty when there is none.
    pub code: String,
    pub retryable: bool,
}

impl fmt::Debug for TargetDbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TargetDbError(code {:?}: {})", self.code, self.message)
    }
}

/// The place a run holds among the database runs allowed at once. `TargetDatabase::execute` takes it and gives it up
/// (drops it) only when the statement has ended on the server or its time limit has passed, also when the call itself
/// is dropped before that (ADR 0004, section 18).
pub type RunPlace = Box<dyn Any + Send>;

/// One database product. Every call opens its own connection (no pool).
pub trait TargetDatabase: Send + Sync {
    fn kind(&self) -> DbKind;

    fn check_read_only<'a>(&'a self, secret: &'a ConnectionSecret) -> BoxFuture<'a, Result<PrivilegeReport, TargetDbError>>;

    fn introspect<'a>(&'a self, secret: &'a ConnectionSecret) -> BoxFuture<'a, Result<KnowledgeModel, TargetDbError>>;

    /// Never talks to the database.
    fn guard(&self, sql: &str, allowed: &AllowedObjects) -> GuardResult;

    fn execute<'a>(
        &'a self,
        secret: &'a ConnectionSecret,
        sql: &'a SafeSql,
        limits: QueryLimits,
        place: RunPlace,
    ) -> BoxFuture<'a, Result<QueryResult, TargetDbError>>;
}
