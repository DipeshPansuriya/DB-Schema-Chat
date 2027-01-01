//! What the engine is asked to load in public mode: options saved before stay within the bounds. No database, and a
//! stub engine on loopback. The password here is made up.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::Request;
use dbsc_core::{AiOptions, Machine, MachineInfo};
use dbsc_web::Settings;
use serde_json::{Value, json};
use tower::ServiceExt;

type Loads = Arc<Mutex<Vec<Value>>>;

async fn engine(loads: Loads) -> u16 {
    let app = Router::new().fallback(move |request: axum::extract::Request| {
        let loads = loads.clone();
        async move {
            let path = request.uri().path().to_string();
            let body = axum::body::to_bytes(request.into_body(), usize::MAX).await.unwrap();
            match path.as_str() {
                "/api/version" => json!({ "version": "0.0-stub" }).to_string(),
                "/api/tags" => {
                    let installed: Vec<_> = dbsc_ai::catalog::models()
                        .iter()
                        .map(|m| json!({ "name": m.ollama.tag, "digest": m.ollama.digest }))
                        .collect();
                    json!({ "models": installed }).to_string()
                }
                "/api/ps" => json!({ "models": [] }).to_string(),
                "/api/generate" => {
                    loads.lock().unwrap().push(serde_json::from_slice(&body).unwrap());
                    "{}".to_string()
                }
                _ => "{}".to_string(),
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    port
}

/// A computer with this much memory, in place of the one the test runs on.
struct Computer(f64);

impl Machine for Computer {
    fn read(&self) -> MachineInfo {
        MachineInfo { memory_gb: self.0, cores: 3, free_disk_bytes: 100_000_000_000 }
    }
}

/// The status of `POST /api/ai/load` by the owner of a public installation on such a computer, and what the engine
/// was then asked to load.
async fn owner_loads(memory_gb: f64) -> (u16, Loads) {
    let loads = Loads::default();
    let port = engine(loads.clone()).await;
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("Cargo.toml"), "[workspace]\n").unwrap();
    let env = format!(
        "APP_MASTER_KEY={}=\nPublicHost=dbchat.example.com\nOwnerEmail=owner@example.com\n\
         OwnerPassword=MARKER-first-password\nEnginePort={port}\n",
        "A".repeat(43)
    );
    std::fs::write(root.path().join(".env"), env).unwrap();
    let settings = Settings::load(Some(root.path()));
    let router = dbsc_app::router_on(&settings, root.path(), Arc::new(Computer(memory_gb))).unwrap();

    let stored = AiOptions { context_tokens: 131_072, keep_alive: "24h".into(), threads: Some(64), ..Default::default() };
    let store = dbsc_core::Store::open(&root.path().join("data")).unwrap();
    dbsc_ai::AiSettings::new(store).save(&stored).unwrap();

    let send = |path: &str, cookie: &str, key: &str, body: Value| {
        let request = Request::post(path)
            .header("host", "dbchat.example.com")
            .header("x-requested-with", "dbsc")
            .header("content-type", "application/json")
            .header("cookie", cookie)
            .header("x-dbsc-key", key)
            .body(Body::from(body.to_string()))
            .unwrap();
        router.clone().oneshot(request)
    };
    let login = json!({ "email": "owner@example.com", "password": "MARKER-first-password" });
    let signed = send("/api/auth/login", "", "", login).await.unwrap();
    let cookie = signed.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_string();
    let body = axum::body::to_bytes(signed.into_body(), usize::MAX).await.unwrap();
    let key = serde_json::from_slice::<Value>(&body).unwrap()["key"].as_str().unwrap().to_string();
    let status = send("/api/ai/load", &cookie, &key, Value::Null).await.unwrap().status().as_u16();

    // The load goes on after the reply; a refused one never starts.
    for _ in 0..200 {
        if status != 202 || !loads.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    (status, loads)
}

#[tokio::test]
async fn a_load_in_public_mode_keeps_the_bounds() {
    let (status, loads) = owner_loads(16.0).await;
    assert_eq!(status, 202);
    let load = loads.lock().unwrap()[0].clone();
    assert_eq!(load["keep_alive"], "30m", "{load}");
    assert_eq!((&load["options"]["num_ctx"], &load["options"]["num_thread"]), (&json!(8192), &json!(2)), "{load}");
}

#[tokio::test]
async fn a_computer_with_too_little_memory_loads_nothing() {
    let (status, loads) = owner_loads(7.0).await;
    assert_eq!(status, 422);
    assert!(loads.lock().unwrap().is_empty());
}
