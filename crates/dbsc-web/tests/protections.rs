//! Host check, content security policy, CSRF header, body limit, and cancelling when the client goes.

mod common;

use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use common::*;
use serde_json::json;

const CSP: &str = "default-src 'self'; frame-ancestors 'none'";

fn get_with_host(path: &str, host: &str) -> Request<Body> {
    Request::builder().uri(path).header("host", host).body(Body::empty()).unwrap()
}

#[tokio::test]
async fn only_the_loopback_address_with_the_port_is_served() {
    let client = TestApp::new().client();
    assert_eq!(client.raw(get_with_host("/api/health/ready", "127.0.0.1:5080")).await.status, 200);
    for host in ["example.com", "127.0.0.1.example.com", "localhost.example.com:5080", "[::1]:5080", "192.168.1.2"] {
        for path in ["/", "/api/health/ready", "/app.js"] {
            assert_eq!(client.raw(get_with_host(path, host)).await.status, 400, "{host} {path}");
        }
    }
}

#[tokio::test]
async fn every_response_carries_the_security_headers() {
    let app = TestApp::new();
    let mut client = app.client();
    let mut replies = vec![
        client.get("/").await,
        client.get("/app.css").await,
        client.get("/api/health/ready").await,
        client.get("/api/workspaces").await,
        client.get("/nothing").await,
        client.delete("/api/health/ready").await,
    ];
    client.csrf = false;
    replies.push(client.post("/api/auth/logout", &json!({})).await);
    for reply in replies {
        assert_eq!(reply.header("content-security-policy"), CSP, "{}", reply.status);
        assert_eq!(reply.header("x-content-type-options"), "nosniff");
    }
}

#[tokio::test]
async fn the_front_end_is_served_from_the_binary() {
    let client = TestApp::new().client();
    for (path, body, kind) in [
        ("/", dbsc_web::INDEX_HTML, "text/html"),
        ("/index.html", dbsc_web::INDEX_HTML, "text/html"),
        ("/app.js", dbsc_web::APP_JS, "text/javascript"),
        ("/app.css", dbsc_web::APP_CSS, "text/css"),
        ("/theme.js", dbsc_web::THEME_JS, "text/javascript"),
        ("/favicon.svg", dbsc_web::FAVICON_SVG, "image/svg+xml"),
    ] {
        let reply = client.get(path).await;
        assert_eq!(reply.status, 200, "{path}");
        assert_eq!(reply.text(), body);
        assert_eq!(reply.header("content-type"), kind);
    }
    assert_eq!(client.get("/api/nothing").await.status, 404);
}

#[tokio::test]
async fn every_non_get_api_call_needs_exactly_the_header() {
    let app = TestApp::new();
    let mut client = app.signed_in("a@example.com").await;
    client.csrf = false;
    for (method, path) in [
        ("POST", "/api/workspaces"),
        ("PUT", "/api/ai/options"),
        ("DELETE", "/api/workspaces/1"),
        ("POST", "/API/workspaces"),
        ("POST", "/api/nothing"),
    ] {
        let reply = client.send(method, path, None, Vec::new()).await;
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (400, "CSRF"), "{method} {path}");
    }
    for values in [vec!["DBSC"], vec!["dbsc", "dbsc"], vec!["other"]] {
        let mut request = Request::builder().method("POST").uri("/api/auth/logout").header("host", "127.0.0.1:5080");
        for value in &values {
            request = request.header("x-requested-with", *value);
        }
        assert_eq!(client.raw(request.body(Body::empty()).unwrap()).await.status, 400, "{values:?}");
    }
    assert_eq!(client.get("/api/workspaces").await.status, 200);
}

#[tokio::test]
async fn a_body_over_11_mb_is_refused() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;
    let large = vec![b' '; 11 * 1024 * 1024 + 1];

    let json = client.send("POST", "/api/workspaces", Some("application/json"), large.clone()).await;
    assert_eq!(json.status, 413);
    let upload = client.upload(&format!("/api/workspaces/{id}/sources"), "file", "d.csv", &large).await;
    assert_eq!((upload.status.as_u16(), upload.code().as_str()), (413, "TOO_LARGE"));
    assert_eq!(client.get("/api/workspaces").await.ok().as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn an_unusable_master_key_stops_the_start() {
    let app = TestApp::new();
    for key in [None, Some(String::new()), Some("c2hvcnQ=".into()), Some("not base64!".into())] {
        let parts = dbsc_web::Parts {
            store: app.store.clone(),
            master_key: key,
            limits: Default::default(),
            databases: vec![app.db.clone()],
            engine: app.model.clone(),
            machine: app.machine.clone(),
            cloud: app.cloud.clone(),
            cloud_models: Vec::new(),
            cloud_daily_limit: 100,
            allow_registration: false,
            offer_views: false,
            clock: std::sync::Arc::new(std::time::Instant::now),
            data_dir: app.data.path().into(),
            port: 5080,
        };
        assert!(dbsc_web::router(parts).unwrap_err().contains("APP_MASTER_KEY"));
    }
}

#[test]
fn the_project_env_is_found_and_read() {
    let root = tempfile::tempdir().unwrap();
    let inner = root.path().join("a/b");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
    std::fs::write(root.path().join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
    std::fs::write(
        root.path().join(".env"),
        "# DBSC_T_COMMENT=1\n DBSC_T_A = one=two \nDBSC_T_EMPTY=\nDBSC_T_A=later\nPATH=from-file\n=x\nnot a line\n",
    )
    .unwrap();

    assert_eq!(dbsc_web::find_project_root(&inner).as_deref(), Some(root.path()));
    let settings = dbsc_web::Settings::load(Some(root.path()));
    assert_eq!(settings.get("DBSC_T_A").as_deref(), Some("one=two"));
    assert_eq!(settings.get("DBSC_T_EMPTY"), None);
    assert_eq!(settings.get("# DBSC_T_COMMENT"), None);
    assert_ne!(settings.get("PATH").as_deref(), Some("from-file"), "the process environment wins");
    assert!(std::env::var("DBSC_T_A").is_err(), "no variable is set");
    assert_eq!(dbsc_web::Settings::load(None).get("DBSC_T_A"), None);
}

/// A real listener, so that closing the socket is what it is in real use.
async fn serve(app: &TestApp) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router = app.router.clone();
    tokio::spawn(async move { axum::serve(listener, router).await });
    address
}

fn start_question(address: SocketAddr, client: &Client, id: i64) -> TcpStream {
    let cookie = client.cookie.lock().unwrap().get("dbsc").unwrap().clone();
    let key = client.key.lock().unwrap().clone();
    let body = r#"{"question":"q"}"#;
    let mut socket = TcpStream::connect(address).unwrap();
    write!(
        socket,
        "POST /api/workspaces/{id}/ask HTTP/1.1\r\nHost: 127.0.0.1:5080\r\nX-Requested-With: dbsc\r\nCookie: dbsc={cookie}\r\nX-Dbsc-Key: {key}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    socket
}

async fn wait_for(done: impl Fn() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("never happened");
}

#[tokio::test]
async fn a_client_that_goes_away_stops_the_model_and_frees_the_user() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.state.lock().unwrap().hang = true;
    let address = serve(&app).await;

    let socket = start_question(address, &client, id);
    wait_for(|| app.model.state.lock().unwrap().hanging).await;

    let progress_url = format!("/api/workspaces/{id}/progress");
    let progress = client.get(&progress_url).await.ok();
    assert_eq!(progress["running"], true);
    assert_eq!(
        (progress["stage"].as_str(), progress["chars"].as_i64(), progress["attempt"].as_i64()),
        (Some("model"), Some(42), Some(1))
    );
    let busy = client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "q" })).await;
    assert_eq!((busy.status.as_u16(), busy.code().as_str()), (409, "BUSY"));
    let elsewhere = client.new_workspace().await;
    assert_eq!(client.get(&format!("/api/workspaces/{elsewhere}/progress")).await.ok()["running"], false);

    drop(socket);
    wait_for(|| app.model.cancelled.load(Ordering::SeqCst)).await;
    assert_eq!(
        client.get(&progress_url).await.text(),
        r#"{"running":false,"stage":"","chars":0,"seconds":0,"attempt":0,"typicalSeconds":0}"#
    );
    app.model.push(sql_reply("SELECT 1"));
    client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "again" })).await.ok();
    assert_eq!(client.get(&format!("/api/workspaces/{id}/conversations")).await.ok().as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_client_that_goes_away_stops_the_running_query() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    {
        let mut db = app.db.state.lock().unwrap();
        db.allow_sql = true;
        db.hang = true;
    }
    app.model.push(sql_reply("SELECT 1"));
    let address = serve(&app).await;

    let socket = start_question(address, &client, id);
    wait_for(|| !app.db.state.lock().unwrap().executed.is_empty()).await;
    assert_eq!(client.get(&format!("/api/workspaces/{id}/progress")).await.ok()["stage"], "database");

    drop(socket);
    wait_for(|| app.db.dropped.load(Ordering::SeqCst)).await;
    // The run is in the log all the same (review 3272, F-3).
    let lines = until(&client, &format!("/api/workspaces/{id}/audit"), |lines| lines[0]["verdict"] == "cancelled").await;
    assert_eq!(lines.as_array().unwrap().len(), 1);
}
