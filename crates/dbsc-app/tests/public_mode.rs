//! The settings of the hosted demo (ADR 0005, 3 and 5): what stops the start, and the owner made from the environment.
//! No database, no engine. Every password here is made up.

use std::io::{Read, Write};
use std::net::{Ipv6Addr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use dbsc_web::Settings;
use serde_json::json;
use tower::ServiceExt;

const PUBLIC: &str = "PublicHost=dbchat.example.com";
const OWNER: &str = "OwnerEmail=owner@example.com\nOwnerPassword=MARKER-first-password";

/// A project folder with this `.env` (and a made-up key of 32 zero bytes).
fn write_env(root: &Path, lines: &str) {
    std::fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
    std::fs::write(root.join(".env"), format!("APP_MASTER_KEY={}=\n{lines}\n", "A".repeat(43))).unwrap();
}

fn start(root: &Path, lines: &str) -> Result<Router, String> {
    write_env(root, lines);
    dbsc_app::router(&Settings::load(Some(root)), root)
}

fn accounts(root: &Path) -> Vec<(String, String)> {
    if !root.join("data/app.db").is_file() {
        return Vec::new();
    }
    let db = dbsc_core::Store::open(&root.join("data")).unwrap().connect().unwrap();
    let mut all = db.prepare("SELECT email, password_hash FROM users").unwrap();
    all.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
}

async fn login(router: &Router, password: &str) -> StatusCode {
    let request = Request::post("/api/auth/login")
        .header("host", "dbchat.example.com")
        .header("x-requested-with", "dbsc")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "email": "owner@example.com", "password": password }).to_string()))
        .unwrap();
    router.clone().oneshot(request).await.unwrap().status()
}

#[test]
fn without_the_new_settings_it_listens_on_this_computer_only() {
    let root = tempfile::tempdir().unwrap();
    for lines in ["", "BindAddress=\nPublicHost="] {
        write_env(root.path(), lines);
        let network = Settings::load(Some(root.path())).network().unwrap();
        assert_eq!((network.bind.to_string().as_str(), network.public_host), ("127.0.0.1", None), "{lines}");
    }
    let _router = start(root.path(), OWNER).unwrap();
    assert!(accounts(root.path()).is_empty(), "no owner is seeded on a person's own computer");
}

#[test]
fn settings_that_do_not_fit_together_stop_the_start() {
    let root = tempfile::tempdir().unwrap();
    for (lines, named) in [
        ("BindAddress=0.0.0.0", "PublicHost"),
        ("BindAddress=192.168.1.20", "PublicHost"),
        ("BindAddress=::", "PublicHost"),
        ("BindAddress=localhost", "BindAddress"),
        ("BindAddress=127.0.0.1:5080", "BindAddress"),
        ("PublicHost=https://dbchat.example.com", "PublicHost"),
        ("PublicHost=dbchat.example.com:443", "PublicHost"),
        ("PublicHost=dbchat.example.com/", "PublicHost"),
        ("PublicHost=a.example.com,b.example.com", "PublicHost"),
        ("PublicHost=*.example.com", "PublicHost"),
        ("PublicHost=10.0.0.1", "PublicHost"),
        ("PublicHost=dbchat.example.com.", "PublicHost"),
        ("PublicHost=dbchat.example.com\nAllowRegistration=true", "AllowRegistration"),
        ("PublicHost=dbchat.example.com\nBindAddress=0.0.0.0\nAllowRegistration=TRUE", "AllowRegistration"),
    ] {
        let reason = start(root.path(), &format!("{lines}\n{OWNER}")).expect_err(lines);
        assert!(reason.contains(named), "{lines}: {reason}");
        assert!(accounts(root.path()).is_empty(), "{lines}");
    }
    let lines = "PublicHost=DBChat.example.com\nBindAddress=0.0.0.0\nAllowRegistration=false";
    write_env(root.path(), lines);
    let network = Settings::load(Some(root.path())).network().unwrap();
    assert_eq!((network.bind.to_string().as_str(), network.public_host.as_deref()), ("0.0.0.0", Some("dbchat.example.com")));
}

#[derive(Clone, Default)]
struct Logged(Arc<Mutex<Vec<u8>>>);

impl Write for Logged {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What `run` logs, with what it returns.
fn logged<T>(run: impl FnOnce() -> T) -> (T, String) {
    let log = Logged::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_writer(move || writer.clone()).finish();
    let result = tracing::subscriber::with_default(subscriber, run);
    let text = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    (result, text)
}

#[tokio::test]
async fn the_owner_is_made_once_and_only_the_hash_is_stored() {
    let root = tempfile::tempdir().unwrap();
    let (router, log) = logged(|| start(root.path(), &format!("{PUBLIC}\n{OWNER}")));
    let router = router.unwrap();
    let made = accounts(root.path());
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].0, "owner@example.com");
    assert!(!made[0].1.contains("MARKER"));
    assert!(log.contains("Account added.") && !log.contains("MARKER") && !log.contains("owner@"), "{log}");
    assert_eq!(login(&router, "MARKER-first-password").await, 200);

    // With an account there, both values are ignored, whatever they are or whether they are there.
    for lines in ["OwnerEmail=other@example.com\nOwnerPassword=MARKER-second-password", "OwnerPassword=short", ""] {
        let router = start(root.path(), &format!("{PUBLIC}\n{lines}")).unwrap();
        assert_eq!(accounts(root.path()), made, "{lines}");
        assert_eq!(login(&router, "MARKER-first-password").await, 200);
    }
}

#[test]
fn a_missing_or_unusable_owner_stops_the_start_and_is_never_quoted() {
    let root = tempfile::tempdir().unwrap();
    let long = format!("OwnerEmail=owner@example.com\nOwnerPassword=MARKER{}", "x".repeat(200));
    for (lines, named) in [
        ("", "OwnerEmail"),
        ("OwnerPassword=MARKER-first-password", "OwnerEmail"),
        ("OwnerEmail=MARKER-not-an-address\nOwnerPassword=MARKER-first-password", "OwnerEmail"),
        ("OwnerEmail=owner@example.com", "OwnerPassword"),
        ("OwnerEmail=owner@example.com\nOwnerPassword=", "OwnerPassword"),
        ("OwnerEmail=owner@example.com\nOwnerPassword=MARKER-9", "OwnerPassword"),
        (long.as_str(), "OwnerPassword"),
    ] {
        let (result, log) = logged(|| start(root.path(), &format!("{PUBLIC}\n{lines}")));
        let reason = result.expect_err(named);
        assert!(reason.contains(named), "{named}: {reason}");
        assert!(!reason.contains("MARKER") && !log.contains("MARKER"), "a value is shown");
        assert!(accounts(root.path()).is_empty(), "{named}");
    }
}

/// The built program, on `::1` so that it shows the address it was given: the health route answers, the owner is there
/// before it listens, and nothing it printed holds the password.
#[test]
fn the_program_listens_on_the_address_it_is_given() {
    let root = tempfile::tempdir().unwrap();
    let port = TcpListener::bind((Ipv6Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap().port();
    write_env(root.path(), &format!("BindAddress=::1\nDBSC_PORT={port}\n{PUBLIC}\n{OWNER}"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_dbsc-app"));
    command.current_dir(root.path()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for name in [
        "APP_MASTER_KEY",
        "BindAddress",
        "PublicHost",
        "OwnerEmail",
        "OwnerPassword",
        "DBSC_PORT",
        "DataDir",
        "AllowRegistration",
    ] {
        command.env_remove(name);
    }
    let mut child = command.spawn().unwrap();
    let mut answer = String::new();
    for _ in 0..400 {
        if let Ok(mut stream) = TcpStream::connect((Ipv6Addr::LOCALHOST, port)) {
            let ask = format!("GET /health/ready HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
            stream.write_all(ask.as_bytes()).unwrap();
            stream.read_to_string(&mut answer).unwrap();
            break;
        }
        if child.try_wait().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let made = accounts(root.path()).len();
    child.kill().unwrap();
    let output = child.wait_with_output().unwrap();
    let printed = [output.stdout, output.stderr].concat();
    let printed = String::from_utf8_lossy(&printed);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer} {printed}");
    assert_eq!(made, 1);
    assert!(!printed.contains("MARKER"), "a password is printed");
}
