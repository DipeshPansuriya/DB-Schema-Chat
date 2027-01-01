//! A run keeps its place among the database runs until the statement ends, not until its request does (ADR 0004,
//! section 18; R-8).

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use dbsc_core::GuardLimits;
use dbsc_web::{Parts, router};
use serde_json::json;
use tokio::sync::Semaphore;

#[tokio::test]
async fn r3298_r8_a_fifth_run_is_busy_while_four_dropped_ones_still_work() {
    let app = TestApp::new();
    let server = Arc::new(Semaphore::new(0));
    app.db.state.lock().unwrap().allow_sql = true;
    app.db.state.lock().unwrap().server = Some(server.clone());

    // Four users, one run each, because a user has one run at a time. Each request is dropped while its statement runs.
    let mut dropped = Vec::new();
    for n in 0..4 {
        let (client, id) = app.connected(&format!("u{n}@example.com")).await;
        app.model.push(sql_reply("SELECT 1"));
        let (other, url) = (client.clone(), format!("/api/workspaces/{id}/ask"));
        let running = tokio::spawn(async move { other.post(&url, &json!({ "question": "q" })).await.status });
        app.db.until_executed(n + 1).await;
        running.abort();
        let _ = running.await;
        dropped.push((client, id));
    }
    // The line of each ends as stopped at once, whatever the statement still does.
    for (client, id) in &dropped {
        let lines = client.get(&format!("/api/workspaces/{id}/audit")).await.ok();
        assert_eq!(lines.as_array().unwrap().len(), 1);
        assert_eq!(lines[0]["verdict"], "cancelled");
    }

    let (fifth, id) = app.connected("fifth@example.com").await;
    let url = format!("/api/workspaces/{id}/ask");
    app.model.push(sql_reply("SELECT 2"));
    // A run that is let in would wait on the server here: the time limit turns that into a failure.
    let refused = tokio::time::timeout(Duration::from_secs(10), fifth.post(&url, &json!({ "question": "q" })))
        .await
        .expect("the fifth run was let in while four statements still work");
    assert_eq!((refused.status.as_u16(), refused.code().as_str()), (409, "BUSY"));
    assert_eq!(app.db.state.lock().unwrap().executed.len(), 4, "the fifth statement was not sent");

    // One statement ends on the server, and only then is a place free.
    server.add_permits(1);
    tokio::time::sleep(Duration::from_millis(50)).await;
    app.db.state.lock().unwrap().server = None;
    app.model.push(sql_reply("SELECT 2"));
    let answered = fifth.post(&url, &json!({ "question": "q" })).await.ok();
    assert_eq!(answered["status"], "answered");
    server.add_permits(3);
}

/// K-5: a request that goes away frees the user's claim, but not the statement. No second place for that user.
#[tokio::test]
async fn b4_k5_a_user_whose_statement_still_runs_is_busy() {
    let app = TestApp::new();
    let server = Arc::new(Semaphore::new(0));
    app.db.state.lock().unwrap().allow_sql = true;
    app.db.state.lock().unwrap().server = Some(server.clone());

    let (client, id) = app.connected("u@example.com").await;
    let url = format!("/api/workspaces/{id}/ask");
    app.model.push(sql_reply("SELECT 1"));
    let (other, to) = (client.clone(), url.clone());
    let running = tokio::spawn(async move { other.post(&to, &json!({ "question": "q" })).await.status });
    app.db.until_executed(1).await;
    running.abort();
    let _ = running.await;

    app.model.push(sql_reply("SELECT 2"));
    let refused = tokio::time::timeout(Duration::from_secs(10), client.post(&url, &json!({ "question": "q" })))
        .await
        .expect("the user got a second place while the first statement still works");
    assert_eq!((refused.status.as_u16(), refused.code().as_str()), (409, "BUSY"));
    assert_eq!(app.db.state.lock().unwrap().executed.len(), 1, "the second statement was not sent");

    // Another user is not held up.
    let (second, other_id) = app.connected("v@example.com").await;
    app.db.state.lock().unwrap().server = None;
    app.model.push(sql_reply("SELECT 2"));
    let answered = second.post(&format!("/api/workspaces/{other_id}/ask"), &json!({ "question": "q" })).await.ok();
    assert_eq!(answered["status"], "answered");

    // Once the statement has ended on the server, the user runs again.
    server.add_permits(1);
    tokio::time::sleep(Duration::from_millis(50)).await;
    app.model.push(sql_reply("SELECT 2"));
    let answered = client.post(&url, &json!({ "question": "q" })).await.ok();
    assert_eq!(answered["status"], "answered");
}

/// K-7: a `running` line that no run can still own is ended when the app starts; a new one may be a run in work.
#[tokio::test]
async fn b4_k7_an_old_running_line_is_ended_at_start() {
    let app = TestApp::new();
    let (client, id) = app.connected("u@example.com").await;
    let line = |sql: &str, minutes: i64| {
        let at = (chrono::Utc::now() - chrono::Duration::minutes(minutes)).format("%Y-%m-%dT%H:%M:%S.0000000Z").to_string();
        app.store
            .connect()
            .unwrap()
            .execute(
                "INSERT INTO audit_log(user_id, workspace_id, at, sql, verdict, model)
                 SELECT user_id, id, ?1, ?2, 'running', '' FROM workspaces WHERE id=?3",
                (at, sql, id),
            )
            .unwrap();
    };
    line("SELECT old", 11);
    line("SELECT new", 9);

    // The app starts again on the same store.
    let _restarted = router(Parts {
        store: app.store.clone(),
        master_key: Some(app.master_key.clone()),
        limits: GuardLimits::default(),
        databases: vec![app.db.clone()],
        engine: app.model.clone(),
        machine: app.machine.clone(),
        cloud: app.cloud.clone(),
        cloud_models: Vec::new(),
        cloud_daily_limit: 100,
        allow_registration: true,
        offer_views: false,
        clock: Arc::new(Instant::now),
        data_dir: app.data.path().into(),
        port: 5080,
    })
    .unwrap();

    let lines = client.get(&format!("/api/workspaces/{id}/audit")).await.ok();
    let of = |sql: &str| lines.as_array().unwrap().iter().find(|l| l["sql"] == sql).unwrap().clone();
    assert_eq!(
        (of("SELECT old")["verdict"].as_str(), of("SELECT old")["reason"].as_str()),
        (Some("error"), Some("The app stopped before the run ended."))
    );
    assert_eq!(of("SELECT new")["verdict"], "running");
}
