//! The stub model engine and the HTTP client of the app tests.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use dbsc_core::{Machine, MachineInfo};
use serde_json::{Value, json};
use tower::ServiceExt;

/// A computer that every built-in model fits, in place of the one the test runs on.
pub struct RoomyMachine;

impl Machine for RoomyMachine {
    fn read(&self) -> MachineInfo {
        MachineInfo { memory_gb: 16.0, cores: 8, free_disk_bytes: 100_000_000_000 }
    }
}

/// The model's next answer, and every chat request it got.
#[derive(Default)]
pub struct Model {
    pub sql: String,
    pub requests: Vec<String>,
}

/// Speaks as much of Ollama's API as the app uses, on a free loopback port.
pub async fn stub(model: Arc<Mutex<Model>>) -> u16 {
    let app = Router::new().fallback(move |request: axum::extract::Request| {
        let model = model.clone();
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
                "/api/chat" => {
                    let mut model = model.lock().unwrap();
                    model.requests.push(String::from_utf8(body.to_vec()).unwrap());
                    // The reply follows the model's profile: with a `format` in the request it is JSON.
                    let asked: Value = serde_json::from_slice(&body).unwrap();
                    let answer = match asked.get("format") {
                        Some(_) => json!({ "sql": model.sql, "cannot": "" }).to_string(),
                        None => format!("```sql\n{}\n```", model.sql),
                    };
                    json!({ "message": { "content": answer }, "done": true, "done_reason": "stop" }).to_string()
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

pub struct Client {
    pub router: Router,
    pub cookie: String,
    pub key: String,
}

impl Client {
    pub async fn send(&mut self, method: &str, path: &str, content_type: &str, body: Vec<u8>) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "127.0.0.1:5080")
            .header("x-requested-with", "dbsc")
            .header("content-type", content_type)
            .header("cookie", &self.cookie)
            .header("x-dbsc-key", &self.key)
            .body(Body::from(body))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        if let Some(cookie) = response.headers().get("set-cookie") {
            self.cookie = cookie.to_str().unwrap().split(';').next().unwrap().to_string();
        }
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let answer: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if let Some(key) = answer["key"].as_str()
            && path == "/api/auth/login"
        {
            self.key = key.into();
        }
        (status, answer)
    }

    /// A 2xx answer's body.
    pub async fn call(&mut self, method: &str, path: &str, body: Value) -> Value {
        let body = if body.is_null() { Vec::new() } else { body.to_string().into_bytes() };
        let (status, answer) = self.send(method, path, "application/json", body).await;
        assert!(status.is_success(), "{method} {path}: {status} {answer}");
        answer
    }

    pub async fn upload(&mut self, path: &str, file: &Path) -> Value {
        let name = file.file_name().unwrap().to_str().unwrap();
        let mut body = format!(
            "--XbX\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
             Content-Type: application/octet-stream\r\n\r\n"
        )
        .into_bytes();
        body.extend(std::fs::read(file).unwrap());
        body.extend_from_slice(b"\r\n--XbX--\r\n");
        let (status, answer) = self.send("POST", path, "multipart/form-data; boundary=XbX", body).await;
        assert!(status.is_success(), "upload {name}: {status} {answer}");
        answer
    }
}

pub fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
