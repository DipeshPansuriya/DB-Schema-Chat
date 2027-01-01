//! AiTests.cs: the /ai endpoints. The states themselves are tested in dbsc-ai.

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use common::*;
use dbsc_core::AiOptions;
use serde_json::{Value, json};
use tokio::sync::Semaphore;

const STANDARD: &str = "qwen3.5:2b-q4_K_M";
const LIGHT: &str = "qwen2.5-coder:1.5b";

async fn ai(client: &Client) -> Value {
    client.get("/api/ai").await.ok()
}

fn model<'a>(ai: &'a Value, id: &str) -> &'a Value {
    ai["models"].as_array().unwrap().iter().find(|m| m["id"] == id).unwrap()
}

fn state<'a>(ai: &'a Value, id: &str) -> &'a str {
    model(ai, id)["state"].as_str().unwrap()
}

async fn empty(client: &Client, path: &str) -> Reply {
    client.send("POST", path, None, Vec::new()).await
}

async fn ask(client: &Client, id: i64) -> Reply {
    client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "q" })).await
}

#[tokio::test]
async fn a_fresh_data_folder_shows_both_models_with_their_state() {
    let app = TestApp::new();
    app.model.install(LIGHT, None);
    let client = app.signed_in("a@example.com").await;

    let ai = ai(&client).await;

    assert_eq!(ai["engine"]["state"], "running");
    let ids: Vec<_> = ai["models"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["qwen25coder-15b", "qwen35-2b"]);
    assert_eq!(state(&ai, "qwen35-2b"), "not_installed");
    assert_eq!(state(&ai, "qwen25coder-15b"), "ready");
    assert_eq!(ai["selected"], "qwen25coder-15b");
    assert_eq!(ai["machine"]["memoryGb"], 16);
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&ai), ["engine", "machine", "selected", "models", "cloud"]);
    assert_eq!(keys(&ai["engine"]), ["id", "state", "version", "message"]);
    assert_eq!(keys(&ai["machine"]), ["memoryGb", "cores", "freeDiskGb", "message"]);
    assert_eq!(
        keys(&ai["models"][0]),
        [
            "id",
            "name",
            "model",
            "about",
            "licence",
            "licenceUrl",
            "downloadBytes",
            "memoryMb",
            "state",
            "percent",
            "doneBytes",
            "message"
        ]
    );
}

#[tokio::test]
async fn ai_needs_sign_in() {
    let app = TestApp::new();
    let client = app.client();
    assert_eq!(client.get("/api/ai").await.status, 401);
    assert_eq!(client.get("/api/ai/options").await.status, 401);
    assert_eq!(client.put("/api/ai/options", &json!({})).await.status, 401);
    assert_eq!(client.put("/api/ai/selected", &json!({})).await.status, 401);
    assert_eq!(empty(&client, "/api/ai/load").await.status, 401);
    assert_eq!(empty(&client, "/api/ai/models/qwen35-2b/download").await.status, 401);
    assert_eq!(client.delete("/api/ai/models/qwen35-2b/download").await.status, 401);
}

#[tokio::test]
async fn a_stopped_engine_says_not_running_and_nothing_starts() {
    let app = TestApp::new();
    app.model.state.lock().unwrap().running = false;
    let (client, id) = app.connected("a@example.com").await;

    let ai = ai(&client).await;
    assert_eq!(ai["engine"]["state"], "engine_not_running");
    assert!(ai["engine"]["message"].as_str().unwrap().contains("not running"));
    assert!(ai["selected"].is_null());

    for reply in
        [empty(&client, "/api/ai/models/qwen35-2b/download").await, empty(&client, "/api/ai/load").await, ask(&client, id).await]
    {
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (502, "ENGINE_NOT_RUNNING"));
    }
}

#[tokio::test]
async fn with_nothing_ready_a_question_asks_for_ai_setup() {
    let app = TestApp::new();
    app.model.uninstall();
    let (client, id) = app.connected("a@example.com").await;

    let reply = ask(&client, id).await;

    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (422, "NO_MODEL"));
    assert_eq!(app.model.calls(), 0);
    assert_eq!(empty(&client, "/api/ai/load").await.code(), "NO_MODEL");
}

#[tokio::test]
async fn a_computer_with_too_little_memory_refuses_the_model() {
    let app = TestApp::new();
    app.machine.0.lock().unwrap().memory_gb = 3.9;
    let (client, id) = app.connected("a@example.com").await;

    assert_eq!(state(&ai(&client).await, "qwen35-2b"), "too_little_memory");
    let select = client.put("/api/ai/selected", &json!({ "modelId": "qwen35-2b" })).await;
    assert_eq!((select.status.as_u16(), select.code().as_str()), (422, "MODEL_NOT_READY"));
    let download = empty(&client, "/api/ai/models/qwen35-2b/download").await;
    assert_eq!((download.status.as_u16(), download.code().as_str()), (422, "CANNOT_DOWNLOAD"));
    assert_eq!(ask(&client, id).await.code(), "NO_MODEL");
}

#[tokio::test]
async fn too_little_disk_blocks_the_download() {
    let app = TestApp::new();
    app.model.uninstall();
    app.machine.0.lock().unwrap().free_disk_bytes = 1_200_000_000;
    let client = app.signed_in("a@example.com").await;

    let reply = empty(&client, "/api/ai/models/qwen35-2b/download").await;

    assert_eq!(reply.status, 422);
    assert_eq!(reply.json()["error"]["message"], "Needs 3 GB free; 1.2 GB is free.");
    assert!(app.model.state.lock().unwrap().downloads.is_empty());
}

#[tokio::test]
async fn the_selected_model_is_used_by_the_next_question_and_is_prewarmed() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT 1"));
    app.model.push(sql_reply("SELECT 2"));

    assert_eq!(ask(&client, id).await.ok()["model"], LIGHT);
    assert_eq!(client.put("/api/ai/selected", &json!({ "modelId": "qwen35-2b" })).await.status, 204);
    assert_eq!(ask(&client, id).await.ok()["model"], STANDARD);

    assert_eq!(app.model.state.lock().unwrap().models, [LIGHT, STANDARD]);
    assert_eq!(empty(&client, "/api/ai/load").await.status, 202);
    until(&client, "/api/ai", |_| app.model.state.lock().unwrap().loads.contains(&STANDARD.to_string())).await;
    assert_eq!(ai(&client).await["selected"], "qwen35-2b");
}

#[tokio::test]
async fn a_selected_model_that_went_away_is_not_silently_replaced() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    client.put("/api/ai/selected", &json!({ "modelId": "qwen25coder-15b" })).await.ok();
    app.model.uninstall();
    app.model.install(STANDARD, None);

    assert_eq!(ask(&client, id).await.code(), "NO_MODEL");
}

#[tokio::test]
async fn only_catalog_ids_can_be_selected_or_downloaded() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    for model_id in [json!("nope"), json!(STANDARD), json!("gpt-oss:120b-cloud"), json!(""), json!(null)] {
        let select = client.put("/api/ai/selected", &json!({ "modelId": model_id })).await;
        assert_eq!((select.status.as_u16(), select.code().as_str()), (422, "MODEL_NOT_READY"), "{model_id}");
    }
    for id in ["nope", "qwen3.5%3A2b-q4_K_M", "gpt-oss%3A120b-cloud"] {
        assert_eq!(empty(&client, &format!("/api/ai/models/{id}/download")).await.code(), "CANNOT_DOWNLOAD", "{id}");
    }
    assert!(app.model.state.lock().unwrap().downloads.is_empty());
}

#[tokio::test]
async fn download_is_accepted_goes_on_alone_and_can_be_stopped() {
    let app = TestApp::new();
    app.model.uninstall();
    let gate = Arc::new(Semaphore::new(0));
    app.model.state.lock().unwrap().gate = Some(gate.clone());
    let client = app.signed_in("a@example.com").await;
    let url = "/api/ai/models/qwen25coder-15b/download";

    assert_eq!(empty(&client, url).await.status, 202);
    assert_eq!(empty(&client, url).await.status, 202);
    let during = until(&client, "/api/ai", |ai| model(ai, "qwen25coder-15b")["percent"] == 49).await;
    assert_eq!(state(&during, "qwen25coder-15b"), "downloading");
    gate.add_permits(2);
    until(&client, "/api/ai", |ai| state(ai, "qwen25coder-15b") == "ready").await;
    assert_eq!(app.model.state.lock().unwrap().downloads, [LIGHT], "asked once, pulled once");

    let url = "/api/ai/models/qwen35-2b/download";
    assert_eq!(empty(&client, url).await.status, 202);
    until(&client, "/api/ai", |ai| model(ai, "qwen35-2b")["percent"] == 50).await;
    assert_eq!(client.delete(url).await.status, 204);
    until(&client, "/api/ai", |ai| state(ai, "qwen35-2b") == "not_installed").await;
    assert!(app.model.cancelled.load(Ordering::SeqCst));
}

#[tokio::test]
async fn options_are_app_wide_validated_and_reach_the_next_question() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    let defaults = client.get("/api/ai/options").await.ok();
    assert_eq!(defaults["options"]["contextTokens"], 8192);
    assert_eq!(defaults["defaults"].get("enginePort"), None);

    for bad in [
        json!({ "contextTokens": 100 }),
        json!({ "maxOutputTokens": 1 }),
        json!({ "maxRepairs": 9 }),
        json!({ "keepAlive": "forever" }),
        json!({ "keepAlive": null }),
        json!({ "gpuLayers": -1 }),
        json!({ "threads": 0 }),
        json!({ "modelTimeoutSeconds": 1 }),
    ] {
        let reply = client.put("/api/ai/options", &bad).await;
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (400, "INVALID"), "{bad}");
    }

    let body = json!({
        "contextTokens": 4096, "maxOutputTokens": 700, "keepAlive": "5m", "think": false, "gpuLayers": 0, "threads": 2,
        "modelTimeoutSeconds": 600, "maxRepairs": 0,
    });
    assert_eq!(client.put("/api/ai/options", &body).await.ok(), body);

    let other = app.signed_in("b@example.com").await;
    assert_eq!(other.get("/api/ai/options").await.ok()["options"]["contextTokens"], 4096);

    app.model.push(sql_reply("SELECT 1"));
    ask(&client, id).await.ok();
    let expected = AiOptions {
        context_tokens: 4096,
        max_output_tokens: 700,
        keep_alive: "5m".into(),
        think: false,
        gpu_layers: Some(0),
        threads: Some(2),
        model_timeout_seconds: 600,
        max_repairs: 0,
    };
    assert_eq!(app.model.request(0).options, expected);
}

// ADR 0004, N1: the AI settings are for the whole computer, so only the first account changes them.

#[tokio::test]
async fn n1_second_account_cannot_change_options_select_or_download() {
    let app = TestApp::new();
    app.model.install(LIGHT, None);
    let owner = app.signed_in("a@example.com").await;
    let other = app.signed_in("b@example.com").await;
    let before = owner.get("/api/ai/options").await.ok()["options"].clone();

    let download = "/api/ai/models/qwen35-2b/download";
    for reply in [
        other.put("/api/ai/options", &json!({ "contextTokens": 4096 })).await,
        // Refused before the body is looked at.
        other.put("/api/ai/options", &json!({ "contextTokens": 1 })).await,
        other.put("/api/ai/selected", &json!({ "modelId": "qwen25coder-15b" })).await,
        empty(&other, download).await,
        other.delete(download).await,
    ] {
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (403, "FORBIDDEN"));
    }
    assert_eq!(owner.get("/api/ai/options").await.ok()["options"], before);
    assert!(app.model.state.lock().unwrap().downloads.is_empty());

    // Reading the status and loading the chosen model stay open to everyone signed in.
    assert_eq!(ai(&other).await["engine"]["state"], "running");
    assert_eq!(other.get("/api/ai/options").await.ok()["canChange"], false);
    assert_eq!(owner.get("/api/ai/options").await.ok()["canChange"], true);
    assert_eq!(empty(&other, "/api/ai/load").await.status, 202);
}

#[tokio::test]
async fn n1_owner_can_still_change_options() {
    let app = TestApp::new();
    app.model.install(LIGHT, None);
    let owner = app.signed_in("a@example.com").await;
    app.signed_in("b@example.com").await;

    let saved = owner.put("/api/ai/options", &json!({ "contextTokens": 4096 })).await.ok();
    assert_eq!(saved["contextTokens"], 4096);
    assert_eq!(saved.get("enginePort"), None);
    assert_eq!(owner.put("/api/ai/selected", &json!({ "modelId": "qwen25coder-15b" })).await.status, 204);
    let download = "/api/ai/models/qwen35-2b/download";
    assert_eq!(empty(&owner, download).await.status, 202);
    assert_eq!(owner.delete(download).await.status, 204);
}
