//! Wires the real parts (integration, PLAN.md 10.3 step 6): settings, the store, both databases behind the guard, the
//! local engine and this computer, into the router of `dbsc-web`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use dbsc_ai::{AiSettings, CloudClient, OllamaEngine, SystemMachine, cloud_catalog};
use dbsc_core::{GuardLimits, Machine, Store};
use dbsc_db::{PostgresDatabase, SqlServerDatabase};
use dbsc_web::{DEFAULT_PORT, Parts, Settings};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;

/// The app for these settings. The data folder is `DataDir`, else `data` under `root`. `Err` is a reason not to start.
pub fn router(settings: &Settings, root: &Path) -> Result<Router, String> {
    router_on(settings, root, Arc::new(SystemMachine))
}

/// [`router`] on a computer that is described instead of read, so that a test says which one it runs on.
pub fn router_on(settings: &Settings, root: &Path, machine: Arc<dyn Machine>) -> Result<Router, String> {
    let limits = GuardLimits::from_lookup(|name| settings.get(name))?;
    let (engine_host, engine_port) = (settings.engine_host()?, settings.engine_port()?);
    let network = settings.network()?;
    let data = data_folder(settings, root);
    let store = open_store(&data)?;
    let ai = AiSettings::new(store.clone()).for_public(network.public_host.is_some());
    let data_dir = std::path::absolute(&data).unwrap_or(data);
    // Before anything listens: in public mode nobody can register, so the first account comes from the server.
    if network.public_host.is_some() {
        dbsc_web::seed_owner(&store, settings.get("OwnerEmail"), settings.get("OwnerPassword"))?;
    }
    let parts = Parts {
        store,
        master_key: settings.get("APP_MASTER_KEY"),
        limits,
        databases: vec![Arc::new(PostgresDatabase::new(limits)), Arc::new(SqlServerDatabase::new(limits))],
        engine: Arc::new(OllamaEngine::at(&engine_host, engine_port, Arc::new(move || ai.options().unwrap_or_default()))),
        machine,
        cloud: Arc::new(CloudClient::new()),
        cloud_models: cloud_catalog::models().to_vec(),
        cloud_daily_limit: settings.cloud_daily_limit()?,
        allow_registration: settings.allow_registration(),
        offer_views: false,
        clock: Arc::new(std::time::Instant::now),
        data_dir,
        port: port(settings)?,
    };
    match network.public_host {
        Some(host) => dbsc_web::public_router(parts, &host),
        None => dbsc_web::router(parts),
    }
}

fn data_folder(settings: &Settings, root: &Path) -> PathBuf {
    settings.get("DataDir").map_or_else(|| root.join("data"), PathBuf::from)
}

fn open_store(data: &Path) -> Result<Store, String> {
    Store::open(data).map_err(|e| format!("The data folder {} cannot be used: {e}", data.display()))
}

/// A new password for one account, for the person who has the files (PLAN.md 12.3, F3). Opens no port and starts no
/// engine. A data folder that is not there is not made.
pub fn reset_password(settings: &Settings, root: &Path, email: &str) -> Result<String, String> {
    let data = data_folder(settings, root);
    if !data.join("app.db").is_file() {
        return Err(format!("There are no accounts in the data folder {}.", data.display()));
    }
    let email = email.trim();
    let (account, password) = dbsc_web::give_new_password(&open_store(&data)?, email)
        .map_err(|e| format!("The password cannot be changed: {e}"))?
        .ok_or_else(|| format!("No account has the email {email}."))?;
    // No account acts here: whoever has the files does.
    tracing::info!(by = "reset command", account, "New password given.");
    Ok(password)
}

/// `DBSC_PORT`, else 5080.
pub fn port(settings: &Settings) -> Result<u16, String> {
    match settings.get("DBSC_PORT") {
        None => Ok(DEFAULT_PORT),
        Some(text) => text.trim().parse().ok().filter(|&port| port > 0).ok_or_else(|| "DBSC_PORT must be 1 to 65535.".into()),
    }
}

/// What is logged. Server error text can quote row values, so the two places a driver would log it are off.
pub fn log_filter() -> Targets {
    Targets::new()
        .with_default(LevelFilter::INFO)
        .with_target("tiberius", LevelFilter::OFF)
        .with_target("sqlx::postgres::notice", LevelFilter::OFF)
}

#[cfg(test)]
mod tests {
    use tracing::Level;

    use super::*;

    #[test]
    fn server_text_is_never_logged() {
        let filter = log_filter();
        for target in ["tiberius", "tiberius::tds::stream::token", "sqlx::postgres::notice"] {
            assert!(!filter.would_enable(target, &Level::ERROR), "{target}");
        }
        assert!(filter.would_enable("dbsc_web::http", &Level::ERROR));
    }

    #[test]
    fn the_engine_port_is_11434_unless_set() {
        let folder = tempfile::tempdir().unwrap();
        let with = |text: &str| {
            std::fs::write(folder.path().join(".env"), text).unwrap();
            Settings::load(Some(folder.path())).engine_port()
        };
        assert_eq!(with(""), Ok(11434));
        assert_eq!(with("EnginePort=12000"), Ok(12000));
        for bad in ["EnginePort=0", "EnginePort=70000", "EnginePort=no"] {
            assert!(with(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_engine_host_is_this_computer_unless_set() {
        let folder = tempfile::tempdir().unwrap();
        let with = |text: &str| {
            std::fs::write(folder.path().join(".env"), text).unwrap();
            Settings::load(Some(folder.path())).engine_host()
        };
        for (text, host) in [
            ("", "127.0.0.1"),
            ("EngineHost=127.0.0.1", "127.0.0.1"),
            ("EngineHost=localhost", "127.0.0.1"),
            ("EngineHost=engine", "engine"),
            ("EngineHost=Ollama-1.internal", "ollama-1.internal"),
            ("EngineHost=10.0.0.5", "10.0.0.5"),
            ("EngineHost=::1", "::1"),
        ] {
            assert_eq!(with(text), Ok(host.to_string()), "{text}");
        }
        for bad in [
            "http://engine",
            "engine:11434",
            "engine/api",
            "user@engine",
            "[::1]",
            "0.0.0.0",
            "::",
            "a,b",
            "en gine",
            "*",
            "engine.",
            "127.1",
            "2130706433",
            "0x7f000001",
        ] {
            assert!(with(&format!("EngineHost={bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_cloud_daily_limit_is_100_unless_set() {
        let folder = tempfile::tempdir().unwrap();
        let with = |text: &str| {
            std::fs::write(folder.path().join(".env"), text).unwrap();
            Settings::load(Some(folder.path())).cloud_daily_limit()
        };
        assert_eq!(with(""), Ok(100));
        assert_eq!(with("CloudDailyLimit=0"), Ok(0));
        assert_eq!(with("CloudDailyLimit=10000"), Ok(10_000));
        for bad in ["CloudDailyLimit=10001", "CloudDailyLimit=-1", "CloudDailyLimit=many"] {
            assert!(with(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_port_is_5080_unless_set() {
        let folder = tempfile::tempdir().unwrap();
        let with = |text: &str| {
            std::fs::write(folder.path().join(".env"), text).unwrap();
            port(&Settings::load(Some(folder.path())))
        };
        assert_eq!(with(""), Ok(5080));
        assert_eq!(with("DBSC_PORT=5081"), Ok(5081));
        for bad in ["DBSC_PORT=0", "DBSC_PORT=70000", "DBSC_PORT=no"] {
            assert!(with(bad).is_err(), "{bad}");
        }
    }
}
