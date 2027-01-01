//! Request bodies are limited per route, before they are parsed (hosted review H-1). One test only: it counts the
//! memory of this whole test program, which another test running beside it would add to.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use serde_json::json;
use tower::ServiceExt;

static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

struct Counted;

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = NOW.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
        PEAK.fetch_max(now, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        NOW.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static MEMORY: Counted = Counted;

/// A JSON object of about `size` bytes, nearly all of it very small values.
fn many_values(size: usize) -> Vec<u8> {
    format!(r#"{{"email":"a@example.com","password":"x","more":[{}0]}}"#, "0,".repeat(size / 2)).into_bytes()
}

/// The status of a request and how much more memory than before was in use at any time of it.
async fn measured(app: &TestApp, path: &str, body: Vec<u8>) -> (StatusCode, usize) {
    let request = Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "127.0.0.1:5080")
        .header("x-requested-with", "dbsc")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    let before = NOW.load(Ordering::SeqCst);
    PEAK.store(before, Ordering::SeqCst);
    let status = app.router.clone().oneshot(request).await.unwrap().status();
    (status, PEAK.load(Ordering::SeqCst).saturating_sub(before))
}

#[tokio::test]
async fn each_route_refuses_a_body_over_its_limit_before_parsing_it() {
    let app = TestApp::new();
    for path in ["/api/auth/login", "/api/auth/register"] {
        let (status, used) = measured(&app, path, many_values(10 * 1024 * 1024)).await;
        assert_eq!(status, 413, "{path}");
        assert!(used < 1024 * 1024, "{path}: {used} bytes");
        assert_eq!(measured(&app, path, many_values(9 * 1024)).await.0, 413, "{path}");
    }
    // The longest password the rules take, written with escapes, is well inside.
    let longest = json!({ "email": "a@example.com", "password": "\u{1}".repeat(200) });
    assert_eq!(measured(&app, "/api/auth/login", longest.to_string().into_bytes()).await.0, 401);

    let client = app.signed_in("b@example.com").await;
    let id = client.new_workspace().await;
    let large = many_values(2 * 1024 * 1024);
    for (method, path) in [
        ("POST", "/api/workspaces".to_string()),
        ("PUT", format!("/api/workspaces/{id}/settings")),
        ("POST", format!("/api/workspaces/{id}/run")),
        ("PUT", "/api/ai/options".to_string()),
    ] {
        let reply = client.send(method, &path, Some("application/json"), large.clone()).await;
        assert_eq!(reply.status, 413, "{path}");
    }
    // On one computer the schema knowledge of a large database keeps the old limit.
    let path = format!("/api/workspaces/{id}/knowledge");
    let reply = client.send("PUT", &path, Some("application/json"), large).await;
    assert_ne!(reply.status, 413);
}
