//! `OllamaEngine` against a stub server on loopback (the counterpart of the reference's `EngineTests`).

mod support;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dbsc_core::{
    AiOptions, DownloadProgress, DownloadReport, EngineStatus, InstalledModel, LlmError, LlmRequest, LlmUsage, LocalEngine,
};
use serde_json::json;
use support::*;

const LAST: &str = r#"{"message":{"content":"x"},"done":true,"done_reason":"stop"}"#;

fn quiet() -> DownloadReport {
    Arc::new(|_| {})
}

#[tokio::test]
async fn generate_sends_the_reference_body_streams_and_reports_usage() {
    let stub = Stub::start(|_| {
        lines(&[
            r#"{"message":{"content":"{\"status\":"},"done":false}"#,
            "",
            r#"{"message":{"content":"\"sql\"}"},"done":false}"#,
            r#"{"message":{"content":""},"done":true,"done_reason":"stop","prompt_eval_count":12,"eval_count":5,"load_duration":2000000,"prompt_eval_duration":3000000,"eval_duration":4000000}"#,
        ])
    })
    .await;
    let options = AiOptions {
        context_tokens: 4096,
        max_output_tokens: 700,
        keep_alive: "15m".into(),
        gpu_layers: Some(0),
        threads: Some(3),
        ..stub.options()
    };
    let progress = Arc::new(Mutex::new(Vec::new()));
    let seen = progress.clone();
    let request = LlmRequest { progress: Some(Arc::new(move |n| seen.lock().unwrap().push(n))), ..request(options.clone()) };

    let schema = json!({"type": "object"});
    let result = engine(stub.port, options).generate(standard(), &request, Some(&schema)).await.unwrap();

    assert_eq!(result.text, r#"{"status":"sql"}"#);
    assert_eq!(result.model, "qwen3.5:2b-q4_K_M");
    assert!(!result.cut_off);
    let usage = LlmUsage {
        prompt_tokens: Some(12),
        output_tokens: Some(5),
        load_ms: Some(2),
        prompt_ms: Some(3),
        output_ms: Some(4),
        cost_micro_usd: None,
    };
    assert_eq!(result.usage, Some(usage));
    assert_eq!(*progress.lock().unwrap(), [10, 16]);
    let calls = stub.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!((calls[0].method.as_str(), calls[0].path.as_str()), ("POST", "/api/chat"));
    // Byte for byte what the reference writes: same names, same values, same order.
    assert_eq!(
        calls[0].body,
        concat!(
            r#"{"model":"qwen3.5:2b-q4_K_M","messages":[{"role":"system","content":"rules\n\nschema"},"#,
            r#"{"role":"user","content":"question"}],"stream":true,"think":false,"keep_alive":"15m","truncate":false,"#,
            r#""shift":false,"options":{"num_ctx":4096,"num_gpu":0,"num_thread":3,"temperature":0,"num_predict":700},"#,
            r#""format":{"type":"object"}}"#
        )
    );
}

#[tokio::test]
async fn processor_choices_are_left_to_the_engine_unless_set() {
    let stub = Stub::start(|_| lines(&[LAST])).await;

    stub.engine().generate(standard(), &request(stub.options()), None).await.unwrap();

    let body = stub.calls()[0].json();
    assert!(body["options"].get("num_gpu").is_none() && body["options"].get("num_thread").is_none());
    assert!(body.get("format").is_none());
}

#[tokio::test]
async fn a_prompt_that_cannot_fit_is_not_sent_and_says_so() {
    let stub = Stub::start(|_| lines(&[LAST])).await;
    let options = AiOptions { context_tokens: 4096, ..stub.options() };
    let big = LlmRequest { system: vec!["x".repeat(40_000)], ..request(options.clone()) };

    let error = engine(stub.port, options).generate(standard(), &big, None).await.unwrap_err().to_string();

    assert!(error.contains("context") && error.contains("4096") && error.contains("10002 tokens"), "{error}");
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn the_context_estimate_allows_exactly_what_fits() {
    let stub = Stub::start(|_| lines(&[LAST])).await;
    // 2048 - min(max answer, 512) = 1536 tokens, 4 characters each.
    let options = AiOptions { context_tokens: 2048, ..stub.options() };
    let fits = LlmRequest { system: vec!["x".repeat(6143)], user: "q".into(), ..request(options.clone()) };
    let too_big = LlmRequest { system: vec!["x".repeat(6147)], user: "q".into(), ..request(options.clone()) };

    assert!(engine(stub.port, options.clone()).generate(standard(), &fits, None).await.is_ok());
    assert!(engine(stub.port, options).generate(standard(), &too_big, None).await.is_err());
    assert_eq!(stub.calls().len(), 1);
}

#[tokio::test]
async fn engine_problems_are_plain_and_never_repeat_the_body() {
    let cases = [
        (400, r#"{"error":"longer than the context length; MARKER"}"#, "does not fit"),
        (500, r#"{"error":"model requires more system memory than MARKER"}"#, "Not enough memory"),
        (404, r#"{"error":"model MARKER not found"}"#, "404"),
        (200, r#"{"error":"MARKER went wrong"}"#, "error"),
        (200, r#"{"message":{"content":"{"},"done":false}"#, "cut off"),
        (200, "MARKER not json", "not JSON"),
        (200, "[1]", "not JSON"),
    ];
    for (status, body, says) in cases {
        let stub = Stub::start(move |_| text(status, body)).await;

        let error = stub.engine().generate(standard(), &request(stub.options()), None).await.unwrap_err().to_string();

        assert!(error.contains(says), "{body}: {error}");
        assert!(!error.contains("MARKER"), "{error}");
    }
}

#[tokio::test]
async fn a_reply_that_ran_to_the_length_limit_is_returned_and_marked_cut_off() {
    let stub = Stub::start(|_| {
        lines(&[
            r#"{"message":{"content":"SELECT"},"done":false}"#,
            r#"{"message":{"content":""},"done":true,"done_reason":"length","prompt_eval_count":12,"eval_count":512}"#,
        ])
    })
    .await;

    let result = stub.engine().generate(standard(), &request(stub.options()), None).await.unwrap();

    assert_eq!((result.text.as_str(), result.cut_off), ("SELECT", true));
    let usage = result.usage.unwrap();
    assert_eq!((usage.prompt_tokens, usage.output_tokens), (Some(12), Some(512)));
}

#[tokio::test]
async fn an_answer_longer_than_the_output_limit_is_cut_off() {
    let stub = Stub::start(|_| {
        let piece = format!(r#"{{"message":{{"content":"{}"}},"done":false}}"#, "a".repeat(60_000));
        lines(&[&piece, &piece, &piece, &piece, LAST])
    })
    .await;

    let error = stub.engine().generate(standard(), &request(stub.options()), None).await.unwrap_err();

    assert!(error.to_string().contains("cut off"), "{error}");
}

#[tokio::test]
async fn a_line_without_end_is_not_collected_for_ever() {
    let stub = Stub::start(|_| text(200, "x".repeat(3_000_000))).await;

    let error = stub.engine().generate(standard(), &request(stub.options()), None).await.unwrap_err();

    assert!(error.to_string().contains("cut off"), "{error}");
}

#[tokio::test]
async fn an_engine_that_is_not_there_says_so() {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port(); // closed again here
    let options = AiOptions::default();
    let down = engine(port, options.clone());

    assert!(!down.status().await.unwrap().running);
    assert_eq!(down.installed().await.unwrap_err(), LlmError::EngineNotRunning);
    assert_eq!(down.generate(standard(), &request(options), None).await.unwrap_err(), LlmError::EngineNotRunning);
    assert_eq!(down.load(standard()).await.unwrap_err(), LlmError::EngineNotRunning);
    assert_eq!(down.download(standard(), quiet()).await.unwrap_err(), LlmError::EngineNotRunning);
}

async fn until(flag: &AtomicBool) {
    for _ in 0..200 {
        if flag.load(Ordering::SeqCst) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the server still holds the request");
}

#[tokio::test]
async fn the_model_time_limit_covers_the_whole_streamed_reply() {
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = dropped.clone();
    let stub = Stub::start(move |_| hang_after(r#"{"message":{"content":"{"},"done":false}"#, flag.clone())).await;
    let options = AiOptions { model_timeout_seconds: 1, ..stub.options() };

    let error = engine(stub.port, options.clone()).generate(standard(), &request(options), None).await.unwrap_err().to_string();

    assert!(error.contains("within 1 seconds"), "{error}");
    until(&dropped).await;
}

#[tokio::test]
async fn cancel_stops_the_request() {
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = dropped.clone();
    let stub = Stub::start(move |_| hang_after(r#"{"message":{"content":"{"},"done":false}"#, flag.clone())).await;
    let engine = stub.engine();
    let started = Arc::new(tokio::sync::Notify::new());
    let first = started.clone();
    let request = LlmRequest { progress: Some(Arc::new(move |_| first.notify_one())), ..request(stub.options()) };

    // Cancelling is dropping the future, here once the first piece has arrived.
    let answer = engine.generate(standard(), &request, None);
    futures_util::future::select(answer, std::pin::pin!(started.notified())).await;

    until(&dropped).await;
}

#[tokio::test]
async fn status_and_installed_list_are_read_only_calls() {
    let stub = Stub::start(|path| {
        text(
            200,
            match path {
                "/api/version" => r#"{"version":"0.40.26"}"#,
                "/api/ps" => r#"{"models":[{"name":"qwen2.5-coder:1.5b"}]}"#,
                _ => r#"{"models":[{"name":"qwen3.5:2b-q4_K_M","digest":"abc"}]}"#,
            },
        )
    })
    .await;
    let engine = stub.engine();

    let status = engine.status().await.unwrap();
    let installed = engine.installed().await.unwrap();

    let expected =
        EngineStatus { running: true, version: Some("0.40.26".into()), loaded_model: Some("qwen2.5-coder:1.5b".into()) };
    assert_eq!(status, expected);
    assert_eq!(installed, [InstalledModel { tag: "qwen3.5:2b-q4_K_M".into(), digest: "abc".into() }]);
    assert_eq!(engine.id(), "ollama");
    assert!(stub.calls().iter().all(|c| c.method == "GET" && c.body.is_empty()));
}

#[tokio::test]
async fn load_unloads_another_catalog_model_first_and_leaves_other_apps_models_alone() {
    let stub = Stub::start(|path| match path {
        "/api/ps" => text(200, r#"{"models":[{"name":"qwen2.5-coder:1.5b"},{"name":"someone-elses:7b"}]}"#),
        _ => text(200, "{}"),
    })
    .await;
    let options = AiOptions { context_tokens: 4096, keep_alive: "5m".into(), threads: Some(2), ..stub.options() };

    engine(stub.port, options).load(standard()).await.unwrap();

    let posts: Vec<_> = stub.calls().into_iter().filter(|c| c.method == "POST").collect();
    assert_eq!(posts.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), ["/api/generate", "/api/generate"]);
    assert_eq!(posts[0].body, r#"{"model":"qwen2.5-coder:1.5b","keep_alive":0}"#);
    assert_eq!(posts[1].body, r#"{"model":"qwen3.5:2b-q4_K_M","keep_alive":"5m","options":{"num_ctx":4096,"num_thread":2}}"#);
}

#[tokio::test]
async fn download_pulls_the_catalog_tag_and_reports_progress_over_all_layers() {
    let stub = Stub::start(|_| {
        lines(&[
            r#"{"status":"pulling manifest"}"#,
            r#"{"status":"pulling a","digest":"a","total":1000,"completed":400}"#,
            r#"{"status":"pulling b","digest":"b","total":100,"completed":100}"#,
            r#"{"status":"pulling a","digest":"a","total":1000,"completed":1000}"#,
            r#"{"status":"verifying sha256 digest"}"#,
            r#"{"status":"success"}"#,
        ])
    })
    .await;
    let seen = Arc::new(Mutex::new(Vec::<DownloadProgress>::new()));
    let log = seen.clone();

    stub.engine().download(standard(), Arc::new(move |p| log.lock().unwrap().push(p))).await.unwrap();

    let call = &stub.calls()[0];
    assert_eq!((call.path.as_str(), call.body.as_str()), ("/api/pull", r#"{"model":"qwen3.5:2b-q4_K_M","stream":true}"#));
    let seen = seen.lock().unwrap();
    assert_eq!(seen.iter().filter(|p| !p.verifying).map(|p| p.completed).collect::<Vec<_>>(), [400, 500, 1100]);
    assert!(seen.iter().all(|p| p.total == standard().ollama.bytes));
    assert!(seen.last().unwrap().verifying);
}

#[tokio::test]
async fn a_failed_download_has_a_plain_reason() {
    let cases = [
        (200, r#"{"error":"write /x: no space left on device MARKER"}"#, "disk"),
        (200, r#"{"error":"pull model manifest: MARKER"}"#, "download failed"),
        (200, r#"{"status":"pulling manifest"}"#, "download failed"),
        (200, "[1]", "download failed"),
        (500, "MARKER", "500"),
    ];
    for (status, line, says) in cases {
        let stub = Stub::start(move |_| text(status, line)).await;

        let error = stub.engine().download(standard(), quiet()).await.unwrap_err().to_string();

        assert!(error.contains(says), "{line}: {error}");
        assert!(!error.contains("MARKER"), "{error}");
    }
}

#[tokio::test]
async fn a_silent_download_fails_after_the_model_time_limit_and_a_stopped_one_lets_go() {
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = dropped.clone();
    let stub = Stub::start(move |_| hang_after(r#"{"status":"pulling manifest"}"#, flag.clone())).await;
    let options = AiOptions { model_timeout_seconds: 1, ..stub.options() };

    let error = engine(stub.port, options).download(standard(), quiet()).await.unwrap_err().to_string();
    assert!(error.contains("download failed"), "{error}");
    until(&dropped).await;

    dropped.store(false, Ordering::SeqCst);
    let slow = stub.engine();
    let download = slow.download(standard(), quiet());
    futures_util::future::select(download, std::pin::pin!(tokio::time::sleep(Duration::from_millis(200)))).await;
    until(&dropped).await;
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    let elsewhere = Stub::start(|_| text(200, r#"{"version":"elsewhere"}"#)).await;
    let target = format!("http://127.0.0.1:{}/api/version", elsewhere.port);
    let stub = Stub::start(move |_| {
        let mut reply = text(307, "");
        reply.headers_mut().insert("location", target.parse().unwrap());
        reply
    })
    .await;

    assert!(!stub.engine().status().await.unwrap().running);
    let error = stub.engine().generate(standard(), &request(stub.options()), None).await.unwrap_err().to_string();

    assert!(error.contains("307"), "{error}");
    assert!(elsewhere.calls().is_empty());
}

/// Proxy settings are read from the environment of the process, so this test runs itself again with them set.
#[tokio::test]
async fn no_proxy_is_used() {
    const CHILD: &str = "DBSC_AI_PROXY_CHILD";
    if let Ok(port) = std::env::var(CHILD) {
        let port = port.parse().unwrap();
        // The control: an ordinary client does take the proxy here, so the check below means something.
        let plain = reqwest::Client::new().get(format!("http://127.0.0.1:{port}/control")).send().await.unwrap();
        assert_eq!(plain.text().await.unwrap(), "from the proxy");
        assert_eq!(engine(port, AiOptions::default()).status().await.unwrap().version.as_deref(), Some("direct"));
        return;
    }
    let proxy = Stub::start(|_| text(200, "from the proxy")).await;
    let direct = Stub::start(|_| text(200, r#"{"version":"direct"}"#)).await;
    let address = format!("http://127.0.0.1:{}", proxy.port);
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", "no_proxy_is_used", "--test-threads=1"]).env(CHILD, direct.port.to_string());
    for name in ["HTTP_PROXY", "http_proxy", "HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"] {
        command.env(name, &address);
    }
    command.env_remove("NO_PROXY").env_remove("no_proxy").env_remove("REQUEST_METHOD");

    let output = tokio::task::spawn_blocking(move || command.output().unwrap()).await.unwrap();

    let said = String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success() && said.contains("1 passed"), "{said}");
    assert_eq!(proxy.calls().len(), 1, "only the control goes to the proxy");
}

fn light() -> &'static dbsc_core::ModelEntry {
    dbsc_ai::catalog::find("qwen25coder-15b").unwrap()
}

/// Note 3292: "choose the Light model" is no advice to who has it.
#[tokio::test]
async fn notes3292_no_light_advice_when_light_is_chosen_time_limit() {
    let stub = Stub::start(|_| hang_after(r#"{"message":{"content":"{"},"done":false}"#, Arc::default())).await;
    let options = AiOptions { model_timeout_seconds: 1, ..stub.options() };
    let engine = engine(stub.port, options.clone());
    let said = |model| {
        let (engine, request) = (&engine, request(options.clone()));
        async move { engine.generate(model, &request, None).await.unwrap_err().to_string() }
    };
    let without = "The AI did not finish within 1 seconds. Raise the AI time limit in Settings, Advanced";

    assert_eq!(said(light()).await, format!("{without}."));
    assert_eq!(said(standard()).await, format!("{without}, or choose the Light model."));
}

#[tokio::test]
async fn notes3292_no_light_advice_when_light_is_chosen_memory() {
    let stub = Stub::start(|_| text(500, r#"{"error":"model requires more system memory"}"#)).await;
    let engine = stub.engine();
    let without = "Not enough memory. Close other programs";

    for (model, says) in [(light(), format!("{without}.")), (standard(), format!("{without} or choose the Light model."))] {
        assert_eq!(engine.generate(model, &request(stub.options()), None).await.unwrap_err().to_string(), says);
        assert_eq!(engine.load(model).await.unwrap_err().to_string(), says);
    }
}
