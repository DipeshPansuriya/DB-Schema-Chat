//! `./run.command --reset-password <email>` (PLAN.md 12.3, F3), run as the built program on a throw-away project folder.
//! No database, no engine, no port.

use std::path::Path;
use std::process::{Command, Output};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use dbsc_web::Settings;
use serde_json::{Value, json};
use tower::ServiceExt;

/// A project folder as the program finds it, with its app over `data/`.
fn project() -> (tempfile::TempDir, Router) {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("Cargo.toml"), "[workspace]\n").unwrap();
    // A made-up key of 32 zero bytes: the app does not start without one.
    std::fs::write(root.path().join(".env"), format!("APP_MASTER_KEY={}=\n", "A".repeat(43))).unwrap();
    let router = dbsc_app::router(&Settings::load(Some(root.path())), root.path()).unwrap();
    (root, router)
}

async fn post(router: &Router, path: &str, email: &str, password: &str) -> (StatusCode, Value, String) {
    let request = Request::post(path)
        .header("host", "127.0.0.1:5080")
        .header("x-requested-with", "dbsc")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "email": email, "password": password }).to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let cookie = response.headers().get("set-cookie").map_or("", |v| v.to_str().unwrap()).to_string();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null), cookie.split(';').next().unwrap().to_string())
}

async fn me(router: &Router, cookie: &str, key: &str) -> StatusCode {
    let request = Request::get("/api/auth/me")
        .header("host", "127.0.0.1:5080")
        .header("cookie", cookie)
        .header("x-dbsc-key", key)
        .body(Body::empty())
        .unwrap();
    router.clone().oneshot(request).await.unwrap().status()
}

fn reset(root: &Path, email: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dbsc-app"))
        .args(["--reset-password", email])
        .current_dir(root)
        .env_remove("DataDir")
        .output()
        .unwrap()
}

const OLD: &str = "correct-horse-battery";

#[tokio::test]
async fn adm_reset_command_sets_a_password_that_signs_in() {
    let (root, router) = project();
    assert_eq!(post(&router, "/api/auth/register", "a@example.com", OLD).await.0, 201);
    let (status, signed_in, cookie) = post(&router, "/api/auth/login", "a@example.com", OLD).await;
    assert_eq!(status, 200);
    let key = signed_in["key"].as_str().unwrap();
    assert_eq!(me(&router, &cookie, key).await, 200);

    // The email as a person may type it.
    let done = reset(root.path(), " A@Example.com");
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    let printed = String::from_utf8(done.stdout).unwrap();
    let password = printed.lines().find_map(|line| line.strip_prefix("New password: ")).expect("the password line");
    assert!(password.len() >= 16, "made by the app");
    assert_eq!(printed.matches(password).count(), 1, "printed once");

    assert_eq!(me(&router, &cookie, key).await, 401, "the sign-ins of the account end");
    assert_eq!(post(&router, "/api/auth/login", "a@example.com", OLD).await.0, 401);
    assert_eq!(post(&router, "/api/auth/login", "a@example.com", password).await.0, 200);
}

#[tokio::test]
async fn adm_reset_command_refuses_an_unknown_email() {
    let (root, router) = project();
    assert_eq!(post(&router, "/api/auth/register", "a@example.com", OLD).await.0, 201);

    let refused = reset(root.path(), "nobody@example.com");

    assert!(!refused.status.success());
    assert!(refused.stdout.is_empty());
    assert_eq!(String::from_utf8(refused.stderr).unwrap().trim(), "No account has the email nobody@example.com.");
    assert_eq!(post(&router, "/api/auth/login", "a@example.com", OLD).await.0, 200, "nothing changed");

    // A folder that never held an account is not made into one.
    let empty = tempfile::tempdir().unwrap();
    std::fs::write(empty.path().join("Cargo.toml"), "[workspace]\n").unwrap();
    assert!(!reset(empty.path(), "a@example.com").status.success());
    assert!(!empty.path().join("data").exists());
}

#[test]
fn adm_run_command_passes_its_arguments_on() {
    let script = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../run.command")).unwrap();
    assert!(script.lines().any(|line| line.starts_with("exec cargo run ") && line.ends_with("-p dbsc-app -- \"$@\"")));
}
