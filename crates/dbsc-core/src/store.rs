//! The app's own SQLite store (DATABASE.md). Not the user's database.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;

const SCHEMA: &str = include_str!("../schema.sql");

/// Where the store is. Each use opens its own connection.
#[derive(Debug, Clone)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    /// Creates the folder, the file and any missing table or column. Fails at start, not on the first request.
    pub fn open(data_dir: &Path) -> rusqlite::Result<Self> {
        let store = Self { path: data_dir.join("app.db") };
        private(data_dir, &store.path).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        let db = store.connect()?;
        db.query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()))?;
        db.execute_batch(SCHEMA)?;
        // Stores made before a column existed get it added; existing rows stay as they are.
        let has_details: bool =
            db.query_row("SELECT COUNT(*) > 0 FROM pragma_table_info('messages') WHERE name='details_json'", [], |r| r.get(0))?;
        if !has_details {
            db.execute_batch("ALTER TABLE messages ADD COLUMN details_json TEXT")?;
        }
        let has_checked: bool =
            db.query_row("SELECT COUNT(*) > 0 FROM pragma_table_info('messages') WHERE name='checked_sql'", [], |r| r.get(0))?;
        if !has_checked {
            db.execute_batch("ALTER TABLE messages ADD COLUMN checked_sql TEXT")?;
        }
        let has_rating: bool =
            db.query_row("SELECT COUNT(*) > 0 FROM pragma_table_info('messages') WHERE name='rating'", [], |r| r.get(0))?;
        if !has_rating {
            db.execute_batch("ALTER TABLE messages ADD COLUMN rating TEXT")?;
        }
        let has_pinned: bool =
            db.query_row("SELECT COUNT(*) > 0 FROM pragma_table_info('conversations') WHERE name='pinned'", [], |r| r.get(0))?;
        if !has_pinned {
            db.execute_batch("ALTER TABLE conversations ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0")?;
        }
        let has_session: bool =
            db.query_row("SELECT COUNT(*) > 0 FROM pragma_table_info('users') WHERE name='session'", [], |r| r.get(0))?;
        if !has_session {
            db.execute_batch("ALTER TABLE users ADD COLUMN session INTEGER NOT NULL DEFAULT 0")?;
        }
        let has_disabled: bool =
            db.query_row("SELECT COUNT(*) > 0 FROM pragma_table_info('users') WHERE name='disabled'", [], |r| r.get(0))?;
        if !has_disabled {
            db.execute_batch("ALTER TABLE users ADD COLUMN disabled INTEGER NOT NULL DEFAULT 0")?;
        }
        let has_source: bool =
            db.query_row("SELECT COUNT(*) > 0 FROM pragma_table_info('catalog') WHERE name='source'", [], |r| r.get(0))?;
        if !has_source {
            // Every schema stored before came from a read of the database.
            db.execute_batch(
                "ALTER TABLE catalog ADD COLUMN source TEXT NOT NULL DEFAULT 'read';
                 ALTER TABLE catalog ADD COLUMN file_name TEXT",
            )?;
        }
        let has_prepared: bool =
            db.query_row("SELECT COUNT(*) > 0 FROM pragma_table_info('workspaces') WHERE name='prepared'", [], |r| r.get(0))?;
        if !has_prepared {
            db.execute_batch("ALTER TABLE workspaces ADD COLUMN prepared INTEGER NOT NULL DEFAULT 0")?;
        }
        Ok(store)
    }

    pub fn connect(&self) -> rusqlite::Result<Connection> {
        let db = Connection::open(&self.path)?;
        db.busy_timeout(Duration::from_secs(30))?;
        db.pragma_update(None, "foreign_keys", true)?;
        Ok(db)
    }

    /// UTC in the form the reference stored: `2026-12-30T10:11:12.1234567Z`.
    pub fn now() -> String {
        let now = chrono::Utc::now();
        format!("{}.{:07}Z", now.format("%Y-%m-%dT%H:%M:%S"), now.timestamp_subsec_nanos() % 1_000_000_000 / 100)
    }
}

/// Makes the folder and the file if they are not there, for the owner only (ADR 0004): 0700 and 0600, also when an
/// earlier version made them wider. SQLite gives its `-wal` and `-shm` files the mode of the file.
#[cfg(unix)]
fn private(folder: &Path, file: &Path) -> std::io::Result<()> {
    use std::fs::Permissions;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};

    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    std::fs::set_permissions(folder, Permissions::from_mode(0o700))?;
    std::fs::OpenOptions::new().append(true).create(true).mode(0o600).open(file)?;
    for end in ["", "-wal", "-shm"] {
        let mut name = file.as_os_str().to_owned();
        name.push(end);
        match std::fs::set_permissions(name, Permissions::from_mode(0o600)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn private(folder: &Path, _: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)
}
