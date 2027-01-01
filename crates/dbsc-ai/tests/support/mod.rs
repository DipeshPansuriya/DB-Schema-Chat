//! A stand-in for the engine on a free loopback port. No test here ever talks to the real Ollama.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::response::Response;
use dbsc_ai::{OllamaEngine, catalog};
use dbsc_core::{AiOptions, LlmRequest, ModelEntry};
use futures_util::StreamExt;

#[derive(Clone)]
pub struct Call {
    pub method: String,
    pub path: String,
    pub body: String,
}

impl Call {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

pub struct Stub {
    pub port: u16,
    calls: Arc<Mutex<Vec<Call>>>,
}

impl Stub {
    pub async fn start(reply: impl Fn(&str) -> Response + Send + Sync + 'static) -> Self {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let (seen, reply) = (calls.clone(), Arc::new(reply));
        let app = Router::new().fallback(move |request: Request| {
            let (seen, reply) = (seen.clone(), reply.clone());
            async move {
                let (head, body) = request.into_parts();
                let body = axum::body::to_bytes(body, usize::MAX).await.unwrap();
                let path = head.uri.path().to_string();
                seen.lock().unwrap().push(Call {
                    method: head.method.to_string(),
                    path: path.clone(),
                    body: String::from_utf8(body.to_vec()).unwrap(),
                });
                reply(&path)
            }
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { port, calls }
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    pub fn options(&self) -> AiOptions {
        AiOptions::default()
    }

    pub fn engine(&self) -> OllamaEngine {
        engine(self.port, self.options())
    }
}

pub fn engine(port: u16, options: AiOptions) -> OllamaEngine {
    assert_ne!(port, 11434, "a test must never reach the real engine");
    OllamaEngine::new(port, Arc::new(move || options.clone()))
}

pub fn text(status: u16, body: impl Into<String>) -> Response {
    Response::builder().status(status).header("content-type", "application/json").body(Body::from(body.into())).unwrap()
}

pub fn lines(lines: &[&str]) -> Response {
    text(200, lines.join("\n"))
}

/// Set when the server lets go of the reply, which it does when the client closes the connection.
pub struct Dropped(pub Arc<AtomicBool>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Sends `first`, then nothing more, for ever.
pub fn hang_after(first: &str, dropped: Arc<AtomicBool>) -> Response {
    let guard = Dropped(dropped);
    let head = futures_util::stream::iter([Ok::<_, std::convert::Infallible>(Bytes::from(format!("{first}\n")))]);
    let tail = futures_util::stream::unfold(guard, |guard| async move {
        std::future::pending::<()>().await;
        Some((Ok(Bytes::new()), guard))
    });
    Response::new(Body::from_stream(head.chain(tail)))
}

pub fn standard() -> &'static ModelEntry {
    catalog::find("qwen35-2b").unwrap()
}

pub fn request(options: AiOptions) -> LlmRequest {
    LlmRequest { system: vec!["rules".into(), "schema".into()], user: "question".into(), options, progress: None }
}
