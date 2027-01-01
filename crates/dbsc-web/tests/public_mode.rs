//! Public mode (ADR 0005, 3): one host name behind a TLS proxy. Without it everything is as on one computer, which the
//! other test files show unchanged; here are both sides of each difference.

mod common;

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use common::*;
use dbsc_web::{Parts, public_router};
use serde_json::{Value, json};
use tower::ServiceExt;

const HOST: &str = "dbchat.example.com";
const EMAIL: &str = "owner@example.com";
const PASSWORD: &str = "MARKER-owner-password";

fn parts(app: &TestApp, allow_registration: bool) -> Parts {
    Parts {
        store: app.store.clone(),
        master_key: Some(app.master_key.clone()),
        limits: Default::default(),
        databases: vec![app.db.clone()],
        engine: app.model.clone(),
        machine: app.machine.clone(),
        cloud: app.cloud.clone(),
        cloud_models: cloud_models(),
        cloud_daily_limit: 100,
        allow_registration,
        offer_views: false,
        clock: Arc::new(std::time::Instant::now),
        data_dir: app.data.path().into(),
        port: 5080,
    }
}

/// The public app over a store that has the seeded owner.
fn public() -> (TestApp, Router) {
    let app = TestApp::new();
    assert_eq!(dbsc_web::seed_owner(&app.store, Some(EMAIL.into()), Some(PASSWORD.into())), Ok(true));
    let router = public_router(parts(&app, false), HOST).unwrap();
    (app, router)
}

async fn send(
    router: &Router,
    method: &str,
    path: &str,
    host: &str,
    more: &[(&str, &str)],
    body: Value,
) -> (StatusCode, HeaderMap, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host)
        .header("x-requested-with", "dbsc")
        .header("content-type", "application/json");
    for (name, value) in more {
        request = request.header(*name, *value);
    }
    let body = if body.is_null() { Body::empty() } else { Body::from(body.to_string()) };
    let response = router.clone().oneshot(request.body(body).unwrap()).await.unwrap();
    let (status, headers) = (response.status(), response.headers().clone());
    let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, headers, String::from_utf8_lossy(&body).into_owned())
}

async fn get(router: &Router, path: &str, host: &str) -> (StatusCode, HeaderMap, String) {
    send(router, "GET", path, host, &[], Value::Null).await
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).map(|value| value.to_str().unwrap())
}

/// Signs the owner in: the whole `Set-Cookie` value and the key.
async fn sign_in(router: &Router, host: &str) -> (String, String) {
    let body = json!({ "email": EMAIL, "password": PASSWORD });
    let (status, headers, text) = send(router, "POST", "/api/auth/login", host, &[], body).await;
    assert_eq!(status, 200, "{text}");
    let key = serde_json::from_str::<Value>(&text).unwrap()["key"].as_str().unwrap().to_string();
    (header(&headers, "set-cookie").unwrap().to_string(), key)
}

#[tokio::test]
async fn only_the_public_host_is_served() {
    let (_app, router) = public();
    for host in [HOST, "dbchat.example.com:443", "DBChat.Example.COM"] {
        for path in ["/", "/app.js", "/health/ready", "/api/health/ready", "/api/auth/registration"] {
            assert_eq!(get(&router, path, host).await.0, 200, "{host} {path}");
        }
    }
    for host in [
        "dbchat.example.com:80",
        "dbchat.example.com:5080",
        "dbchat.example.com:0443",
        "dbchat.example.com:",
        "dbchat.example.com.",
        "a.dbchat.example.com",
        "example.com",
        "localhost:5080",
        "localhost",
        "127.0.0.1",
        "127.0.0.1:443",
        "0.0.0.0:5080",
        "",
    ] {
        for path in ["/", "/health/ready", "/api/auth/registration"] {
            let (status, headers, _) = get(&router, path, host).await;
            assert_eq!(status, 400, "{host} {path}");
            assert!(!headers.contains_key("location"), "no redirect: {host}");
        }
    }
}

#[tokio::test]
async fn a_forwarded_header_changes_nothing() {
    let (_app, router) = public();
    let forwarded = [("x-forwarded-host", HOST), ("forwarded", "host=dbchat.example.com"), ("x-forwarded-proto", "https")];
    assert_eq!(send(&router, "GET", "/", "evil.example", &forwarded, Value::Null).await.0, 400);
    let other = [("x-forwarded-host", "evil.example")];
    assert_eq!(send(&router, "GET", "/", HOST, &other, Value::Null).await.0, 200);
}

#[tokio::test]
async fn the_loopback_name_serves_only_the_health_route() {
    let (_app, router) = public();
    for method in ["GET", "HEAD"] {
        assert_eq!(send(&router, method, "/health/ready", "127.0.0.1:5080", &[], Value::Null).await.0, 200, "{method}");
    }
    for (method, path) in [
        ("GET", "/"),
        ("GET", "/app.js"),
        ("GET", "/api/health/ready"),
        ("GET", "/api/auth/me"),
        ("GET", "/HEALTH/READY"),
        ("GET", "/health/ready/"),
        ("POST", "/health/ready"),
        ("POST", "/api/auth/login"),
    ] {
        let body = json!({ "email": EMAIL, "password": PASSWORD });
        let (status, headers, _) = send(&router, method, path, "127.0.0.1:5080", &[], body).await;
        assert_eq!(status, 400, "{method} {path}");
        assert!(!headers.contains_key("set-cookie"));
    }
}

#[tokio::test]
async fn the_health_route_needs_no_sign_in_and_tells_nothing() {
    let empty = TestApp::closed();
    let (_app, public) = public();
    for (router, host) in [(&empty.router, "127.0.0.1:5080"), (&public, HOST), (&public, "127.0.0.1:5080")] {
        let (status, headers, body) = get(router, "/health/ready", host).await;
        assert_eq!((status.as_u16(), body.as_str()), (200, r#"{"status":"ready"}"#), "{host}");
        assert!(!headers.contains_key("set-cookie"));
    }
}

#[tokio::test]
async fn hsts_is_sent_only_in_public_mode() {
    let local = TestApp::new();
    let (_app, public) = public();
    for (host, path) in [(HOST, "/"), (HOST, "/api/auth/me"), ("evil.example", "/"), ("127.0.0.1:5080", "/health/ready")] {
        let (_, headers, _) = get(&public, path, host).await;
        assert_eq!(header(&headers, "strict-transport-security"), Some("max-age=31536000"), "{host} {path}");
    }
    for (host, path) in
        [("127.0.0.1:5080", "/"), ("localhost:5080", "/"), ("evil.example", "/"), ("127.0.0.1:5080", "/health/ready")]
    {
        assert!(!get(&local.router, path, host).await.1.contains_key("strict-transport-security"), "{host} {path}");
    }
}

#[tokio::test]
async fn the_public_cookie_is_a_secure_host_cookie() {
    let (_app, router) = public();
    let (cookie, key) = sign_in(&router, HOST).await;
    let (pair, attributes) = cookie.split_once("; ").unwrap();
    assert!(pair.starts_with("__Host-dbsc="), "name");
    assert_eq!(attributes, "path=/; samesite=strict; httponly; secure");

    let me = |cookie: String| {
        let (router, key) = (router.clone(), key.clone());
        async move {
            let more = [("cookie", cookie.as_str()), ("x-dbsc-key", key.as_str())];
            send(&router, "GET", "/api/auth/me", HOST, &more, Value::Null).await.0.as_u16()
        }
    };
    assert_eq!(me(pair.to_string()).await, 200);
    // A cookie that another app of the same domain could set is not read.
    assert_eq!(me(pair.replacen("__Host-", "", 1)).await, 401);

    let more = [("cookie", pair), ("x-dbsc-key", key.as_str())];
    let (status, headers, _) = send(&router, "POST", "/api/auth/logout", HOST, &more, Value::Null).await;
    assert_eq!(status, 204);
    assert_eq!(
        header(&headers, "set-cookie"),
        Some("__Host-dbsc=; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=/; samesite=strict; httponly; secure")
    );
}

#[tokio::test]
async fn without_public_mode_the_cookie_is_as_before() {
    let app = TestApp::new();
    assert_eq!(dbsc_web::seed_owner(&app.store, Some(EMAIL.into()), Some(PASSWORD.into())), Ok(true));
    let (cookie, _) = sign_in(&app.router, "127.0.0.1:5080").await;
    let (pair, attributes) = cookie.split_once("; ").unwrap();
    assert!(pair.starts_with("dbsc="));
    assert_eq!(attributes, "path=/; samesite=strict; httponly");
}

#[tokio::test]
async fn public_mode_never_registers_even_with_no_account() {
    let app = TestApp::new();
    let router = public_router(parts(&app, false), HOST).unwrap();
    assert_eq!(get(&router, "/api/auth/registration", HOST).await.2, r#"{"open":false,"public":true}"#);
    let body = json!({ "email": EMAIL, "password": PASSWORD });
    let (status, _, text) = send(&router, "POST", "/api/auth/register", HOST, &[], body).await;
    assert_eq!(status, 403);
    assert!(text.contains("REGISTRATION_CLOSED"), "{text}");
    let accounts: i64 = app.store.connect().unwrap().query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0)).unwrap();
    assert_eq!(accounts, 0);
}

#[tokio::test]
async fn public_mode_with_open_registration_does_not_start() {
    let app = TestApp::new();
    assert!(public_router(parts(&app, true), HOST).unwrap_err().contains("AllowRegistration"));
}
