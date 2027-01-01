//! "Open in Superset" (PLAN.md 16.9): the setting of a workspace, its address rules, and what public mode does with it.

mod common;

use std::sync::Arc;
use std::time::Instant;

use axum::Router;
use axum::body::Body;
use axum::http::Request;
use common::*;
use dbsc_web::{Parts, public_router};
use serde_json::{Value, json};
use tower::ServiceExt;

const ADDRESS: &str = "https://superset.example.com";
const KEYS: [&str; 3] = ["supersetUrl", "supersetDatabaseId", "supersetSchema"];

fn path(wid: i64) -> String {
    format!("/api/workspaces/{wid}/settings")
}

/// The stored defaults, with these fields on top.
fn settings(more: Value) -> Value {
    let mut body = json!({ "maxRows": 500, "timeoutSeconds": 30, "shareDataValues": true, "shareDataValuesCloud": false, "localOnly": true });
    body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    body
}

async fn stored(client: &Client, wid: i64) -> Value {
    client.get(&format!("/api/workspaces/{wid}")).await.ok()["settings"].take()
}

async fn set_up() -> (TestApp, Client, i64) {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let wid = client.new_workspace().await;
    (app, client, wid)
}

async fn accepts(client: &Client, wid: i64, more: Value) -> Value {
    client.put(&path(wid), &settings(more)).await.ok();
    stored(client, wid).await
}

/// A refused save says `INVALID` and changes nothing, also not the other settings.
async fn refuses(client: &Client, wid: i64, more: Value) {
    let before = stored(client, wid).await;
    let mut body = settings(more.clone());
    body["maxRows"] = 7.into();
    let reply = client.put(&path(wid), &body).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (400, "INVALID"), "{more} {}", reply.text());
    assert_eq!(stored(client, wid).await, before, "{more}");
}

#[tokio::test]
async fn nothing_set_means_off_and_settings_stored_before_still_load() {
    let (app, client, wid) = set_up().await;
    let found = stored(&client, wid).await;
    assert!(KEYS.iter().all(|key| found.get(key).is_none()), "{found}");

    let old = r#"{"maxRows":25,"timeoutSeconds":9,"shareDataValues":false,"shareDataValuesCloud":false,"localOnly":true}"#;
    app.store.connect().unwrap().execute("UPDATE workspaces SET settings_json=?1 WHERE id=?2", (old, wid)).unwrap();
    let found = stored(&client, wid).await;
    assert_eq!((&found["maxRows"], &found["timeoutSeconds"]), (&json!(25), &json!(9)));
    assert!(KEYS.iter().all(|key| found.get(key).is_none()), "{found}");
    // Both empty is off, and is accepted.
    let found = accepts(&client, wid, json!({ "supersetUrl": "", "supersetDatabaseId": null, "supersetSchema": "" })).await;
    assert!(KEYS.iter().all(|key| found.get(key).is_none()), "{found}");
}

#[tokio::test]
async fn a_filled_setting_is_stored_and_a_save_without_it_clears_it() {
    let (_app, client, wid) = set_up().await;
    let found =
        accepts(&client, wid, json!({ "supersetUrl": ADDRESS, "supersetDatabaseId": 3, "supersetSchema": "public" })).await;
    assert_eq!(
        (&found["supersetUrl"], &found["supersetDatabaseId"], &found["supersetSchema"]),
        (&json!(ADDRESS), &json!(3), &json!("public"))
    );
    let found = accepts(&client, wid, json!({})).await;
    assert!(KEYS.iter().all(|key| found.get(key).is_none()), "{found}");
}

#[tokio::test]
async fn the_address_is_https_or_http_on_this_computer_only() {
    let (_app, client, wid) = set_up().await;
    let long = format!("https://{}.com", "a".repeat(188));
    assert_eq!(long.len(), 200);
    for address in [
        ADDRESS,
        "https://superset.example.com:8443",
        "https://example.com/tools/superset",
        "https://10.0.0.5/a_b~c-d.e",
        "https://localhost",
        "http://localhost",
        "http://localhost:8088",
        "http://127.0.0.1:8088/superset",
        long.as_str(),
    ] {
        let found = accepts(&client, wid, json!({ "supersetUrl": address, "supersetDatabaseId": 1 })).await;
        assert_eq!(found["supersetUrl"], address);
    }
    // A last "/" is dropped.
    for (typed, kept) in [("https://a.example/", "https://a.example"), ("https://a.example/s/", "https://a.example/s")] {
        let found = accepts(&client, wid, json!({ "supersetUrl": typed, "supersetDatabaseId": 1 })).await;
        assert_eq!(found["supersetUrl"], kept);
    }

    let too_long = format!("https://{}.com", "a".repeat(189));
    for address in [
        "javascript:alert(1)",
        "data:text/html,x",
        "file:///etc/hosts",
        "ftp://superset.example.com",
        "superset.example.com",
        "//superset.example.com",
        "HTTPS://superset.example.com",
        "http://superset.example.com",
        "http://127.0.0.2",
        "http://localhost.example.com",
        "https://",
        "https:///path",
        "https://user@superset.example.com",
        "https://user:secret@superset.example.com",
        "https://superset.example.com?x=1",
        "https://superset.example.com/s?",
        "https://superset.example.com#a",
        "https://superset.example.com/a b",
        " https://superset.example.com",
        "https://superset.example.com ",
        "https://superset.example.com\\x",
        "https://superset.example.com/%2e%2e",
        "https://superset.example.com/a/../b",
        "https://superset.example.com/./b",
        "https://superset.example.com/a//b",
        "https://superset.example.com//",
        "https://superset.example.com:",
        "https://superset.example.com:0",
        "https://superset.example.com:65536",
        "https://superset.example.com:80a",
        "https://a:1:2",
        "https://[::1]",
        "https://sup\u{e9}rset.example.com",
        "https://superset.example.com\n",
        "https://superset.\texample.com",
        "https://superset.example.com\u{0}",
        too_long.as_str(),
    ] {
        refuses(&client, wid, json!({ "supersetUrl": address, "supersetDatabaseId": 1 })).await;
    }
}

#[tokio::test]
async fn the_address_and_the_database_number_go_together() {
    let (_app, client, wid) = set_up().await;
    refuses(&client, wid, json!({ "supersetUrl": ADDRESS })).await;
    refuses(&client, wid, json!({ "supersetDatabaseId": 3 })).await;
    for number in [1, 2_147_483_647_i64] {
        let found = accepts(&client, wid, json!({ "supersetUrl": ADDRESS, "supersetDatabaseId": number })).await;
        assert_eq!(found["supersetDatabaseId"], number);
    }
    for number in [0, -1, 2_147_483_648_i64] {
        refuses(&client, wid, json!({ "supersetUrl": ADDRESS, "supersetDatabaseId": number })).await;
    }
}

#[tokio::test]
async fn the_schema_is_at_most_128_characters_without_control_characters() {
    let (_app, client, wid) = set_up().await;
    let with = |schema: &str| json!({ "supersetUrl": ADDRESS, "supersetDatabaseId": 1, "supersetSchema": schema });
    for schema in ["public", "Sales data", &"\u{e9}".repeat(128)] {
        assert_eq!(accepts(&client, wid, with(schema)).await["supersetSchema"], schema);
    }
    for schema in [&"a".repeat(129), "a\nb", "a\u{0}", "a\u{7f}"] {
        refuses(&client, wid, with(schema)).await;
    }
}

#[tokio::test]
async fn another_account_can_neither_read_nor_save_it() {
    let (app, client, wid) = set_up().await;
    accepts(&client, wid, json!({ "supersetUrl": ADDRESS, "supersetDatabaseId": 3 })).await;
    let other = app.signed_in("b@example.com").await;
    assert_eq!(other.get(&format!("/api/workspaces/{wid}")).await.status.as_u16(), 404);
    let body = settings(json!({ "supersetUrl": "https://other.example.com", "supersetDatabaseId": 1 }));
    assert_eq!(other.put(&path(wid), &body).await.status.as_u16(), 404);
    assert_eq!(stored(&client, wid).await["supersetUrl"], ADDRESS);
}

// ----- Public mode: off for everyone -----

const HOST: &str = "dbchat.example.com";
const OWNER: &str = "owner@example.com";
const PASSWORD: &str = "MARKER-owner-password";

fn public() -> (TestApp, Router) {
    let app = TestApp::new();
    assert_eq!(dbsc_web::seed_owner(&app.store, Some(OWNER.into()), Some(PASSWORD.into())), Ok(true));
    let start = Instant::now();
    let parts = Parts {
        store: app.store.clone(),
        master_key: Some(app.master_key.clone()),
        limits: Default::default(),
        databases: vec![app.db.clone()],
        engine: app.model.clone(),
        machine: app.machine.clone(),
        cloud: app.cloud.clone(),
        cloud_models: cloud_models(),
        cloud_daily_limit: 100,
        allow_registration: false,
        offer_views: false,
        clock: Arc::new(move || start),
        data_dir: app.data.path().into(),
        port: 5080,
    };
    let router = public_router(parts, HOST).unwrap();
    (app, router)
}

async fn answered(router: &Router, method: &str, path: &str, more: &[(&str, &str)], body: Value) -> (u16, Option<String>, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", HOST)
        .header("x-requested-with", "dbsc")
        .header("content-type", "application/json");
    for (name, value) in more {
        request = request.header(*name, *value);
    }
    let body = if body.is_null() { Body::empty() } else { Body::from(body.to_string()) };
    let response = router.clone().oneshot(request.body(body).unwrap()).await.unwrap();
    let status = response.status().as_u16();
    let cookie = response.headers().get("set-cookie").map(|c| c.to_str().unwrap().split(';').next().unwrap().to_string());
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, cookie, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn public_mode_refuses_the_setting_and_returns_none_that_is_stored() {
    let (app, router) = public();
    let login = json!({ "email": OWNER, "password": PASSWORD });
    let (status, cookie, body) = answered(&router, "POST", "/api/auth/login", &[], login).await;
    assert_eq!(status, 200, "{body}");
    let (cookie, key) = (cookie.unwrap(), body["key"].as_str().unwrap().to_string());
    let signed = [("cookie", cookie.as_str()), ("x-dbsc-key", key.as_str())];
    let (_, _, made) = answered(&router, "POST", "/api/workspaces", &signed, json!({ "name": "Shop" })).await;
    let wid = made["id"].as_i64().unwrap();

    // The demo's owner too.
    for more in [
        json!({ "supersetUrl": ADDRESS, "supersetDatabaseId": 3 }),
        json!({ "supersetUrl": ADDRESS }),
        json!({ "supersetDatabaseId": 3 }),
        json!({ "supersetSchema": "public" }),
    ] {
        let (status, _, body) = answered(&router, "PUT", &path(wid), &signed, settings(more.clone())).await;
        assert_eq!((status, &body["error"]["code"]), (422, &json!("DEMO_LIMIT")), "{more} {body}");
    }
    // The other settings are saved as before.
    let (status, _, body) = answered(&router, "PUT", &path(wid), &signed, settings(json!({ "maxRows": 7 }))).await;
    assert_eq!(status, 200, "{body}");

    // A value stored before the app ran as a demo is not given out.
    app.store
        .connect()
        .unwrap()
        .execute(
            "UPDATE workspaces SET settings_json=json_set(settings_json, '$.supersetUrl', ?1, '$.supersetDatabaseId', 3,
             '$.supersetSchema', 'public') WHERE id=?2",
            (ADDRESS, wid),
        )
        .unwrap();
    let (_, _, workspace) = answered(&router, "GET", &format!("/api/workspaces/{wid}"), &signed, Value::Null).await;
    let found = &workspace["settings"];
    assert_eq!(found["maxRows"], 7);
    assert!(KEYS.iter().all(|key| found.get(key).is_none()), "{found}");
    assert!(!workspace.to_string().contains("superset"), "{workspace}");
}
