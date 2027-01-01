use dbsc_core::{Store, rusqlite};

const TABLES: [&str; 13] = [
    "app_settings",
    "audit_log",
    "catalog",
    "cloud_calls",
    "connections",
    "conversations",
    "deleted_workspaces",
    "examples",
    "knowledge",
    "messages",
    "sources",
    "users",
    "workspaces",
];

fn tables(db: &rusqlite::Connection) -> Vec<String> {
    db.prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn opening_makes_the_folder_and_the_schema_and_can_be_repeated() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("a/data");
    Store::open(&data).unwrap();
    let db = Store::open(&data).unwrap().connect().unwrap();
    assert_eq!(tables(&db), TABLES);
    assert!(data.join("app.db").is_file());
    let mode: String = db.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
    assert_eq!(mode, "wal");
}

#[test]
fn every_connection_enforces_foreign_keys() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::open(dir.path()).unwrap().connect().unwrap();
    let orphan = db.execute("INSERT INTO workspaces(user_id, name, settings_json, created_at) VALUES(99, 'w', '{}', '')", []);
    assert!(orphan.is_err());
}

#[test]
fn an_older_store_gets_the_missing_column_and_keeps_its_rows() {
    let dir = tempfile::tempdir().unwrap();
    let old = rusqlite::Connection::open(dir.path().join("app.db")).unwrap();
    old.execute_batch(
        "CREATE TABLE messages (id INTEGER PRIMARY KEY, conversation_id INTEGER NOT NULL, role TEXT NOT NULL, question TEXT, status TEXT, sql TEXT, explanation TEXT, assumptions_json TEXT, options_json TEXT, model TEXT, created_at TEXT NOT NULL);
         INSERT INTO messages(conversation_id, role, created_at) VALUES(1, 'turn', 'then');",
    )
    .unwrap();
    drop(old);
    let db = Store::open(dir.path()).unwrap().connect().unwrap();
    let row: (String, Option<String>) =
        db.query_row("SELECT created_at, details_json FROM messages", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(row, ("then".into(), None));
}

#[test]
fn times_are_written_as_the_reference_wrote_them() {
    // .NET "O" format in UTC: 2026-12-30T10:11:12.1234567Z
    let now = Store::now();
    let shape: String = now.chars().map(|c| if c.is_ascii_digit() { '9' } else { c }).collect();
    assert_eq!(shape, "9999-99-99T99:99:99.9999999Z", "{now}");
}

/// ADR 0004: a data folder made before the stored catalog gets the table, and keeps what it had.
#[test]
fn an_older_store_gets_the_catalog_table() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::open(dir.path()).unwrap().connect().unwrap();
    db.execute_batch(
        "DROP TABLE IF EXISTS catalog;
         INSERT INTO users(id, email, password_hash, created_at) VALUES(1, 'a@example.com', 'x', 'then');
         INSERT INTO workspaces(id, user_id, name, settings_json, created_at) VALUES(1, 1, 'w', '{}', 'then');",
    )
    .unwrap();
    drop(db);
    let db = Store::open(dir.path()).unwrap().connect().unwrap();
    db.execute("INSERT INTO catalog(workspace_id, doc_json, read_at) VALUES(1, '{}', 'now')", []).unwrap();
    db.execute("DELETE FROM workspaces WHERE id=1", []).unwrap();
    let left: i64 = db.query_row("SELECT COUNT(*) FROM catalog", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 0, "the catalog goes with its workspace");
}

/// ADR 0004: what the data folder holds is for the owner of the files only, also when it was made wider before.
#[cfg(unix)]
#[test]
fn data_folder_is_0700_and_db_0600() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let widen = |path: &std::path::Path, to: u32| std::fs::set_permissions(path, std::fs::Permissions::from_mode(to)).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let file = data.join("app.db");
    Store::open(&data).unwrap();
    assert_eq!((mode(&data), mode(&file)), (0o700, 0o600), "a new data folder");

    // Made by an earlier version, with its write-ahead log still there.
    let held = Store::open(&data).unwrap().connect().unwrap();
    held.execute("INSERT INTO app_settings(key, value) VALUES('k', 'v')", []).unwrap();
    let beside = [data.join("app.db-wal"), data.join("app.db-shm")];
    widen(&data, 0o755);
    widen(&file, 0o644);
    beside.iter().for_each(|path| widen(path, 0o644));
    Store::open(&data).unwrap();
    assert_eq!((mode(&data), mode(&file)), (0o700, 0o600), "an existing one is corrected at start");
    for path in &beside {
        assert_eq!(mode(path), 0o600, "{}", path.display());
    }
}

/// ADR 0004, N3: accounts made before the session number get one, and stay.
#[test]
fn an_older_store_gets_the_session_number() {
    let dir = tempfile::tempdir().unwrap();
    let old = rusqlite::Connection::open(dir.path().join("app.db")).unwrap();
    old.execute_batch(
        "CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT NOT NULL UNIQUE COLLATE NOCASE, password_hash TEXT NOT NULL, created_at TEXT NOT NULL);
         INSERT INTO users(email, password_hash, created_at) VALUES('a@example.com', 'x', 'then');",
    )
    .unwrap();
    drop(old);
    Store::open(dir.path()).unwrap();
    let db = Store::open(dir.path()).unwrap().connect().unwrap();
    let row: (String, i64) = db.query_row("SELECT email, session FROM users", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(row, ("a@example.com".into(), 0));
}
