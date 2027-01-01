//! Lane B: connect, account check, introspect, run, format; `guard` hands on to `dbsc-guard`.
//! Old: `Dialects/{PostgresDialect,SqlServerDialect,ResultReader,SchemaRows}.cs`; test mapping in `TESTS.md`.
//! Every call opens its own connection. A statement runs in a task of its own, so dropping the call of a run stops the
//! statement on the server instead of leaving it (ADR 0004, section 18).

mod format;
mod postgres;
mod schema;
mod sqlserver;

/// The walls below the account check, run through the same transaction code. The file is with the tests because only
/// test code may make a `SafeSql`; it is in the crate only when its unit tests are built, never in the app.
#[cfg(test)]
#[path = "../tests/below/account_check.rs"]
mod below_account_check;

use std::collections::HashMap;
use std::time::Duration;

use dbsc_core::{MAX_RESULT_BYTES, ReadTable, RunPlace, SCHEMA_CHANGED, TargetDbError};
use tokio::sync::oneshot;

pub use postgres::{PostgresDatabase, postgres_sql_to_run};
pub use sqlserver::SqlServerDatabase;

/// The reference's time limit for each statement of the account check and introspection.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

/// How long ending a statement may take before the connection is just dropped.
const END_TIMEOUT: Duration = Duration::from_secs(5);

/// Runs a statement in a task of its own, which keeps `place` until `work` ends: a dropped request must not free the
/// place while the server still works. When the call is dropped, the receiver given to `work` answers: stop the
/// statement. Every step of `work` needs a time limit, or the place could be held for ever.
async fn in_own_task<T, F>(place: RunPlace, work: impl FnOnce(oneshot::Receiver<()>) -> F) -> Result<T, TargetDbError>
where
    T: Send + 'static,
    F: Future<Output = Result<T, TargetDbError>> + Send + 'static,
{
    // Dropped with this call, which is the signal.
    let (_stop, stopped) = oneshot::channel();
    let work = work(stopped);
    let task = tokio::spawn(async move {
        let _place = place;
        work.await
    });
    task.await.unwrap_or_else(|_| Err(safe("The query could not be run.", "")))
}

/// Whether the call was already dropped. Its answer is then read by nobody.
fn is_stopped(stopped: &mut oneshot::Receiver<()>) -> bool {
    !matches!(stopped.try_recv(), Err(oneshot::error::TryRecvError::Empty))
}

fn stopped_before_the_statement() -> TargetDbError {
    safe("Stopped before the statement was sent.", "")
}

fn safe(message: impl Into<String>, code: impl Into<String>) -> TargetDbError {
    TargetDbError { message: message.into(), detail: None, code: code.into(), retryable: false }
}

fn unreachable_server() -> TargetDbError {
    safe("Could not reach the database. Check host, port and TLS options.", "")
}

fn returned_error(code: &str) -> TargetDbError {
    safe(format!("The database returned error {code}."), code)
}

fn too_slow(seconds: u64, code: &str) -> TargetDbError {
    safe(format!("The query ran longer than the time limit of {seconds} seconds."), code)
}

/// Name and type text of each column, by schema and table.
type TableColumns = HashMap<(String, String), Vec<(String, String)>>;

/// The second wall before a run: every table read still has exactly the columns of the catalog, in order and with the
/// same types. `found` holds what the database has now, as introspection would list it.
fn unchanged(tables: &[ReadTable], found: &TableColumns) -> Result<(), TargetDbError> {
    let same = |table: &ReadTable| {
        let ReadTable { schema, name, columns } = table;
        found.get(&(schema.clone(), name.clone())).is_some_and(|now| now == columns)
    };
    if tables.iter().all(same) { Ok(()) } else { Err(safe(SCHEMA_CHANGED, "")) }
}

/// Adds the row unless its cell text would take the result past `MAX_RESULT_BYTES`; `bytes` counts what is held.
fn keep_row(rows: &mut Vec<Vec<Option<String>>>, bytes: &mut usize, row: Vec<Option<String>>) -> bool {
    let size: usize = row.iter().flatten().map(String::len).sum();
    let fits = size <= MAX_RESULT_BYTES - *bytes;
    if fits {
        *bytes += size;
        rows.push(row);
    }
    fits
}

const CANNOT_SHOW: &str = "(cannot show this value)";

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::sync::oneshot;
    use tokio::time::{sleep, timeout};

    use super::in_own_task;

    const SOON: Duration = Duration::from_secs(2);

    #[tokio::test]
    async fn r3298_r8_a_dropped_call_sends_the_stop_signal() {
        let (saw, seen) = oneshot::channel();
        let call = in_own_task(Box::new(()), |stopped| async move {
            stopped.await.ok();
            saw.send(()).ok();
            Ok(())
        });
        // The call is dropped here, while the statement still runs.
        assert!(timeout(Duration::from_millis(50), call).await.is_err());
        timeout(SOON, seen).await.expect("no stop signal").expect("the task was dropped with the call");
    }

    #[tokio::test]
    async fn r3298_r8_the_place_is_freed_only_when_the_task_ends() {
        // The place is a sender: its receiver answers only once the place is dropped.
        let (place, mut freed) = oneshot::channel::<()>();
        let (end, ended) = oneshot::channel::<()>();
        let call = in_own_task(Box::new(place), |_stopped| async move {
            ended.await.ok();
            Ok(())
        });
        assert!(timeout(Duration::from_millis(50), call).await.is_err());
        sleep(Duration::from_millis(50)).await;
        assert_eq!(freed.try_recv(), Err(oneshot::error::TryRecvError::Empty), "the statement still runs");
        end.send(()).unwrap();
        assert!(timeout(SOON, &mut freed).await.expect("the place was not freed").is_err());

        // A call that is answered has its place back by then.
        let (place, mut freed) = oneshot::channel::<()>();
        assert_eq!(in_own_task(Box::new(place), |_| async { Ok(7) }).await.unwrap(), 7);
        assert_eq!(freed.try_recv(), Err(oneshot::error::TryRecvError::Closed));
    }
}
