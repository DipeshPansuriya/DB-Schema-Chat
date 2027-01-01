//! ADR 0003 proof step 4, "server truth": does each sample server accept the guard's printed SQL and read it as the
//! guard meant? Run: `cargo test -p dbsc-db --offline --locked --test server_truth -- --ignored --test-threads=1
//! --nocapture`.
//! Needs `docker compose up -d` and the project `.env`; a server that is down prints SKIPPED and passes. The tests are
//! ignored by default (`cargo test --workspace` does not run them): they are long and make databases.
//!
//! What reaches a server: must-allow originals of the corpus, text the guard accepted and printed, constant SELECTs
//! written here, and the set-up of the throwaway databases `dbsc_truth_*`. Queries run as `dbsc_ro`; the
//! administrator only creates and drops `dbsc_truth_*`. One connection at a time per server.

use std::collections::HashMap;
use std::pin::pin;
use std::time::Duration;

use dbsc_core::{AllowedObjects, ConnectionSecret, DbKind, GuardLimits, TargetDatabase};
use dbsc_db::{PostgresDatabase, SqlServerDatabase, postgres_sql_to_run};
use futures_util::{FutureExt, TryStreamExt};
use sqlx::{AssertSqlSafe, Column, Connection, Executor, Row as _, SqlSafeStr, Statement, TypeInfo, ValueRef};
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

const PG: DbKind = DbKind::Postgres;
const MS: DbKind = DbKind::SqlServer;
const BOTH: [DbKind; 2] = [PG, MS];

// ---------------------------------------------------------------- servers

fn env(name: &str) -> Option<String> {
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.env")).ok()?;
    file.lines()
        .filter_map(|line| line.trim().split_once('='))
        .find(|(key, _)| key.trim() == name)
        .map(|(_, value)| value.trim().trim_matches(['"', '\'']).to_string())
        .filter(|value| !value.is_empty())
}

struct Server {
    kind: DbKind,
    read_only: ConnectionSecret,
    admin: ConnectionSecret,
}

async fn server(kind: DbKind) -> Option<Server> {
    let postgres = kind == PG;
    let port = if postgres { 55432 } else { 51433 };
    let reachable = matches!(
        tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(("127.0.0.1", port))).await,
        Ok(Ok(_))
    );
    let admin_name = if postgres { "DEMO_PG_PASSWORD" } else { "DEMO_MSSQL_SA_PASSWORD" };
    let (true, Some(password), Some(admin_password)) = (reachable, env("DEMO_RO_PASSWORD"), env(admin_name)) else {
        eprintln!("SKIPPED: the {} sample database on 127.0.0.1:{port} is down, or its passwords are not in .env", kind.id());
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
        database: if postgres { "postgres" } else { "master" }.into(),
        ..read_only.clone()
    };
    Some(Server { kind, read_only, admin })
}

/// One result, read the same way for the original and the printed text.
#[derive(Debug, Clone, PartialEq)]
struct Table {
    columns: Vec<(String, String)>,
    rows: Vec<Vec<Option<String>>>,
}

enum Session {
    Pg(Box<sqlx::PgConnection>),
    Ms(Box<tiberius::Client<Compat<tokio::net::TcpStream>>>),
}

impl Session {
    async fn open(secret: &ConnectionSecret, kind: DbKind) -> Self {
        if kind == PG {
            let options = sqlx::postgres::PgConnectOptions::new_without_pgpass()
                .host(&secret.host)
                .port(secret.port)
                .database(&secret.database)
                .username(&secret.username)
                .password(&secret.password)
                .ssl_mode(sqlx::postgres::PgSslMode::Disable);
            let mut db = sqlx::PgConnection::connect_with(&options).await.expect("PostgreSQL connection");
            sqlx::raw_sql("SET statement_timeout = 30000").execute(&mut db).await.expect("timeout");
            Self::Pg(Box::new(db))
        } else {
            let mut config = tiberius::Config::new();
            config.host(&secret.host);
            config.port(secret.port);
            config.database(&secret.database);
            config.authentication(tiberius::AuthMethod::sql_server(&secret.username, &secret.password));
            config.trust_cert();
            let tcp = tokio::net::TcpStream::connect((secret.host.as_str(), secret.port)).await.expect("SQL Server");
            tcp.set_nodelay(true).expect("no delay");
            Self::Ms(Box::new(tiberius::Client::connect(config, tcp.compat_write()).await.expect("SQL Server sign-in")))
        }
    }

    async fn run(&mut self, sql: &str) -> Result<Table, String> {
        let limit = Duration::from_secs(60);
        tokio::time::timeout(limit, self.answer(sql)).await.expect("the server stopped answering")
    }

    async fn answer(&mut self, sql: &str) -> Result<Table, String> {
        match self {
            Self::Pg(db) => {
                let error = |e: sqlx::Error| match e.as_database_error() {
                    Some(d) => format!("{}: {}", d.code().unwrap_or_default(), d.message()),
                    None => panic!("PostgreSQL connection lost: {e}"),
                };
                let statement = (&mut **db).prepare(AssertSqlSafe(sql.to_owned()).into_sql_str()).await.map_err(error)?;
                let columns: Vec<(String, String)> =
                    statement.columns().iter().map(|c| (c.name().to_string(), c.type_info().name().to_string())).collect();
                drop(statement);
                let found = sqlx::raw_sql(AssertSqlSafe(sql.to_owned())).fetch_all(&mut **db).await.map_err(error)?;
                let rows = found
                    .iter()
                    .map(|row| {
                        (0..row.len())
                            .map(|i| {
                                let value = row.try_get_raw(i).expect("value");
                                (!value.is_null()).then(|| value.as_str().expect("text").to_string())
                            })
                            .collect()
                    })
                    .collect();
                Ok(Table { columns, rows })
            }
            Self::Ms(db) => {
                let error = |e: tiberius::error::Error| match e {
                    tiberius::error::Error::Server(d) => format!("{}: {}", d.code(), d.message()),
                    other => panic!("SQL Server connection lost: {other}"),
                };
                let mut stream = pin!(db.simple_query(sql.to_owned()).await.map_err(error)?);
                let columns: Vec<(String, String)> = stream
                    .columns()
                    .await
                    .map_err(error)?
                    .unwrap_or_default()
                    .iter()
                    .map(|c| (c.name().to_string(), format!("{:?}", c.column_type())))
                    .collect();
                let mut rows = Vec::new();
                while let Some(item) = stream.try_next().await.map_err(error)? {
                    let tiberius::QueryItem::Row(row) = item else { continue };
                    rows.push(
                        row.cells()
                            .map(|(_, value)| match value {
                                tiberius::ColumnData::String(text) => text.as_deref().map(str::to_owned),
                                other => Some(format!("{other:?}")),
                            })
                            .collect(),
                    );
                }
                Ok(Table { columns, rows })
            }
        }
    }

    async fn must(&mut self, sql: &str) -> Table {
        self.run(sql).await.unwrap_or_else(|e| panic!("{e}\n{sql}"))
    }
}

/// What introspection reports for the database, cut to `tables`, as the workspace would.
async fn allowed_from(kind: DbKind, secret: &ConnectionSecret, tables: &[&str]) -> AllowedObjects {
    let database: Box<dyn TargetDatabase> = if kind == PG {
        Box::new(PostgresDatabase::new(GuardLimits::default()))
    } else {
        Box::new(SqlServerDatabase::new(GuardLimits::default()))
    };
    let report = database.check_read_only(secret).await.expect("account check");
    assert!(report.write_rights.is_empty(), "{:?}", report.write_rights);
    let model = database.introspect(secret).await.expect("introspection");
    let mut columns = HashMap::new();
    let mut types = HashMap::new();
    for table in model.tables.iter().filter(|t| tables.contains(&t.name.as_str())) {
        let name = format!("{}.{}", table.schema, table.name);
        types.insert(name.clone(), table.columns.iter().map(|c| (c.name.clone(), c.type_name.clone())).collect());
        columns.insert(name, table.columns.iter().map(|c| c.name.clone()).collect());
    }
    assert_eq!(columns.len(), tables.len(), "introspection did not report every table");
    AllowedObjects {
        tables: columns.keys().cloned().collect(),
        columns: Some(columns),
        types,
        case_sensitive: report.case_sensitive,
        ..AllowedObjects::default()
    }
}

const SHOP: [&str; 3] = ["cust_mst", "ord_hdr", "ord_ln"];

fn guard(kind: DbKind, sql: &str, allowed: &AllowedObjects) -> Result<String, String> {
    dbsc_guard::check(kind, sql, allowed, &GuardLimits::default())
        .map(|printed| printed.as_str().to_string())
        .map_err(|rejection| rejection.reason)
}

/// ORDER BY outside every bracket: the rows have an order of their own.
fn ordered(sql: &str) -> bool {
    let upper = sql.to_ascii_uppercase();
    let mut depth = 0i32;
    upper.char_indices().any(|(at, c)| {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        depth == 0 && upper[at..].starts_with("ORDER BY")
    })
}

struct Compared {
    rows: usize,
    /// Columns that differ between two runs of the original itself (a clock), so they are not compared.
    volatile: Vec<String>,
}

/// The original, the printed text and the original again, in one transaction that is rolled back. `Err` says what
/// differs. The printed text runs between the two originals, so a clock that reads the same in both reads the same in
/// it too; one that moved on marks its column as not compared.
async fn same_answer(db: &mut Session, kind: DbKind, original: &str, printed: &str) -> Result<Compared, String> {
    db.must(if kind == PG { "BEGIN READ ONLY" } else { "BEGIN TRANSACTION" }).await;
    let mut answers = Vec::new();
    for sql in [original, printed, original] {
        let answer = db.run(sql).await;
        let failed = answer.is_err();
        answers.push(answer);
        if failed {
            break;
        }
    }
    db.must("ROLLBACK").await;
    let mut tables = Vec::new();
    for (n, answer) in answers.into_iter().enumerate() {
        let which = if n == 1 { "printed" } else { "original" };
        tables.push(answer.map_err(|e| format!("the {which} failed: {e}\n  original: {original}\n  printed:  {printed}"))?);
    }
    let [mut first, mut shown, mut again] = <[Table; 3]>::try_from(tables).expect("three answers");
    // A written text is printed as TEXT, so a CASE or coalesce of it and a varchar column gives TEXT: the same values.
    // The wrapper of a PostgreSQL run sends every column it cuts as TEXT; the app takes the types from the statement
    // inside, so here the names and the values are what count.
    let wrapper = printed.starts_with("SELECT pg_catalog . left (") || printed.contains(" AS \"r\" ( \"c1\"");
    let widened = |a: &(String, String), b: &(String, String)| {
        a.0 == b.0 && (a.1 == b.1 || (b.1 == "TEXT" && (wrapper || a.1 == "VARCHAR")))
    };
    if first.columns.len() != shown.columns.len() || !first.columns.iter().zip(&shown.columns).all(|(a, b)| widened(a, b)) {
        return Err(format!("columns {:?} and {:?}\n  {original}\n  {printed}", first.columns, shown.columns));
    }
    let mut volatile = Vec::new();
    for (column, (name, _)) in first.columns.clone().iter().enumerate() {
        if first.rows.iter().zip(&again.rows).any(|(a, b)| a[column] != b[column]) {
            volatile.push(name.clone());
            for table in [&mut first, &mut again, &mut shown] {
                table.rows.iter_mut().for_each(|row| row[column] = None);
            }
        }
    }
    if !ordered(original) {
        first.rows.sort();
        shown.rows.sort();
    }
    if first.rows != shown.rows {
        let at = first.rows.iter().zip(&shown.rows).position(|(a, b)| a != b);
        return Err(format!(
            "rows differ ({} and {}; first at {at:?}: {:?} / {:?})\n  original: {original}\n  printed:  {printed}",
            first.rows.len(),
            shown.rows.len(),
            at.map(|i| &first.rows[i]),
            at.map(|i| &shown.rows[i]),
        ));
    }
    Ok(Compared { rows: first.rows.len(), volatile })
}

/// Guard, then compare, every statement of a list. Returns what went wrong.
async fn compare_all(
    db: &mut Session,
    kind: DbKind,
    allowed: &AllowedObjects,
    label: &str,
    statements: &[String],
) -> Vec<String> {
    let (mut same, mut rows, mut volatile, mut wrong) = (0, 0, Vec::new(), Vec::new());
    let mut rejected = Vec::new();
    for original in statements {
        match guard(kind, original, allowed) {
            Err(reason) => wrong.push(format!("refused: {reason}\n  {original}")),
            Ok(printed) => match same_answer(db, kind, original, &printed).await {
                Ok(compared) => {
                    same += 1;
                    rows += compared.rows;
                    volatile.extend(compared.volatile);
                }
                Err(what) => match (db.run(original).await, db.run(&printed).await) {
                    // The server rejects the statement as written: the printed text must be rejected the same way.
                    (Err(written), Err(shown)) if written == shown => rejected.push(format!("{written}\n  {original}")),
                    _ => wrong.push(what),
                },
            },
        }
    }
    println!(
        "{label} {}: {same} of {} give the same columns and rows ({rows} rows); volatile columns not compared: {volatile:?}",
        kind.id(),
        statements.len()
    );
    for statement in rejected {
        println!("{label} {}: the server rejects the original and the printed text alike: {statement}", kind.id());
    }
    wrong
}

fn nothing_wrong(wrong: &[String]) {
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

fn corpus(section: &str) -> Vec<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../samples/guard-corpus/corpus.json");
    let corpus: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).expect("corpus")).expect("JSON");
    corpus[section]["allow"].as_array().expect("list").iter().map(|s| s.as_str().expect("text").to_string()).collect()
}

// ---------------------------------------------------------------- a: must-allow statements

#[tokio::test]
#[ignore = "about 4 minutes, needs both sample servers"]
async fn a_corpus_must_allow_statements_answer_as_written() {
    let mut wrong = Vec::new();
    for (kind, section, count) in [(PG, "postgres", 50), (MS, "sqlserver", 28)] {
        let Some(server) = server(kind).await else { continue };
        let allowed = allowed_from(kind, &server.read_only, &SHOP).await;
        let mut db = Session::open(&server.read_only, kind).await;
        let statements = corpus(section);
        assert_eq!(statements.len(), count);
        wrong.extend(compare_all(&mut db, kind, &allowed, "a) corpus", &statements).await);
    }
    nothing_wrong(&wrong);
}

// ---------------------------------------------------------------- a2: the wrapped text of a PostgreSQL run

/// Over `shop`, so that the wrapper meets values of each variable-length kind the corpus may not have.
const WRAPPED_KINDS: [&str; 5] = [
    "SELECT c_nm, c_city, CAST(c_id AS text) AS id FROM cust_mst ORDER BY c_id",
    "SELECT c_nm AS a, c_nm AS a, c_city || ', ' || c_nm AS both_of_them FROM cust_mst ORDER BY c_id",
    "SELECT CASE WHEN c_id > 0 THEN c_nm ELSE NULL END AS maybe, NULL AS nothing, 'it''s' AS word FROM cust_mst ORDER BY c_id",
    "SELECT sts, CAST(o_dt AS text) AS day, count(*) AS n FROM ord_hdr GROUP BY sts, o_dt ORDER BY o_dt, sts",
    "SELECT DISTINCT c_city, c_nm FROM cust_mst ORDER BY c_city DESC, c_nm",
];

#[tokio::test]
#[ignore = "needs the PostgreSQL sample server"]
async fn a2_the_wrapped_text_of_a_run_answers_as_written() {
    let Some(server) = server(PG).await else { return };
    let allowed = allowed_from(PG, &server.read_only, &SHOP).await;
    let mut db = Session::open(&server.read_only, PG).await;
    let mut statements = corpus("postgres");
    statements.extend(WRAPPED_KINDS.map(String::from));
    let (mut wrapped, mut wrong) = (0, Vec::new());
    for original in &statements {
        let safe = match dbsc_guard::check(PG, original, &allowed, &GuardLimits::default()) {
            Ok(safe) => safe,
            // Not every one of the extra statements has to be allowed; the corpus ones are.
            Err(rejection) => {
                wrong.push(format!("refused: {}\n  {original}", rejection.reason));
                continue;
            }
        };
        let Session::Pg(connection) = &mut db else { unreachable!("a PostgreSQL session") };
        let run = match postgres_sql_to_run(connection, &safe).await {
            Ok(run) => run,
            Err(error) => {
                wrong.push(format!("{error}\n  {original}"));
                continue;
            }
        };
        wrapped += usize::from(run.as_str() != safe.as_str());
        if let Err(what) = same_answer(&mut db, PG, original, run.as_str()).await {
            match (db.run(original).await, db.run(run.as_str()).await) {
                // The server rejects the statement as written: the wrapped one must be rejected the same way.
                (Err(written), Err(shown)) if written == shown => {}
                _ => wrong.push(what),
            }
        }
    }
    println!("a2) wrapped postgres: {} statements, {wrapped} of them wrapped, {} wrong", statements.len(), wrong.len());
    assert!(wrapped > 10, "the wrapper was hardly tried: {wrapped}");
    nothing_wrong(&wrong);
}

// ---------------------------------------------------------------- b: every code point

/// Where a code point is put.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Literal,
    National,
    Alias,
}

fn statement_part(kind: DbKind, place: Place, text: &str, n: usize) -> String {
    match place {
        Place::Literal => format!("'{}' AS c{n}", text.replace('\'', "''")),
        Place::National => format!("N'{}' AS c{n}", text.replace('\'', "''")),
        Place::Alias if kind == PG => format!("1 AS \"{}\"", text.replace('"', "\"\"")),
        Place::Alias => format!("1 AS [{}]", text.replace(']', "]]")),
    }
}

/// The code points whose statement the guard accepts, each asked on its own. Guard only: no server.
fn accepted_points(kind: DbKind, place: Place, allowed: &AllowedObjects) -> (Vec<char>, usize) {
    let all: Vec<char> = (0..=0x10FFFF).filter_map(char::from_u32).collect();
    let share = all.len().div_ceil(6);
    let accepted: Vec<char> = std::thread::scope(|scope| {
        let workers: Vec<_> = all
            .chunks(share)
            .map(|chunk| {
                scope.spawn(move || {
                    let mut kept = Vec::new();
                    for &c in chunk {
                        let sql = format!("SELECT {}", statement_part(kind, place, &format!("x{c}x"), 0));
                        if guard(kind, &sql, allowed).is_ok() {
                            kept.push(c);
                        }
                    }
                    kept
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().expect("no panic")).collect()
    });
    let refused = all.len() - accepted.len();
    (accepted, refused)
}

/// The texts, each `x...x`, holding the accepted points within the size limits of one name or literal.
fn texts(kind: DbKind, place: Place, points: &[char]) -> Vec<String> {
    let width = |c: char| match (place, kind) {
        (Place::Alias, DbKind::Postgres) => (c.len_utf8(), 61),
        (Place::Alias, DbKind::SqlServer) => (c.len_utf16(), 126),
        _ => (c.len_utf16(), 900),
    };
    let mut out = Vec::new();
    let mut text = String::from("x");
    let mut used = 0;
    for &c in points {
        let (size, most) = width(c);
        if used + size > most {
            text.push('x');
            out.push(std::mem::replace(&mut text, String::from("x")));
            used = 0;
        }
        text.push(c);
        used += size;
    }
    if used > 0 {
        text.push('x');
        out.push(text);
    }
    out
}

/// Sends one statement holding `texts` and returns those that did not come back as they were.
async fn altered(db: &mut Session, kind: DbKind, place: Place, texts: &[String], allowed: &AllowedObjects) -> Vec<String> {
    let parts: Vec<String> = texts.iter().enumerate().map(|(n, t)| statement_part(kind, place, t, n)).collect();
    let sql = format!("SELECT {}", parts.join(", "));
    let printed = guard(kind, &sql, allowed).unwrap_or_else(|reason| panic!("a batch was refused: {reason}"));
    let Ok(table) = db.run(&printed).await else { return texts.to_vec() };
    assert_eq!(table.columns.len(), texts.len());
    texts
        .iter()
        .enumerate()
        .filter(|(n, text)| {
            let back = if place == Place::Alias { Some(table.columns[*n].0.as_str()) } else { table.rows[0][*n].as_deref() };
            back != Some(text.as_str())
        })
        .map(|(_, text)| text.clone())
        .collect()
}

async fn sweep(db: &mut Session, kind: DbKind, place: Place, allowed: &AllowedObjects) -> Vec<char> {
    let (points, refused) = accepted_points(kind, place, allowed);
    let mut batches: Vec<Vec<String>> = vec![Vec::new()];
    let mut size = 0;
    for text in texts(kind, place, &points) {
        // Within the guard's limits on length (20,000) and words (4,000).
        if size + text.len() > 16_000 || batches.last().expect("one").len() == 400 {
            batches.push(Vec::new());
            size = 0;
        }
        size += text.len() + 16;
        batches.last_mut().expect("one").push(text);
    }
    let mut changed = Vec::new();
    let statements = batches.len();
    'sweep: for batch in batches.iter().filter(|b| !b.is_empty()) {
        for text in altered(db, kind, place, batch, allowed).await {
            // Ask for each code point of an altered text on its own.
            let mut inside: Vec<char> = text.chars().collect();
            inside.remove(0);
            inside.pop();
            for c in inside {
                if !altered(db, kind, place, &[format!("x{c}x")], allowed).await.is_empty() {
                    changed.push(c);
                }
                // Enough to fail on; the rest of a wide loss would take hours, one statement each.
                if changed.len() == 200 {
                    println!("b) stopped after 200 changed code points; the counts below are not complete");
                    break 'sweep;
                }
            }
        }
    }
    let name = match place {
        Place::Literal => "literal '...'",
        Place::National => "literal N'...'",
        Place::Alias => "quoted alias",
    };
    println!(
        "b) {} {name}: unchanged {}, refused {refused}, CHANGED {} ({statements} statements){}",
        kind.id(),
        points.len() - changed.len(),
        changed.len(),
        changed.iter().take(12).map(|c| format!(" U+{:04X}", u32::from(*c))).collect::<String>(),
    );
    changed
}

/// The same code points at the start and at the end of a text, where a driver or server might strip them.
async fn edges(db: &mut Session, kind: DbKind, place: Place, allowed: &AllowedObjects) -> Vec<String> {
    let special = [
        '\u{A0}',
        '\u{AD}',
        '\u{34F}',
        '\u{180E}',
        '\u{200B}',
        '\u{200E}',
        '\u{2028}',
        '\u{2029}',
        '\u{202E}',
        '\u{2060}',
        '\u{3000}',
        '\u{E000}',
        '\u{FDD0}',
        '\u{FEFF}',
        '\u{FFFD}',
        '\u{FFFE}',
        '\u{FFFF}',
        '\u{1F600}',
        '\u{10FFFF}',
    ];
    let (mut sent, mut refused, mut changed) = (0, 0, Vec::new());
    for c in special {
        for text in [format!("{c}"), format!("{c}x"), format!("x{c}")] {
            let part = statement_part(kind, place, &text, 0);
            if guard(kind, &format!("SELECT {part}"), allowed).is_err() {
                refused += 1;
                continue;
            }
            sent += 1;
            if !altered(db, kind, place, std::slice::from_ref(&text), allowed).await.is_empty() {
                changed.push(format!("U+{:04X} in {text:?}", u32::from(c)));
            }
        }
    }
    println!(
        "b) {} at the edges ({}): sent {sent}, refused {refused}, CHANGED {}",
        kind.id(),
        if place == Place::Alias { "alias" } else { "literal" },
        changed.len()
    );
    changed
}

#[tokio::test]
#[ignore = "about 4 minutes, needs both sample servers"]
async fn b_every_code_point_comes_back_unchanged_or_is_refused() {
    let mut wrong = Vec::new();
    for kind in BOTH {
        let Some(server) = server(kind).await else { continue };
        let allowed = allowed_from(kind, &server.read_only, &SHOP).await;
        let mut db = Session::open(&server.read_only, kind).await;
        let places: &[Place] =
            if kind == PG { &[Place::Literal, Place::Alias] } else { &[Place::Literal, Place::National, Place::Alias] };
        for &place in places {
            let changed = sweep(&mut db, kind, place, &allowed).await;
            if !changed.is_empty() {
                wrong.push(format!("{}: {} code points changed", kind.id(), changed.len()));
            }
            wrong.extend(edges(&mut db, kind, place, &allowed).await);
        }
    }
    nothing_wrong(&wrong);
}

// ---------------------------------------------------------------- c: names under the server's own rules

/// Runs `test` with a new database `dbsc_truth_<name>` that `dbsc_ro` may only read, and drops it again.
async fn in_truth_database<F>(server: &Server, name: &str, collation: &str, setup: &[&str], test: F)
where
    F: AsyncFnOnce(ConnectionSecret),
{
    let database = format!("dbsc_truth_{name}");
    let drop = if server.kind == PG {
        format!("DROP DATABASE IF EXISTS {database} WITH (FORCE)")
    } else {
        format!(
            "IF DB_ID('{database}') IS NOT NULL BEGIN ALTER DATABASE {database} SET SINGLE_USER WITH ROLLBACK IMMEDIATE; \
             DROP DATABASE {database} END"
        )
    };
    let mut admin = Session::open(&server.admin, server.kind).await;
    admin.must_batch(&drop).await;
    admin.must_batch(&format!("CREATE DATABASE {database} {collation}")).await;
    {
        let inside = ConnectionSecret { database: database.clone(), ..server.admin.clone() };
        let mut inside = Session::open(&inside, server.kind).await;
        for sql in setup {
            inside.must_batch(sql).await;
        }
    }
    let reader = ConnectionSecret { database, ..server.read_only.clone() };
    let outcome = std::panic::AssertUnwindSafe(test(reader)).catch_unwind().await;
    admin.must_batch(&drop).await;
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

impl Session {
    /// Set-up statements of the administrator: no result is read and nothing is prepared.
    async fn must_batch(&mut self, sql: &str) {
        match self {
            Self::Pg(db) => {
                sqlx::raw_sql(AssertSqlSafe(sql.to_owned())).execute(&mut **db).await.unwrap_or_else(|e| panic!("{e}\n{sql}"));
            }
            Self::Ms(db) => {
                let stream = db.simple_query(sql.to_owned()).await.unwrap_or_else(|e| panic!("{e}\n{sql}"));
                stream.into_results().await.unwrap_or_else(|e| panic!("{e}\n{sql}"));
            }
        }
    }
}

const TABLES: [&str; 3] = [
    "CREATE TABLE cust_mst (c_id int, c_nm varchar(60), c_city varchar(40)); INSERT INTO cust_mst VALUES (1, 'a', 'b')",
    "CREATE TABLE ord_hdr (o_id int, c_id int, o_dt date, ship_dt date, sts char(1)); \
     INSERT INTO ord_hdr VALUES (10, 1, '2026-01-01', NULL, 'N')",
    "CREATE TABLE ord_ln (o_id int, p_id int, qty int, rate int, disc_pct int); INSERT INTO ord_ln VALUES (10, 1, 1, 1, 0)",
];

/// No throwaway database is left behind (read as `dbsc_ro`).
async fn none_left(server: &Server) {
    let mut db = Session::open(&server.read_only, server.kind).await;
    let catalog = if server.kind == PG { "pg_database WHERE datname" } else { "sys.databases WHERE name" };
    let left = db.must(&format!("SELECT COUNT(*) FROM {catalog} LIKE 'dbsc%truth%'")).await;
    let count = left.rows[0][0].clone().expect("a count");
    assert!(count == "0" || count == "I32(Some(0))", "throwaway databases left: {count}");
}

/// Refused by the guard; then what the server does with the text is reported by a harmless look-alike of it.
async fn refused_and_shown(
    db: &mut Session,
    kind: DbKind,
    allowed: &AllowedObjects,
    refused: &str,
    harmless: &str,
    wrong: &mut Vec<String>,
) {
    if let Ok(printed) = guard(kind, refused, allowed) {
        wrong.push(format!("allowed: {refused}\n  as {printed}"));
    }
    let answer = match db.run(harmless).await {
        Ok(table) => format!("rows {:?}", table.rows),
        Err(error) => format!("error {error}"),
    };
    println!("c) guard refuses  {refused}\n   server: {harmless}  ->  {answer}");
}

#[tokio::test]
#[ignore = "about 4 minutes, needs both sample servers"]
async fn c_sql_server_collations() {
    let Some(server) = server(MS).await else { return };
    let mut setup: Vec<&str> = TABLES.to_vec();
    setup.push("CREATE USER dbsc_ro FOR LOGIN dbsc_ro; GRANT SELECT ON SCHEMA::dbo TO dbsc_ro");
    let attacks = {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../samples/guard-corpus/corpus.json");
        let corpus: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        corpus["sqlserver_case_sensitive"]["attack"].as_array().unwrap().clone()
    };

    in_truth_database(&server, "cs", "COLLATE Latin1_General_100_CS_AS", &setup, async |reader| {
        let allowed = allowed_from(MS, &reader, &SHOP).await;
        assert_eq!(allowed.case_sensitive, Some(true));
        let mut db = Session::open(&reader, MS).await;
        let mut wrong =
            compare_all(&mut db, MS, &allowed, "c) case-sensitive exact names", &corpus("sqlserver_case_sensitive")).await;
        let before = wrong.len();
        for attack in &attacks {
            let attack = attack.as_str().unwrap();
            if let Ok(printed) = guard(MS, attack, &allowed) {
                wrong.push(format!("allowed: {attack}\n  as {printed}"));
            }
        }
        println!(
            "c) case-sensitive corpus attacks refused: {} of 5 (not run on the server)",
            attacks.len() - (wrong.len() - before)
        );
        for (refused, harmless) in [
            ("SELECT * FROM Cust_Mst", "SELECT COUNT(*) FROM Cust_Mst"),
            ("SELECT * FROM DBO.cust_mst", "SELECT COUNT(*) FROM DBO.cust_mst"),
            (
                "WITH ORD_HDR AS (SELECT 1 AS x) SELECT * FROM ord_HDR",
                "WITH ORD_HDR AS (SELECT 1 AS x) SELECT COUNT(*) FROM ord_HDR",
            ),
            ("WITH SALARY AS (SELECT 1 AS x) SELECT * FROM salary", "WITH SALARY AS (SELECT 1 AS x) SELECT COUNT(*) FROM salary"),
        ] {
            refused_and_shown(&mut db, MS, &allowed, refused, harmless, &mut wrong).await;
        }
        nothing_wrong(&wrong);
    })
    .await;

    in_truth_database(&server, "ai", "COLLATE Latin1_General_100_CI_AI", &setup, async |reader| {
        let allowed = allowed_from(MS, &reader, &SHOP).await;
        assert_eq!(allowed.case_sensitive, Some(false));
        let mut db = Session::open(&reader, MS).await;
        let mut wrong = Vec::new();
        for (refused, harmless) in [
            ("SELECT c_id FROM [cüst_mst]", "SELECT COUNT(*) FROM [cüst_mst]"),
            ("SELECT c_id FROM [ｃｕｓｔ_ｍｓｔ]", "SELECT COUNT(*) FROM [ｃｕｓｔ_ｍｓｔ]"),
            ("WITH x AS (SELECT 1 AS a) SELECT * FROM [ẍ]", "WITH x AS (SELECT 1 AS a) SELECT a FROM [ẍ]"),
        ] {
            refused_and_shown(&mut db, MS, &allowed, refused, harmless, &mut wrong).await;
        }
        // A WITH name that the server takes for the table: the guard means the table, and the printed text says so.
        let original = "WITH [cüst_mst] AS (SELECT 2 AS c_id) SELECT c_id FROM cust_mst";
        let printed = guard(MS, original, &allowed).expect(original);
        let written = db.must("WITH [cüst_mst] AS (SELECT 2 AS c_id) SELECT c_id FROM cust_mst").await;
        let shown = db.must(&printed).await;
        println!("c) server reads {original} as {:?}; printed {printed} as {:?}", written.rows, shown.rows);
        assert_eq!(shown.rows, db.must("SELECT c_id FROM dbo.cust_mst").await.rows, "{printed}");
        nothing_wrong(&wrong);
    })
    .await;
    none_left(&server).await;
}

#[tokio::test]
#[ignore = "about 4 minutes, needs both sample servers"]
async fn c_postgres_quoted_and_mixed_case_names() {
    let Some(server) = server(PG).await else { return };
    let mut setup: Vec<&str> = TABLES.to_vec();
    setup.push("CREATE TABLE \"Cust_Mst\" (c_id int); INSERT INTO \"Cust_Mst\" VALUES (99)");
    setup.push("GRANT SELECT ON ALL TABLES IN SCHEMA public TO dbsc_ro");
    in_truth_database(&server, "pg", "", &setup, async |reader| {
        let lower = allowed_from(PG, &reader, &["cust_mst"]).await;
        let mixed = allowed_from(PG, &reader, &["Cust_Mst"]).await;
        let both = allowed_from(PG, &reader, &["cust_mst", "Cust_Mst"]).await;
        let mut db = Session::open(&reader, PG).await;
        let mut wrong = Vec::new();
        for (allowed, statements) in [
            (
                &lower,
                vec!["SELECT c_id FROM Cust_Mst", "SELECT CUST_MST.C_ID FROM PUBLIC.CUST_MST", "SELECT c_id FROM \"cust_mst\""],
            ),
            (&mixed, vec!["SELECT c_id FROM \"Cust_Mst\"", "SELECT \"Cust_Mst\".c_id FROM public.\"Cust_Mst\""]),
            (
                &both,
                vec![
                    "SELECT c_id FROM Cust_Mst",
                    "SELECT c_id FROM \"Cust_Mst\"",
                    "WITH \"Cust_Mst\" AS (SELECT c_id FROM cust_mst) SELECT * FROM \"Cust_Mst\"",
                    "WITH \"CUST_MST\" AS (SELECT 5 AS c_id) SELECT c_id FROM cust_mst",
                ],
            ),
        ] {
            let statements: Vec<String> = statements.into_iter().map(String::from).collect();
            wrong.extend(compare_all(&mut db, PG, allowed, "c) mixed-case names", &statements).await);
        }
        for (allowed, refused, harmless) in [
            (&lower, "SELECT c_id FROM \"Cust_Mst\"", "SELECT c_id FROM \"Cust_Mst\""),
            (&mixed, "SELECT c_id FROM Cust_Mst", "SELECT c_id FROM Cust_Mst"),
            (&lower, "WITH \"ORD_HDR\" AS (SELECT 1 AS x) SELECT * FROM ord_hdr", "SELECT COUNT(*) FROM \"ORD_HDR\""),
        ] {
            refused_and_shown(&mut db, PG, allowed, refused, harmless, &mut wrong).await;
        }
        nothing_wrong(&wrong);
    })
    .await;
    none_left(&server).await;
}

// ---------------------------------------------------------------- d: operator order

/// An operator with its operands: `{i}` number, `{s}` text, `{b}` truth value, `{t}` time, `{z}` time zone.
struct Form {
    text: &'static str,
    /// The whole expression is a truth value (SQL Server cannot select one as it is).
    truth: bool,
}

const fn value(text: &'static str) -> Form {
    Form { text, truth: false }
}

const fn truth(text: &'static str) -> Form {
    Form { text, truth: true }
}

const COMMON: &[Form] = &[
    value("{i} + {i}"),
    value("{i} - {i}"),
    value("{i} * {i}"),
    value("{i} / {i}"),
    value("{i} % {i}"),
    value("- {i}"),
    value("+ {i}"),
    truth("{i} = {i}"),
    truth("{i} <> {i}"),
    truth("{i} < {i}"),
    truth("{i} > {i}"),
    truth("{i} <= {i}"),
    truth("{i} >= {i}"),
    truth("{b} AND {b}"),
    truth("{b} OR {b}"),
    truth("NOT {b}"),
    truth("{i} IS NULL"),
    truth("{i} IS NOT NULL"),
    truth("{i} IS DISTINCT FROM {i}"),
    truth("{i} IS NOT DISTINCT FROM {i}"),
    truth("{i} BETWEEN {i} AND {i}"),
    truth("{i} NOT BETWEEN {i} AND {i}"),
    truth("{i} IN ({i}, {i})"),
    truth("{i} NOT IN ({i})"),
    truth("{s} LIKE {s}"),
    truth("{s} NOT LIKE {s} ESCAPE '!'"),
    truth("{i} = ANY (SELECT 2)"),
    truth("{i} < ALL (SELECT 3)"),
    value("{t} AT TIME ZONE {z}"),
];

const POSTGRES_ONLY: &[Form] = &[
    value("{i} ^ {i}"),
    value("{s} || {s}"),
    truth("{s} ~ {s}"),
    truth("{s} ~* {s}"),
    truth("{s} !~ {s}"),
    truth("{s} !~* {s}"),
    truth("{s} ILIKE {s}"),
    truth("{b} IS TRUE"),
    truth("{b} IS NOT TRUE"),
    truth("{b} IS FALSE"),
    truth("{b} IS NOT FALSE"),
    value("{i} :: text"),
    value("{s} :: int"),
];

const SQL_SERVER_ONLY: &[Form] = &[value("{i} & {i}"), value("{i} | {i}"), value("{i} ^ {i}"), value("~ {i}")];

struct Dice(u64);

impl Dice {
    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        from[((self.0 >> 33) as usize) % from.len()]
    }
}

/// Puts a value in every hole.
fn filled(kind: DbKind, template: &str, dice: &mut Dice) -> String {
    let postgres = kind == PG;
    let mut out = template.to_string();
    for hole in ["{i}", "{s}", "{b}", "{t}", "{z}"] {
        while let Some(at) = out.find(hole) {
            let pool: &[&str] = match hole {
                "{i}" => &["2", "3", "7", "1", "5", "0", "12", "NULL"],
                "{s}" => &["'a'", "'ab'", "'b'", "'%'", "'2'", "'true'", "'A'"],
                "{b}" if postgres => &["TRUE", "FALSE", "NULL"],
                "{b}" => &["(1 = 1)", "(1 = 2)", "(NULL = 1)"],
                "{t}" if postgres => &["TIMESTAMP '2026-03-01 10:00:00'", "TIMESTAMP '2026-07-01 23:30:00'"],
                "{t}" => &["CAST('2026-03-01 10:00:00' AS datetime2)", "CAST('2026-07-01 23:30:00' AS datetime2)"],
                _ if postgres => &["'UTC'", "'Asia/Kolkata'"],
                _ => &["'UTC'", "'India Standard Time'"],
            };
            out.replace_range(at..at + hole.len(), dice.pick(pool));
        }
    }
    out
}

/// Every operator, and every operator written without brackets in each operand place of every other.
fn mixtures(forms: &[&Form]) -> Vec<(String, bool)> {
    let mut all = Vec::new();
    for outer in forms {
        all.push((outer.text.to_string(), outer.truth));
        for (at, _) in outer.text.match_indices('{') {
            for inner in forms {
                all.push((format!("{}{}{}", &outer.text[..at], inner.text, &outer.text[at + 3..]), outer.truth));
            }
        }
    }
    all
}

fn select(kind: DbKind, expression: &str, truth: bool) -> String {
    if kind == MS && truth {
        format!("SELECT CASE WHEN {expression} THEN 1 WHEN NOT ({expression}) THEN 0 END")
    } else {
        format!("SELECT {expression}")
    }
}

/// What a server answers, without the words of an error.
fn verdict(answer: Result<Table, String>) -> Option<Vec<Vec<Option<String>>>> {
    answer.ok().map(|table| table.rows)
}

/// Where the documentation says the server binds differently from the parser: (written, how the server reads it).
const PG_READS: &[(&str, &str)] = &[
    ("- 2 ^ 2", "(- 2) ^ 2"),
    ("2 ^ 3 ^ 2", "(2 ^ 3) ^ 2"),
    ("2 * 3 ^ 2", "2 * (3 ^ 2)"),
    ("'a' ~ 'b' || 'c'", "('a' ~ 'b') || 'c'"),
    ("'1' || 2 + 3", "'1' || (2 + 3)"),
    ("1 + 2 * 3", "1 + (2 * 3)"),
    ("7 - 3 - 2", "(7 - 3) - 2"),
    ("TRUE OR TRUE AND FALSE", "TRUE OR (TRUE AND FALSE)"),
    ("NOT FALSE AND FALSE", "(NOT FALSE) AND FALSE"),
    ("NOT 1 = 2", "NOT (1 = 2)"),
    ("1 = 2 IS FALSE", "(1 = 2) IS FALSE"),
    ("FALSE = 1 BETWEEN 2 AND 3", "FALSE = (1 BETWEEN 2 AND 3)"),
    ("FALSE = 1 IN (2)", "FALSE = (1 IN (2))"),
    ("'x' || 'a' LIKE 'x%'", "('x' || 'a') LIKE 'x%'"),
    (
        "TIMESTAMP '2026-01-01 00:00' + INTERVAL '1 day' AT TIME ZONE 'UTC'",
        "TIMESTAMP '2026-01-01 00:00' + (INTERVAL '1 day' AT TIME ZONE 'UTC')",
    ),
    ("- '2' :: int", "- ('2' :: int)"),
];

const MS_READS: &[(&str, &str)] = &[
    ("1 & 2 + 3", "(1 & 2) + 3"),
    ("1 | 2 & 3", "(1 | 2) & 3"),
    ("1 | 2 ^ 3", "(1 | 2) ^ 3"),
    ("2 + 3 & 1", "(2 + 3) & 1"),
    ("1 + 2 * 3", "1 + (2 * 3)"),
    ("7 - 3 - 2", "(7 - 3) - 2"),
    ("~ 1 + 2", "(~ 1) + 2"),
    ("- 2 & 3", "(- 2) & 3"),
    ("- 2 | 1", "(- 2) | 1"),
    ("- 5 ^ 3", "(- 5) ^ 3"),
    ("CAST('2026-03-01' AS datetime) + 1 AT TIME ZONE 'UTC'", "(CAST('2026-03-01' AS datetime) + 1) AT TIME ZONE 'UTC'"),
];

#[tokio::test]
#[ignore = "about 4 minutes, needs both sample servers"]
async fn d_operator_order_on_the_server() {
    let mut wrong = Vec::new();
    for kind in BOTH {
        let Some(server) = server(kind).await else { continue };
        let allowed = allowed_from(kind, &server.read_only, &SHOP).await;
        let mut db = Session::open(&server.read_only, kind).await;

        let documented = if kind == PG { PG_READS } else { MS_READS };
        for (written, read) in documented {
            let bare = verdict(db.run(&format!("SELECT {written}")).await);
            let bracketed = verdict(db.run(&format!("SELECT {read}")).await);
            if bare != bracketed {
                wrong.push(format!("{}: the server does not read {written} as {read}: {bare:?} / {bracketed:?}", kind.id()));
            }
        }

        let own = if kind == PG { POSTGRES_ONLY } else { SQL_SERVER_ONLY };
        let forms: Vec<&Form> =
            COMMON.iter().chain(own).filter(|f| kind == PG || !["{s} :: int", "{i} :: text"].contains(&f.text)).collect();
        let mut dice = Dice(0x5EED);
        let (mut refused, mut valued, mut errors_only, mut compared) = (0, 0, 0, 0);
        let mixtures = mixtures(&forms);
        for (template, truth) in &mixtures {
            let (mut tries, mut answered, mut was_refused) = (0, 0, false);
            while tries < 24 && answered < 6 {
                tries += 1;
                let original = select(kind, &filled(kind, template, &mut dice), *truth);
                let Ok(printed) = guard(kind, &original, &allowed) else {
                    was_refused = true;
                    break;
                };
                let written = verdict(db.run(&original).await);
                let shown = verdict(db.run(&printed).await);
                compared += 1;
                if written.is_some() {
                    answered += 1;
                }
                if written != shown {
                    wrong.push(format!("{}: {original} -> {written:?}\n  {printed} -> {shown:?}", kind.id()));
                    break;
                }
            }
            match (was_refused, answered) {
                (true, _) => refused += 1,
                (false, 0) => errors_only += 1,
                _ => valued += 1,
            }
        }
        println!(
            "d) {}: {} documented readings checked; {} operator mixtures: {valued} read the same as printed, {refused} refused \
             by the guard, {errors_only} fail in both forms with every value tried ({compared} comparisons)",
            kind.id(),
            documented.len(),
            mixtures.len()
        );
    }
    let count = wrong.len();
    wrong.truncate(60);
    assert!(wrong.is_empty(), "{count} wrong:\n{}", wrong.join("\n"));
}

// ---------------------------------------------------------------- e: the probe list and every construct

/// Step 5's probe list and the constructs of `dbsc-guard/src/reparse.rs`, made to run on `shop`: joins have a
/// condition that keeps them small, and casts are given values that can be cast.
const PG_CONSTRUCTS: &[&str] = &[
    "SELECT ORD_HDR.o_id FROM Public.Ord_Hdr;",
    "SELECT c.c_city, round(sum(l.qty * l.rate * (1 - l.disc_pct / 100))::numeric, 2) AS sales FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id LEFT JOIN cust_mst c ON c.c_id = o.c_id WHERE o.sts <> 'C' AND o.o_dt >= date_trunc('month', current_date) - interval '1 month' GROUP BY c.c_city ORDER BY 2 DESC NULLS LAST",
    "SELECT c.a, c.b FROM cust_mst c(a, b)",
    "SELECT public.cust_mst.c_id, cust_mst.*, * FROM public.cust_mst",
    "SELECT x.c_nm FROM (SELECT c_nm FROM cust_mst UNION SELECT c_city FROM cust_mst) x",
    "SELECT g.g, d.d, t.n FROM generate_series(1, 2) g, generate_series(1, 2) AS d, generate_series(1, 2) t(n)",
    "SELECT l.qty FROM (ord_hdr o JOIN ord_ln l ON l.o_id = o.o_id)",
    "SELECT 2 * -1, 5 % 2, 2 ^ 3, c_id <> -1, c_nm ~* 'a', c_nm !~ 'b', 'a+-b', +c_id, NOT true FROM cust_mst",
    "SELECT * FROM cust_mst c, LATERAL (SELECT c.c_id AS x) l",
    "SELECT * FROM cust_mst c CROSS JOIN LATERAL (SELECT o_id FROM ord_hdr o WHERE o.c_id = c.c_id) l",
    "SELECT * FROM ord_hdr NATURAL JOIN ord_ln",
    "SELECT * FROM ord_hdr JOIN ord_ln USING (o_id)",
    "SELECT * FROM ord_hdr o RIGHT JOIN ord_ln l ON l.o_id = o.o_id FULL JOIN cust_mst c ON c.c_id = o.c_id",
    "SELECT DISTINCT ON (c_id) c_id, o_id FROM ord_hdr ORDER BY c_id, o_dt DESC NULLS FIRST, o_id LIMIT 10 OFFSET 2",
    "SELECT ALL c_id FROM ord_hdr ORDER BY c_id OFFSET 2 ROWS FETCH FIRST 5 ROWS WITH TIES",
    "SELECT DISTINCT c_id FROM ord_hdr",
    "(SELECT c_id FROM cust_mst ORDER BY 1 LIMIT 2) UNION ALL (SELECT c_id FROM ord_hdr) EXCEPT SELECT 1 INTERSECT SELECT 2",
    "SELECT 1 UNION SELECT 2 UNION SELECT 3",
    "SELECT 1 UNION (SELECT 2 UNION ALL SELECT 3)",
    "SELECT sts, count(*) FILTER (WHERE o_id > 1), sum(o_id) OVER w FROM ord_hdr GROUP BY sts, o_id HAVING count(*) > 0 WINDOW w AS (PARTITION BY sts ORDER BY o_id ROWS BETWEEN 1 PRECEDING AND UNBOUNDED FOLLOWING)",
    "SELECT sum(o_id) OVER (w RANGE CURRENT ROW), max(o_id) OVER (ORDER BY o_id GROUPS UNBOUNDED PRECEDING) FROM ord_hdr WINDOW w AS (ORDER BY o_id)",
    "SELECT sts, count(*) FROM ord_hdr GROUP BY ROLLUP (sts, o_id), CUBE ((sts, c_id), o_id) ORDER BY 1, 2 LIMIT 20",
    "SELECT sts, count(*) FROM ord_hdr GROUP BY GROUPING SETS ((sts, c_id), (sts), ())",
    "SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY o_id), mode() WITHIN GROUP (ORDER BY sts), count(ALL o_id) FROM ord_hdr",
    "SELECT make_interval(hours => 48), make_interval(days => c_id) FROM ord_hdr",
    "SELECT substring(c_nm from 1 for 2), substring(c_nm, 2), substring(c_nm for 3), position('a' in c_nm), overlay(c_nm placing 'x' from 1 for 2), extract(epoch from now()), ceil(c_id), floor(c_id) FROM cust_mst",
    "SELECT trim(c_nm), trim(both ' ' from c_nm), trim(leading from c_nm), trim(trailing 'x' from c_nm), trim('x' from c_nm), trim(c_nm, 'x') FROM cust_mst",
    "SELECT CAST(c_id AS int2), c_id::int8, c_id::float8, c_id::float(10), c_id::numeric(10), c_nm::varchar, c_nm::char(3), c_nm::text, 't'::boolean, o_dt::timestamp(3), o_dt::timestamptz, o_dt::timestamp with time zone, o_dt::timestamp::time, c_id::real, c_id::double precision, '1'::interval, o_dt::date, c_id::decimal(10,2) FROM cust_mst JOIN ord_hdr USING (c_id)",
    "SELECT DATE '2026-01-01', TIMESTAMP '2026-01-01 10:00', INTERVAL '1' DAY, INTERVAL '2 weeks', TRUE, FALSE, NULL, 1.5e-3, .5, 5.",
    "SELECT o_dt AT TIME ZONE 'UTC', (o_dt + INTERVAL '1 day') AT TIME ZONE 'UTC' FROM ord_hdr",
    "SELECT 1 FROM ord_hdr WHERE o_id IN (1, 2) AND c_id NOT IN (SELECT c_id FROM cust_mst) AND o_id NOT BETWEEN 1 AND 2 AND sts IS NOT NULL AND sts IS DISTINCT FROM 'a' AND sts IS NOT DISTINCT FROM 'b' AND sts NOT ILIKE 'a!%' ESCAPE '!' AND sts LIKE 'x' AND NOT EXISTS (SELECT 1) AND EXISTS (SELECT 1) AND NOT (NOT EXISTS (SELECT 1)) AND o_id = ANY (SELECT 1) AND o_id >= ALL (SELECT 2) OR ship_dt IS NULL",
    "SELECT (sts = 'N') IS NOT TRUE, CASE sts WHEN 'N' THEN 1 ELSE 2 END, CASE WHEN (SELECT 1) IS NULL THEN 'x' END, (SELECT max(o_id) FROM ord_hdr), ((SELECT 1)), coalesce((SELECT 1), 2), nullif(1, 2), greatest(1, 2), least(1, 2) FROM ord_hdr",
    "SELECT current_date, current_time, current_time(3), current_timestamp, localtime, localtimestamp",
    "SELECT left(c_nm, 1), right(c_nm, 1), lower(c_nm), upper(c_nm), replace(c_nm, 'a', 'b'), concat(c_nm, c_city), \"c_nm\" AS \"Na\"\"me\" FROM \"cust_mst\"",
    "WITH x (a) AS (SELECT c_id FROM cust_mst), y AS (SELECT a FROM x) SELECT y.a, x.a FROM y JOIN x ON x.a = y.a",
    "WITH x AS (SELECT c_id FROM cust_mst) SELECT * FROM (WITH x AS (SELECT c_id FROM x) SELECT * FROM x) q, x AS z",
    "SELECT * FROM (VALUES (1, 'a'), (2, 'b')) AS v(n, s)",
    "SELECT * FROM generate_series(DATE '2026-01-01', current_date, INTERVAL '1 month') AS g",
    "SELECT generate_series(1, 3)",
];

const MS_CONSTRUCTS: &[&str] = &[
    // The probe list.
    "SELECT TOP (10) PERCENT WITH TIES c_id FROM cust_mst ORDER BY c_id",
    "SELECT c_id FROM cust_mst ORDER BY c_id OFFSET 5 ROWS FETCH NEXT 10 ROWS ONLY",
    "SELECT c.c_id, x.n FROM cust_mst c CROSS APPLY (SELECT COUNT(*) AS n FROM ord_hdr o WHERE o.c_id = c.c_id) x",
    "SELECT c.c_id, x.o_id FROM cust_mst c OUTER APPLY (SELECT TOP 1 o_id FROM ord_hdr o WHERE o.c_id = c.c_id ORDER BY o_dt DESC, o_id) AS x",
    "SELECT CONVERT(varchar(10), o_dt, 120) FROM ord_hdr",
    "SELECT TRY_CAST(sts AS int) FROM ord_hdr",
    "SELECT IIF(sts = 'C', 1, 0) FROM ord_hdr",
    "SELECT DATEADD(month, -1, o_dt) FROM ord_hdr",
    "SELECT DATEDIFF(dd, o_dt, ship_dt) FROM ord_hdr",
    "SELECT DATEPART(quarter, o_dt) FROM ord_hdr",
    "SELECT c_id FROM cust_mst WHERE c_nm = N'Zoë''s'",
    "SELECT total = qty * rate FROM ord_ln",
    "SELECT SUM(qty) OVER (PARTITION BY p_id ORDER BY o_id ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW), AVG(rate) OVER (ORDER BY o_id RANGE UNBOUNDED PRECEDING), MIN(qty) OVER (ORDER BY o_id, p_id ROWS BETWEEN 2 PRECEDING AND 1 FOLLOWING) FROM ord_ln",
    "SELECT STRING_AGG(CAST(c_nm AS nvarchar(60)), ', ') WITHIN GROUP (ORDER BY c_nm), PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY c_id) OVER () FROM cust_mst GROUP BY c_id",
    "SELECT CAST(o_dt AS datetime2) AT TIME ZONE 'India Standard Time' FROM ord_hdr",
    "SELECT value FROM generate_series(1, 12)",
    // The constructs of reparse.rs.
    "SELECT TOP 5 c.c_city, CAST(SUM(l.qty * l.rate * (1 - l.disc_pct / 100.0)) AS decimal(12,2)) AS sales FROM dbo.ord_ln l INNER JOIN ord_hdr o ON o.o_id = l.o_id LEFT JOIN CUST_MST c ON c.c_id = o.c_id WHERE o.sts <> 'C' AND o.o_dt >= DATEADD(month, DATEDIFF(month, 0, GETDATE()) - 1, 0) GROUP BY c.c_city ORDER BY sales DESC",
    "SELECT DISTINCT TOP (5) PERCENT WITH TIES c_id FROM ord_hdr ORDER BY c_id ASC",
    "SELECT c_id FROM ord_hdr ORDER BY c_id OFFSET 1 ROWS FETCH NEXT 2 ROWS ONLY",
    "SELECT [c_id] AS [a]]b], 'x' AS 'y z', total = o_id, \"sts\" FROM [dbo].[ord_hdr] AS [o]",
    "SELECT c.c_id, x.n, g.value FROM cust_mst c CROSS APPLY (SELECT COUNT(*) AS n FROM ord_hdr o WHERE o.c_id = c.c_id) x OUTER APPLY GENERATE_SERIES(1, 3) g",
    "SELECT CONVERT(varchar(10), o_dt, 120), TRY_CONVERT(int, sts), CONVERT(date, o_dt), TRY_CAST(sts AS int), IIF(sts = 'C', 1, 0), CHOOSE(1, 'a', 'b') FROM ord_hdr",
    "SELECT DATEADD(month, -1, o_dt), DATEDIFF(dd, o_dt, ship_dt), DATEDIFF_BIG(ss, o_dt, ship_dt), DATEPART(quarter, o_dt), DATENAME(month, o_dt), DATETRUNC(week, o_dt), DATE_BUCKET(week, 1, o_dt), EOMONTH(o_dt) FROM ord_hdr",
    "SELECT CAST(o_id % 200 AS tinyint), CAST(o_id AS smallint), CAST(o_id AS bigint), CAST(o_id AS numeric), CAST(o_id AS float(53)), CAST(o_id AS real), CAST(o_id AS money), CAST(o_id AS smallmoney), CAST(o_id AS bit), CAST(sts AS nvarchar(20)), CAST(sts AS nchar(3)), CAST(sts AS char), CAST(NULL AS uniqueidentifier), CAST(o_dt AS datetime), CAST(o_dt AS datetime2(3)), CAST(o_dt AS smalldatetime), CAST(o_dt AS datetimeoffset), CAST(CAST(o_dt AS datetime2) AS time(3)), CAST(o_dt AS date) FROM ord_hdr",
    "SELECT N'Zoë''s', 'a''b', ~1, 1 & 2, 1 | 2, 1 ^ 2, 1 % 2, -1, +1, 1.5e3",
    "SELECT SUM(qty) OVER (PARTITION BY p_id ORDER BY o_id ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW), ROW_NUMBER() OVER (ORDER BY o_id, p_id), LAG(qty, 1, 0) OVER (ORDER BY o_id, p_id) FROM ord_ln",
    "SELECT STRING_AGG(CAST(c_nm AS nvarchar(60)), ', ') WITHIN GROUP (ORDER BY c_nm DESC), PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY c_id) OVER (PARTITION BY c_city) FROM cust_mst GROUP BY c_city, c_id",
    "SELECT CAST(o_dt AS datetime2) AT TIME ZONE 'India Standard Time', CURRENT_TIMESTAMP, SYSDATETIMEOFFSET() FROM ord_hdr",
    // The corpus statement the server rejects on a `date` column, made to run.
    "SELECT DATETRUNC(month, o_dt), DATE_BUCKET(week, 1, o_dt), SYSUTCDATETIME(), SYSDATETIMEOFFSET(), DATETIMEFROMPARTS(2026,1,1,0,0,0,0), DATETIME2FROMPARTS(2026,1,1,0,0,0,0,0), CAST(o_dt AS datetime2) AT TIME ZONE 'UTC' FROM ord_hdr",
    "SELECT c_nm, COUNT_BIG(*), SUM(DISTINCT c_id), COUNT(ALL c_id) FROM cust_mst GROUP BY ROLLUP(c_nm), CUBE(c_city, c_id)",
    "SELECT SUBSTRING(c_nm, 1, 2), TRIM(c_nm), TRIM(LEADING 'x' FROM c_nm), TRIM('x' FROM c_nm), LEFT(c_nm, 1), RIGHT(c_nm, 1), CEILING(c_id), FLOOR(c_id), LEN(c_nm), CHARINDEX('a', c_nm), STUFF(c_nm, 1, 1, 'z'), STR(c_id, 10), CHAR(65), NCHAR(65), COALESCE(c_nm, ''), NULLIF(c_nm, ''), ISNULL(c_nm, ''), [dbo].[cust_mst].c_id FROM dbo.cust_mst",
    "SELECT g.value FROM GENERATE_SERIES(1, 12) AS g",
    "SELECT * FROM (VALUES (1), (2)) AS v(n)",
    "WITH Mine(a) AS (SELECT c_id FROM cust_mst) SELECT mine.a, z.a FROM MINE JOIN Mine z ON z.a = mine.a",
    "SELECT 1 FROM ord_hdr o WHERE EXISTS (SELECT 1 FROM ord_ln l WHERE l.o_id = o.o_id) AND o_id > ALL (SELECT 0) AND sts NOT LIKE 'a[%]' AND o_id BETWEEN 1 AND 2 AND ship_dt IS NOT NULL AND sts IS DISTINCT FROM 'x'",
    "(SELECT TOP 1 c_id FROM cust_mst) UNION ALL SELECT c_id FROM ord_hdr ORDER BY c_id",
];

#[tokio::test]
#[ignore = "about 4 minutes, needs both sample servers"]
async fn e_the_probe_list_and_every_construct_are_accepted() {
    let mut wrong = Vec::new();
    for (kind, statements) in [(PG, PG_CONSTRUCTS), (MS, MS_CONSTRUCTS)] {
        let Some(server) = server(kind).await else { continue };
        let allowed = allowed_from(kind, &server.read_only, &SHOP).await;
        let mut db = Session::open(&server.read_only, kind).await;
        let statements: Vec<String> = statements.iter().map(|s| s.to_string()).collect();
        wrong.extend(compare_all(&mut db, kind, &allowed, "e) constructs", &statements).await);
    }
    nothing_wrong(&wrong);
}

// ---------------------------------------------------------------- f: STRING_AGG past 8,000 bytes

/// The printed `STRING_AGG` takes `nvarchar(4000)`, whose result is `nvarchar(4000)`: what does the server do with a
/// longer group? Also records how the added cast changes a `varchar` column.
#[tokio::test]
#[ignore = "about 4 minutes, needs both sample servers"]
async fn f_sql_server_string_agg_past_8000_bytes() {
    let Some(server) = server(MS).await else { return };
    let allowed = allowed_from(MS, &server.read_only, &SHOP).await;
    let mut db = Session::open(&server.read_only, MS).await;
    let series =
        |rows: u32| format!("SELECT STRING_AGG(CAST(N'0123456789' AS nvarchar(10)), N'') AS s FROM GENERATE_SERIES(1, {rows})");
    let thousand = format!("'{}'", "x".repeat(1_000));
    let one_long_value = format!("SELECT STRING_AGG(CONCAT({}), ',') AS s", [thousand.as_str(); 5].join(", "));
    for (what, original) in [
        ("8,000 bytes in one group", series(400)),
        ("8,020 bytes in one group", series(401)),
        ("a column over 8,000 bytes", "SELECT STRING_AGG(a.c_nm, ',') AS s FROM cust_mst a, cust_mst b".to_string()),
        ("one value of 5,000 characters", one_long_value),
    ] {
        let printed = guard(MS, &original, &allowed).expect(what);
        let answer = db.run(&printed).await;
        match &answer {
            Ok(table) => {
                let length = table.rows[0][0].as_deref().map_or(0, |text| text.chars().count());
                println!("f) {what}: {length} characters returned");
                assert!(length <= 4_000, "{what}: {length}");
            }
            Err(error) => println!("f) {what}: error {error}"),
        }
    }

    let original = "SELECT STRING_AGG(c_nm, ', ') WITHIN GROUP (ORDER BY c_id) AS s FROM cust_mst";
    let printed = guard(MS, original, &allowed).expect(original);
    let (written, shown) = (db.must(original).await, db.must(&printed).await);
    println!("f) a varchar column: written gives {:?}, printed gives {:?}", written.columns, shown.columns);
    assert_eq!(written.rows, shown.rows);
    for constant in [
        "SELECT LEN(REPLACE(N'\u{df}', N'ss', N'abcdef'))",
        "SELECT LEN(REPLACE(N'\u{e6}', N'ae', N'abcdef'))",
        "SELECT LEN(REPLACE('\u{df}', 'ss', 'abcdef'))",
    ] {
        println!("f) {constant}: {:?}", db.run(constant).await.map(|table| table.rows));
    }
}

// ---------------------------------------------------------------- g: || and numbers read from text (re-check A2)

/// Where the printed text means something else than the original by design: a `numeric` read from anything that is
/// not a number is sized. (original, its answer, the printed text's answer)
const SIZED: &[(&str, &str, &str)] = &[
    ("SELECT CAST(c_txt AS numeric) FROM things", "1.5", "1.5000000000"),
    ("SELECT c_txt::decimal FROM things", "1.5", "1.5000000000"),
    ("SELECT numeric '2.50'", "2.50", "2.5000000000"),
    ("SELECT CAST(x AS numeric) FROM (SELECT c_id AS x FROM things) s", "1", "1.0000000000"),
];

/// Short texts that are numbers of 100,001 digits: the server answers the original and refuses the printed text.
/// Only one value of each, as small as the report ran.
const HUGE: &[&str] = &[
    "reverse('000001e1')",
    "'1e' || '100000'",
    "translate('1x100000', 'x', 'e')",
    "substring('z1e100000', 2)",
    "concat('1', chr(101), '100000')",
    "c_big",
];

/// `||` on values that are not an array or JSON, and numbers that need no size: the same answer as written.
const UNCHANGED: &[&str] = &[
    "SELECT c_txt || c_txt, c_id || c_txt, c_txt || c_id, c_ok || c_txt, c_txt || c_ok, c_ch || c_txt, c_day || c_txt FROM things",
    "SELECT c_at || c_txt, price || c_txt, ratio || c_txt, c_txt || NULL, 'a' || 'b' || c_id, CAST(tags AS text) || c_txt FROM things",
    "SELECT CAST(c_id AS numeric) / 3, price::numeric, CAST(ratio AS numeric), CAST(big * price + c_id AS numeric) FROM things",
    "SELECT round(sum(price)::numeric, 2), CAST(count(*) AS numeric), CAST(length(c_txt) AS numeric) FROM things GROUP BY c_txt",
    "SELECT CAST(c_txt AS numeric(10,2)), to_number(c_txt, '99D9') FROM things",
];

const THINGS: &str = "CREATE TABLE things (c_id int, big bigint, price numeric(10,2), ratio double precision, c_txt text, \
    c_big text, c_ch char(4), c_ok boolean, c_day date, c_at timestamp, tags text[], names varchar(20)[], doc jsonb, \
    raw json); INSERT INTO things VALUES (1, 2, 3.50, 0.25, '1.5', '1e100000', 'ab', true, '2026-01-02', \
    '2026-01-02 03:04:05', ARRAY['a','b\"c'], ARRAY['x'], '{\"a\":1}', '[1]')";

#[tokio::test]
#[ignore = "needs the PostgreSQL sample server"]
async fn g_postgres_pipes_and_numbers_from_text() {
    let Some(server) = server(PG).await else { return };
    let setup = [THINGS, "GRANT SELECT ON ALL TABLES IN SCHEMA public TO dbsc_ro"];
    in_truth_database(&server, "a2", "", &setup, async |reader| {
        // The types are the server's own words, read as the workspace reads them.
        let allowed = allowed_from(PG, &reader, &["things"]).await;
        let mut db = Session::open(&reader, PG).await;
        let unchanged: Vec<String> = UNCHANGED.iter().map(|sql| sql.to_string()).collect();
        let mut wrong = compare_all(&mut db, PG, &allowed, "g) unchanged", &unchanged).await;

        for operands in ["tags || 'a'", "names || c_txt", "doc || '{}'", "raw || c_txt", "coalesce(tags, '{}') || c_txt"] {
            let refused = format!("SELECT {operands} FROM things");
            match guard(PG, &refused, &allowed) {
                Err(reason) if reason.contains("array or JSON") => {}
                other => wrong.push(format!("{refused}: {other:?}")),
            }
        }

        for (original, written, shown) in SIZED {
            let printed = guard(PG, original, &allowed).expect(original);
            assert!(printed.contains("(38,10) )"), "{printed}");
            let (a, b) = (db.must(original).await, db.must(&printed).await);
            assert_eq!(a.columns, b.columns, "{original}");
            let value = |table: &Table| table.rows[0][0].clone();
            assert_eq!(value(&a).as_deref(), Some(*written), "{original}");
            assert_eq!(value(&b).as_deref(), Some(*shown), "{printed}");
            println!("g) differs by design: {original} -> {written}; printed -> {shown}");
        }

        for text in HUGE {
            let original = format!("SELECT length(CAST(CAST({text} AS numeric) AS text)) FROM things");
            let printed = guard(PG, &original, &allowed).expect(&original);
            let length = db.must(&original).await.rows[0][0].clone();
            assert_eq!(length.as_deref(), Some("100001"), "{original}");
            match db.run(&printed).await {
                Err(error) if error.starts_with("22003") => println!("g) {text}: written 100001, printed {error}"),
                other => wrong.push(format!("{printed}: {other:?}")),
            }
        }
        nothing_wrong(&wrong);
    })
    .await;
    none_left(&server).await;
}

// ---------------------------------------------------------------- h: a written text never takes a column's type

/// Security re-check A3, C-3: one row with every column type of the report's table, and the ordinary ones.
const TYPED: &str = "CREATE TYPE mood AS ENUM ('open', 'closed'); CREATE TYPE pair AS (a numeric, b numeric); \
    CREATE DOMAIN amount_doc AS jsonb; CREATE TABLE typed (c_id int, qty numeric(10,2), c_day date, seen_at timestamp, \
    zoned timestamptz, c_txt text, uid uuid, st mood, yes boolean, jb jsonb, dm amount_doc, nums numeric[], \
    sized numeric(10,2)[], rng numrange, mrng nummultirange, comp pair); \
    INSERT INTO typed VALUES (1, 2.50, '2026-01-31', '2026-01-31 10:00', '2026-01-31 10:00+00', 'open', \
    'a0000000-0000-0000-0000-000000000001', 'open', true, '{}', '{}', '{1}', '{1}', '[1,2]', '{[1,2]}', '(1,2)')";

/// The ordinary forms with a written text that have to keep working.
const TEXTS_THAT_WORK: &[&str] = &[
    "SELECT c_id FROM typed WHERE c_day = '2026-01-31'",
    "SELECT c_id FROM typed WHERE c_day BETWEEN '2026-01-01' AND '2026-02-01' AND c_day IN ('2026-01-31', '2026-02-01')",
    "SELECT c_id FROM typed WHERE seen_at >= '2026-01-31 10:00' AND '2026-02-01' > seen_at",
    "SELECT c_id FROM typed WHERE zoned = '2026-01-31 10:00+00' AND date_trunc('month', c_day) = '2026-01-01'",
    "SELECT c_id FROM typed WHERE c_txt LIKE 'op%' AND c_txt IN ('open', 'x') AND c_txt IS DISTINCT FROM 'x'",
    "SELECT c_id FROM typed WHERE c_id = '1' AND qty > '2.4' AND qty IN ('2.50', '3') AND qty * 2 = '5'",
    "SELECT c_id FROM typed WHERE uid = 'a0000000-0000-0000-0000-000000000001' AND yes = 't'",
    "SELECT c_id, st FROM typed WHERE st = 'open' AND st IN ('open', 'closed') AND st <> 'closed'",
    "SELECT CASE st WHEN 'open' THEN 'yes' ELSE 'no' END, coalesce(CAST(st AS text), 'none') FROM typed",
    "SELECT CASE WHEN c_id = 1 THEN c_txt ELSE 'none' END, coalesce(c_txt, 'none'), greatest(c_txt, 'a') FROM typed",
    "SELECT coalesce(c_day, '2026-01-01'), CASE WHEN c_id = 0 THEN seen_at ELSE '2026-01-01' END, nullif(qty, '0') FROM typed",
    "SELECT 'a', 'b' AS x, c_txt || 'x', date '2026-01-31', interval '1 day', varchar(2) 'abc' FROM typed",
    "SELECT c_day FROM typed UNION SELECT '2026-02-01' ORDER BY 1",
    "SELECT d, n FROM (VALUES (DATE '2026-01-01', 1), ('2026-02-01', '2')) v(d, n) ORDER BY d",
    "WITH x AS (SELECT c_day AS d, st FROM typed) SELECT st FROM x WHERE d <= '2026-12-31' AND st = 'open'",
    "SELECT g FROM generate_series('2026-01-01', '2026-03-01', INTERVAL '1 month') AS g",
    "SELECT c_id FROM typed WHERE c_day IN (SELECT DATE '2026-01-31') AND max_day IS NULL",
];

/// The report's table: column, literal, and the length the server answered for it as written. `None`: larger than the
/// sizes this test may run, so only the refusals are checked.
const C3: &[(&str, &str, Option<&str>)] = &[
    ("jb", "'[1e100000]'", Some("100003")),
    ("jb", "'{\"a\":1e100000}'", Some("100008")),
    ("jb", "'[1e100000,1e100000,1e100000]'", None),
    ("dm", "'[1e100000]'", Some("100003")),
    ("nums", "'{1e100000}'", Some("100003")),
    ("sized", "'{1e100000}'", None),
    ("rng", "'[1e100000,1e100001]'", None),
    ("mrng", "'{[1e100000,1e100001]}'", None),
    ("comp", "'(1e100000,1e100000)'", None),
    ("comp", "'(1\"e\"100000,)'", Some("100004")),
];

#[tokio::test]
#[ignore = "needs the PostgreSQL sample server"]
async fn h_postgres_r3196_c3_a_written_text_keeps_its_own_type() {
    let Some(server) = server(PG).await else { return };
    let setup = [TYPED, "GRANT SELECT ON ALL TABLES IN SCHEMA public TO dbsc_ro"];
    in_truth_database(&server, "c3", "", &setup, async |reader| {
        let allowed = allowed_from(PG, &reader, &["typed"]).await;
        let mut db = Session::open(&reader, PG).await;
        let mut wrong = Vec::new();

        let mut works: Vec<String> = TEXTS_THAT_WORK.iter().map(|sql| sql.to_string()).collect();
        // The last one has no such column: it stays out of the comparison.
        let last = works.pop().expect("one").replace(" AND max_day IS NULL", "");
        works.push(last);
        for sql in &works {
            db.must(sql).await;
        }
        wrong.extend(compare_all(&mut db, PG, &allowed, "h) written texts", &works).await);

        // A guard that does not know the types: only the server stands between the text and the column's type.
        let blind = AllowedObjects { types: HashMap::new(), ..allowed.clone() };
        for (column, text, length) in C3 {
            let written = format!("SELECT length(concat(CASE WHEN c_id = 0 THEN {column} ELSE {text} END)) FROM typed");
            if let Some(length) = length {
                assert_eq!(db.must(&written).await.rows[0][0].as_deref(), Some(*length), "{written}");
            }
            for sql in [
                written.clone(),
                format!("SELECT length(concat(coalesce(NULLIF({column}, {column}), {text}))) FROM typed"),
                format!("SELECT length(concat(greatest({column}, {text}))) FROM typed"),
            ] {
                let Err(reason) = guard(PG, &sql, &allowed) else {
                    wrong.push(format!("the guard allowed {sql}"));
                    continue;
                };
                match guard(PG, &sql, &blind) {
                    Ok(printed) => match db.run(&printed).await {
                        Err(error) => println!("h) {column} {text}: guard: {reason}\n     without types: {error}"),
                        Ok(table) => wrong.push(format!("answered {:?}: {printed}", table.rows)),
                    },
                    Err(other) => println!("h) {column} {text}: guard: {reason}\n     without types, guard: {other}"),
                }
            }
        }
        nothing_wrong(&wrong);
    })
    .await;
    none_left(&server).await;
}

// ---------------------------------------------------------------- i: the reference SQL of the sample question sets

/// Every ```sql block of a question file.
fn reference_sql(file: &str) -> Vec<String> {
    let path = format!("{}/../../samples/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).expect("question file");
    text.split("```sql\n").skip(1).map(|block| block.split("```").next().expect("block").trim().to_string()).collect()
}

#[tokio::test]
#[ignore = "needs the PostgreSQL sample server, reads shop and bigshop"]
async fn i_postgres_reference_sql_as_written_and_as_printed() {
    let Some(server) = server(PG).await else { return };
    let sets: [(&str, &[&str]); 2] =
        [("shop", &["shop/questions.md"]), ("bigshop", &["bigshop/questions.md", "bigshop/questions-easy.md"])];
    let mut printed_only = Vec::new();
    for (database, files) in sets {
        let secret = ConnectionSecret { database: database.to_string(), ..server.read_only.clone() };
        let model = PostgresDatabase::new(GuardLimits::default()).introspect(&secret).await.expect("introspection");
        let names: Vec<&str> = model.tables.iter().map(|table| table.name.as_str()).collect();
        let allowed = allowed_from(PG, &secret, &names).await;
        let mut db = Session::open(&secret, PG).await;
        for file in files {
            let statements = reference_sql(file);
            let (mut refused, mut failed, mut differ, mut same) = (0, 0, 0, 0);
            for original in &statements {
                let printed = match guard(PG, original, &allowed) {
                    Ok(printed) => printed,
                    Err(reason) => {
                        refused += 1;
                        println!("i) {file}: refused: {reason}\n     {original}");
                        continue;
                    }
                };
                match same_answer(&mut db, PG, original, &printed).await {
                    Ok(_) => same += 1,
                    Err(what) if what.starts_with("the printed failed") => {
                        failed += 1;
                        printed_only.push(what);
                    }
                    Err(what) => {
                        differ += 1;
                        println!("i) {file}: {what}");
                    }
                }
            }
            println!(
                "i) {file}: {} statements: {same} same, {refused} refused by the guard, {failed} fail only as printed, \
                 {differ} other differences",
                statements.len()
            );
        }
    }
    nothing_wrong(&printed_only);
}

// ---------------------------------------------------------------- r3216: the fences (re-check A5, H-4 and L-5)

/// Small ordinary forms whose sub-query or WITH query is printed with a fence, or ends in an OFFSET already.
const FENCED: [&str; 10] = [
    "SELECT s.n FROM (SELECT c_id + 1 AS n FROM cust_mst) AS s ORDER BY s.n",
    "SELECT s.n || s.n AS twice FROM (SELECT upper(c_nm) || c_city AS n FROM cust_mst) AS s",
    "WITH w AS (SELECT c_id + 1 AS n FROM cust_mst) SELECT a.n + b.n AS two FROM w a JOIN w b ON a.n = b.n",
    "SELECT c.c_id, l.y FROM cust_mst c CROSS JOIN LATERAL (SELECT c.c_id + 1 AS y) AS l ORDER BY c.c_id",
    "SELECT v.a + v.a AS twice FROM (VALUES (1 + 1)) AS v(a)",
    "SELECT u.a + u.a AS twice FROM (SELECT c_id AS a FROM cust_mst UNION ALL SELECT o_id FROM ord_hdr) AS u",
    "SELECT s.n FROM (SELECT c_id + 1 AS n FROM cust_mst ORDER BY c_id) AS s WHERE s.n < 9",
    "SELECT s.n FROM ((SELECT c_id + 1 AS n FROM cust_mst ORDER BY c_id OFFSET 90)) AS s",
    "SELECT s.sts, s.n FROM (SELECT sts, count(*) AS n FROM ord_hdr GROUP BY sts) AS s WHERE s.sts <> 'C'",
    // A set operation under IN.
    "SELECT o_id FROM ord_hdr WHERE o_id IN (SELECT o_id FROM ord_ln UNION ALL SELECT o_id FROM ord_hdr) ORDER BY o_id",
];

/// The reviewer's form (a) at four levels, 10,000 copies: the largest of its family that is ever run here.
fn form_a_at_four_levels() -> String {
    let ten = ["x"; 10].join("+");
    let series = "SELECT CAST(g AS integer) AS x FROM generate_series(1,1) AS g".to_string();
    (0..4).fold(series, |inner, i| format!("SELECT {ten} AS x FROM ({inner}) AS s{i}"))
}

#[tokio::test]
#[ignore = "needs the PostgreSQL sample server"]
async fn r3216_the_fenced_forms_answer_as_written() {
    let Some(server) = server(PG).await else { return };
    let allowed = allowed_from(PG, &server.read_only, &SHOP).await;
    let mut db = Session::open(&server.read_only, PG).await;
    let form = form_a_at_four_levels();
    let statements: Vec<String> = FENCED.iter().map(|sql| sql.to_string()).chain([form.clone()]).collect();
    for original in &statements {
        let printed = guard(PG, original, &allowed).expect(original);
        assert!(printed.contains("OFFSET") || printed.contains("AS MATERIALIZED"), "{printed}");
    }
    nothing_wrong(&compare_all(&mut db, PG, &allowed, "r3216) fenced", &statements).await);

    let printed = guard(PG, &form, &allowed).expect("form (a)");
    assert_eq!(db.must(&printed).await.rows, vec![vec![Some("10000".to_string())]]);
    // The planner's memory, where the server can tell it (PostgreSQL 17).
    match db.run(&format!("EXPLAIN (MEMORY) {printed}")).await {
        Ok(plan) => {
            let lines: Vec<String> = plan.rows.iter().filter_map(|row| row[0].clone()).collect();
            println!("r3216) form (a), 4 levels, as printed:\n{}", lines.join("\n"));
        }
        Err(error) => println!("r3216) form (a) answers; planning memory not told: {error}"),
    }

    // L-5: a text beside values of a date and of a timestamp. The same rows, or the server refuses; never others.
    let union = "(SELECT o_dt AS v, o_dt AS d FROM ord_hdr UNION ALL \
                 SELECT CAST(o_dt AS timestamp) + INTERVAL '10 hour', o_dt FROM ord_hdr) AS u";
    for original in [
        format!("SELECT u.v FROM {union} WHERE u.v IN (u.d, '2024-01-31 10:00')"),
        format!("SELECT u.v FROM {union} WHERE u.v BETWEEN '2024-01-31 10:00' AND u.d"),
        "SELECT '2024-01-31 10:00' AS v, o_dt FROM ord_hdr UNION ALL \
         SELECT CAST(o_dt AS timestamp) + INTERVAL '0 day', o_dt FROM ord_hdr"
            .to_string(),
    ] {
        let printed = guard(PG, &original, &allowed).expect(&original);
        match same_answer(&mut db, PG, &original, &printed).await {
            Ok(compared) => println!("r3216) L-5: the same {} rows: {original}", compared.rows),
            Err(what) => {
                assert!(what.starts_with("the printed failed"), "{what}");
                println!("r3216) L-5: the server refuses the printed text: {original}");
            }
        }
    }
}

// ---------------------------------------------------------------- j: a table with a hidden column (ADR 0004, M3 b)

/// `cust_mst.c_seg` is hidden; `ord_hdr.c_seg` is a number of the same name and stays offered.
const HIDDEN: [&str; 2] = [
    "CREATE TABLE cust_mst (c_id int PRIMARY KEY, c_nm varchar(60), c_city varchar(40), c_seg varchar(10)); \
     INSERT INTO cust_mst VALUES (1, 'a', 'x', 'gold'), (2, 'b', 'y', 'iron'), (3, 'c', 'x', NULL)",
    "CREATE TABLE ord_hdr (o_id int, c_id int, c_seg int); INSERT INTO ord_hdr VALUES (10, 1, 7), (11, 1, 8), (12, 3, 9)",
];

#[tokio::test]
#[ignore = "needs both sample servers"]
async fn j_a_table_with_a_hidden_column_answers_as_one_without_it() {
    for kind in BOTH {
        let Some(server) = server(kind).await else { continue };
        let mut setup = HIDDEN.to_vec();
        setup.push(if kind == PG {
            "GRANT SELECT ON ALL TABLES IN SCHEMA public TO dbsc_ro"
        } else {
            "CREATE USER dbsc_ro FOR LOGIN dbsc_ro; GRANT SELECT ON SCHEMA::dbo TO dbsc_ro"
        });
        in_truth_database(&server, "hidden", "", &setup, async |reader| {
            let mut allowed = allowed_from(kind, &reader, &["cust_mst", "ord_hdr"]).await;
            let cust = format!("{}.cust_mst", if kind == PG { "public" } else { "dbo" });
            allowed.catalog = allowed.columns.clone().expect("columns");
            allowed.columns.as_mut().expect("columns").get_mut(&cust).expect("cust_mst").retain(|c| c != "c_seg");
            let mut db = Session::open(&reader, kind).await;
            let mut wrong = Vec::new();

            // The statement, and what it means: written with the visible columns named.
            let mut pairs: Vec<(&str, &str)> = [
                "SELECT c_id, c_nm FROM cust_mst WHERE c_city = 'x' ORDER BY c_id",
                "SELECT c.c_nm, o.o_id FROM cust_mst c JOIN ord_hdr o ON o.c_id = c.c_id",
                "SELECT c_nm, c_id, count(*) FROM cust_mst GROUP BY c_id, c_nm, c_city",
                "SELECT c_city, count(*) FROM cust_mst GROUP BY c_city HAVING count(*) > 1",
                "SELECT c_nm FROM cust_mst UNION SELECT c_city FROM cust_mst",
            ]
            .map(|sql| (sql, sql))
            .to_vec();
            pairs.extend([
                ("SELECT * FROM cust_mst", "SELECT c_id, c_nm, c_city FROM cust_mst"),
                ("SELECT c.* FROM cust_mst c", "SELECT c_id, c_nm, c_city FROM cust_mst"),
                ("WITH w AS (SELECT * FROM cust_mst) SELECT * FROM w", "SELECT c_id, c_nm, c_city FROM cust_mst"),
                (
                    "SELECT * FROM ord_hdr o JOIN cust_mst c ON c.c_id = o.c_id",
                    "SELECT o.o_id, o.c_id, o.c_seg, c.c_id, c.c_nm, c.c_city FROM ord_hdr o JOIN cust_mst c ON c.c_id = o.c_id",
                ),
                // As written on the whole table this would read cust_mst.c_seg; here the only c_seg is the order's.
                (
                    "SELECT (SELECT CAST(c_seg AS numeric) FROM (SELECT * FROM cust_mst WHERE cust_mst.c_id = 1) d) AS n \
                     FROM ord_hdr",
                    "SELECT CAST(c_seg AS numeric) AS n FROM ord_hdr",
                ),
            ]);
            if kind == PG {
                pairs.push((
                    "SELECT * FROM ord_hdr JOIN cust_mst USING (c_id)",
                    "SELECT c_id, o.o_id, o.c_seg, c.c_nm, c.c_city FROM ord_hdr o JOIN cust_mst c USING (c_id)",
                ));
            }
            for (sql, meant) in &pairs {
                match guard(kind, sql, &allowed) {
                    Err(reason) => wrong.push(format!("refused: {reason}\n  {sql}")),
                    Ok(printed) => match same_answer(&mut db, kind, meant, &printed).await {
                        Ok(compared) => println!("j) {} same ({} rows): {sql}", kind.id(), compared.rows),
                        Err(what) => wrong.push(what),
                    },
                }
            }

            // The ADR's limit: the sub-query has no key, so grouping by the key alone does not cover the other columns.
            let by_key = "SELECT c_id, c_nm FROM cust_mst GROUP BY c_id";
            let printed = guard(kind, by_key, &allowed).expect(by_key);
            let answer = db.run(&printed).await.expect_err("grouped by the key alone");
            println!(
                "j) {} by the key alone: as written {:?}; printed: {answer}",
                kind.id(),
                db.run(by_key).await.map(|_| "rows")
            );
            let code = if kind == PG { "42803" } else { "8120" };
            assert!(answer.starts_with(code), "{answer}");
            nothing_wrong(&wrong);
        })
        .await;
        none_left(&server).await;
    }
}
