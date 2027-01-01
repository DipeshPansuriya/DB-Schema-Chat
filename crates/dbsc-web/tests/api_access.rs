//! ApiAccessTests.cs: sign-in, ownership, connection, knowledge and settings.

mod common;

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use aws_lc_rs::hkdf;
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use common::*;
use serde_json::{Value, json};

#[tokio::test]
async fn serves_the_page_and_health() {
    let app = TestApp::new();
    let client = app.client();
    assert!(client.get("/").await.text().contains("app.js"));
    let health = client.get("/api/health/ready").await;
    assert_eq!(health.status, 200);
    assert_eq!(health.text(), r#"{"status":"ready"}"#);
}

#[tokio::test]
async fn api_needs_sign_in_and_the_csrf_header() {
    let app = TestApp::new();
    let reply = app.client().get("/api/workspaces").await;
    assert_eq!(reply.status, 401);
    assert_eq!(reply.json(), json!({ "error": { "code": "UNAUTHORIZED", "message": "Sign in first." } }));
    assert_eq!(app.client().get("/api/auth/me").await.status, 401);

    let mut no_header = app.client();
    no_header.csrf = false;
    let body = json!({ "email": "a@example.com", "password": "correct-horse-battery" });
    let reply = no_header.post("/api/auth/register", &body).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (400, "CSRF"));
    assert_eq!(app.client().post("/api/auth/login", &body).await.status, 401, "nothing was registered");
}

#[tokio::test]
async fn register_rejects_short_password_bad_email_and_duplicate() {
    let app = TestApp::new();
    let client = app.client();
    let register = async |email: &str, password: &str| {
        client.post("/api/auth/register", &json!({ "email": email, "password": password })).await
    };
    assert_eq!(register("a@example.com", "short").await.code(), "INVALID");
    for bad in ["not-an-email", "", "a b@example.com", "a@", "@example.com", "Ann <a@example.com>", "a@b@c"] {
        assert_eq!(register(bad, "correct-horse-battery").await.status, 400, "{bad}");
    }
    assert_eq!(register("a@example.com", &"x".repeat(201)).await.status, 400);
    assert_eq!(register("a@example.com", "correct-horse-battery").await.status, 201);
    let taken = register("A@Example.com", "correct-horse-battery").await;
    assert_eq!((taken.status.as_u16(), taken.code().as_str()), (409, "EMAIL_TAKEN"));

    let bad = client.post("/api/auth/login", &json!({ "email": "a@example.com", "password": "wrong-password-here" })).await;
    assert_eq!((bad.status.as_u16(), bad.code().as_str()), (401, "BAD_LOGIN"));
    let unknown = client.post("/api/auth/login", &json!({ "email": "b@example.com" })).await;
    assert_eq!(unknown.code(), "BAD_LOGIN");
}

#[tokio::test]
async fn the_cookie_signs_in_and_logout_ends_it() {
    let app = TestApp::new();
    let client = app.client();
    let body = json!({ "email": " A@example.com ", "password": "correct-horse-battery" });
    assert_eq!(client.post("/api/auth/register", &body).await.status, 201);
    let login = client.post("/api/auth/login", &json!({ "email": "a@EXAMPLE.com", "password": "correct-horse-battery" })).await;
    let key = client.key.lock().unwrap().clone();
    assert_eq!(login.ok(), json!({ "email": "A@example.com", "key": key }));
    let cookie = login.header("set-cookie").to_ascii_lowercase();
    for part in ["dbsc=", "path=/", "httponly", "samesite=strict"] {
        assert!(cookie.contains(part), "{cookie}");
    }
    assert!(!cookie.contains("example.com"), "the cookie is sealed");
    assert_eq!(client.get("/api/auth/me").await.ok(), json!({ "email": "A@example.com", "isOwner": true }));

    let stolen = client.cookie.lock().unwrap().get("dbsc").unwrap().clone();
    let out = client.send("POST", "/api/auth/logout", None, Vec::new()).await;
    assert_eq!(out.status, 204);
    assert_eq!(client.get("/api/auth/me").await.status, 401);

    // A changed cookie, or one of another installation, is no sign-in.
    client.cookie.lock().unwrap().insert("dbsc".into(), format!("{}x", &stolen[..stolen.len() - 1]));
    assert_eq!(client.get("/api/auth/me").await.status, 401);
    let other = TestApp::new().client();
    *other.key.lock().unwrap() = key;
    other.cookie.lock().unwrap().insert("dbsc".into(), stolen);
    assert_eq!(other.get("/api/auth/me").await.status, 401);
}

/// The status of a GET and of a POST that only a signed-in user may make.
async fn signed_in_answers(client: &Client) -> (u16, u16) {
    let read = client.get("/api/workspaces").await.status.as_u16();
    (read, client.post("/api/workspaces", &json!({ "name": "Shop" })).await.status.as_u16())
}

/// Another program on this computer gets the cookie, never the key (N4).
#[tokio::test]
async fn adm_n4_the_cookie_alone_is_not_signed_in() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let other_port = app.client();
    *other_port.cookie.lock().unwrap() = client.cookie.lock().unwrap().clone();

    let refused = other_port.get("/api/auth/me").await;
    assert_eq!((refused.status.as_u16(), refused.code().as_str()), (401, "UNAUTHORIZED"));
    assert_eq!(signed_in_answers(&other_port).await, (401, 401));
    // Nor can it end the sign-in of the owner of the cookie.
    assert_eq!(other_port.send("POST", "/api/auth/logout", None, Vec::new()).await.status, 204);
    assert_eq!(signed_in_answers(&client).await, (200, 201));
}

#[tokio::test]
async fn adm_n4_a_wrong_key_is_401() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let right = client.key.lock().unwrap().clone();
    let changed = format!("{}{}", if right.starts_with('A') { 'B' } else { 'A' }, &right[1..]);

    for wrong in [changed, right[..right.len() - 1].to_string(), format!("{right}A"), "x".into()] {
        *client.key.lock().unwrap() = wrong.clone();
        assert_eq!(signed_in_answers(&client).await, (401, 401), "{wrong}");
    }
    *client.key.lock().unwrap() = right;
    assert_eq!(signed_in_answers(&client).await, (200, 201));
}

#[tokio::test]
async fn adm_n4_the_key_of_one_sign_in_does_not_open_another() {
    let app = TestApp::new();
    let first = app.signed_in("a@example.com").await;
    let second = app.client();
    let body = json!({ "email": "a@example.com", "password": "correct-horse-battery" });
    second.post("/api/auth/login", &body).await.ok();
    let (one, two) = (first.key.lock().unwrap().clone(), second.key.lock().unwrap().clone());
    assert_eq!((one.len(), two.len()), (43, 43), "32 bytes in base64");
    assert_ne!(one, two, "new at each sign-in");

    *first.key.lock().unwrap() = two;
    *second.key.lock().unwrap() = one;
    assert_eq!(signed_in_answers(&first).await, (401, 401));
    assert_eq!(signed_in_answers(&second).await, (401, 401));
}

/// The box of the sign-in cookie, as `secrets.rs` derives it from the master key: to make a cookie that is due.
fn cookie_box(master_key: &str) -> LessSafeKey {
    let master = STANDARD.decode(master_key).unwrap();
    let mut derived = [0; 32];
    let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, &[]).extract(&master);
    salt.expand(&[b"dbsc sign-in cookie v1"], &AES_256_GCM).unwrap().fill(&mut derived).unwrap();
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &derived).unwrap())
}

fn open_cookie(sealed: &LessSafeKey, value: &str) -> Value {
    let bytes = URL_SAFE_NO_PAD.decode(value).unwrap();
    let (nonce, body) = bytes.split_at(NONCE_LEN);
    let mut body = body.to_vec();
    let nonce = Nonce::try_assume_unique_for_key(nonce).unwrap();
    serde_json::from_slice(sealed.open_in_place(nonce, Aad::empty(), &mut body).unwrap()).unwrap()
}

fn seal_cookie(sealed: &LessSafeKey, identity: &Value) -> String {
    let mut body = serde_json::to_vec(identity).unwrap();
    let nonce = [7; NONCE_LEN];
    sealed.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut body).unwrap();
    URL_SAFE_NO_PAD.encode([nonce.as_slice(), &body].concat())
}

#[tokio::test]
async fn adm_n4_a_renewed_cookie_keeps_its_key() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let key = client.key.lock().unwrap().clone();
    let sealed = cookie_box(&app.master_key);
    let mut identity = open_cookie(&sealed, &client.cookie.lock().unwrap()["dbsc"]);
    assert_eq!(identity["key"], key.as_str());
    identity["until"] = (identity["until"].as_i64().unwrap() - 10 * 24 * 3600).into();
    let due = seal_cookie(&sealed, &identity);
    client.cookie.lock().unwrap().insert("dbsc".into(), due.clone());

    // Without the key the cookie is not renewed.
    let alone = app.client();
    alone.cookie.lock().unwrap().insert("dbsc".into(), due.clone());
    assert_eq!(alone.get("/api/auth/me").await.header("set-cookie"), "");

    assert_eq!(client.get("/api/auth/me").await.status, 200);
    let renewed = client.cookie.lock().unwrap()["dbsc"].clone();
    assert_ne!(renewed, due);
    assert_eq!(open_cookie(&sealed, &renewed)["key"], key.as_str());
    assert_eq!(client.get("/api/auth/me").await.status, 200, "the page's key opens the new cookie");
}

#[tokio::test]
async fn second_user_gets_404_on_first_users_workspace() {
    let app = TestApp::new();
    let first = app.signed_in("first@example.com").await;
    let second = app.signed_in("second@example.com").await;
    let id = first.new_workspace().await;

    assert_eq!(first.get(&format!("/api/workspaces/{id}")).await.status, 200);
    for path in ["", "/connection", "/knowledge", "/sources", "/progress", "/conversations", "/conversations/1", "/audit"] {
        let reply = second.get(&format!("/api/workspaces/{id}{path}")).await;
        assert_eq!((reply.status.as_u16(), reply.code().as_str()), (404, "NOT_FOUND"), "{path}");
    }
    assert_eq!(second.delete(&format!("/api/workspaces/{id}")).await.status, 404);
    assert_eq!(second.put(&format!("/api/workspaces/{id}/connection"), &connection()).await.status, 404);
    for path in ["/ask", "/run", "/introspect"] {
        assert_eq!(second.post(&format!("/api/workspaces/{id}{path}"), &json!({})).await.status, 404, "{path}");
    }
    assert_eq!(second.put(&format!("/api/workspaces/{id}/settings"), &json!({})).await.status, 404);
    assert_eq!(second.upload(&format!("/api/workspaces/{id}/sources"), "file", "d.csv", b"x").await.status, 404);
    assert_eq!(first.get("/api/workspaces/abc").await.status, 404);
    assert_eq!(second.get("/api/workspaces").await.ok(), json!([]));
}

#[tokio::test]
async fn workspaces_are_named_listed_and_deleted() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    for bad in [json!({}), json!({ "name": "   " }), json!({ "name": "x".repeat(101) })] {
        assert_eq!(client.post("/api/workspaces", &bad).await.code(), "INVALID");
    }
    let created = client.post("/api/workspaces", &json!({ "name": " Zoo " })).await;
    assert_eq!(created.status, 201);
    let id = created.json()["id"].as_i64().unwrap();
    assert_eq!(created.header("location"), format!("/api/workspaces/{id}"));
    assert_eq!(created.json(), json!({ "id": id, "name": "Zoo" }));
    let (_, other) = (0, client.new_workspace().await);

    let list = client.get("/api/workspaces").await;
    assert_eq!(
        list.text(),
        format!(
            r#"[{{"id":{other},"name":"Shop","hasConnection":false,"tableCount":0}},{{"id":{id},"name":"Zoo","hasConnection":false,"tableCount":0}}]"#
        )
    );
    assert_eq!(client.delete(&format!("/api/workspaces/{id}")).await.status, 204);
    assert_eq!(client.get(&format!("/api/workspaces/{id}")).await.status, 404);
}

#[tokio::test]
async fn writable_account_is_refused_and_nothing_is_saved() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().rights = vec!["INSERT on public.ord_hdr".into()];
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;

    let reply = client.put(&format!("/api/workspaces/{id}/connection"), &connection()).await;

    assert_eq!(reply.status, 422);
    assert_eq!(
        reply.json(),
        json!({ "error": { "code": "ACCOUNT_CAN_WRITE", "message": "This account can change data. Connect with a read-only account.",
                           "rights": ["INSERT on public.ord_hdr"] } })
    );
    let none = client.get(&format!("/api/workspaces/{id}/connection")).await;
    assert_eq!((none.status.as_u16(), none.code().as_str()), (404, "NOT_FOUND"));
}

#[tokio::test]
async fn unreachable_database_is_a_readable_502() {
    let app = TestApp::new();
    app.db.state.lock().unwrap().unreachable = true;
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;
    let reply = client.put(&format!("/api/workspaces/{id}/connection"), &connection()).await;
    assert_eq!((reply.status.as_u16(), reply.code().as_str()), (502, "DB_UNREACHABLE"));
    assert!(reply.text().contains("Could not reach the database."));
}

#[tokio::test]
async fn connection_input_is_checked_and_trimmed() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let url = format!("/api/workspaces/{}/connection", client.new_workspace().await);

    let kind = client.put(&url, &json!({ "kind": "mysql" })).await;
    assert_eq!(kind.json()["error"]["message"], "Database type is postgres or sqlserver.");
    let other = client.put(&url, &json!({ "kind": "sqlserver" })).await;
    assert_eq!(other.code(), "INVALID", "only the databases given to the app exist");
    for (field, value) in [
        ("host", json!(" ")),
        ("database", json!(null)),
        ("username", json!("")),
        ("password", json!("")),
        ("port", json!(0)),
        ("port", json!(70000)),
    ] {
        let mut body = connection();
        body[field] = value;
        assert_eq!(
            client.put(&url, &body).await.json()["error"]["message"],
            "Fill in host, port, database, user and password.",
            "{field}"
        );
    }
    let body =
        json!({ "kind": "postgres", "host": " db ", "port": 5432, "database": " shop ", "username": " ro ", "password": " pw " });
    assert_eq!(client.put(&url, &body).await.ok(), json!({ "readOnly": true, "rights": [] }));
    let secret = app.db.state.lock().unwrap().secrets.last().unwrap().clone();
    assert_eq!((secret.host.as_str(), secret.database.as_str(), secret.username.as_str()), ("db", "shop", "ro"));
    assert_eq!(secret.password, " pw ");
    assert!(secret.use_tls && !secret.trust_cert, "TLS is on unless said otherwise");
    assert_eq!(
        client.get(&url).await.text(),
        r#"{"kind":"postgres","host":"db","port":5432,"database":"shop","username":"ro","useTls":true,"trustCert":false,"hasPassword":true,"schemaRead":false}"#
    );
}

#[tokio::test]
async fn password_never_comes_back_or_sits_in_clear_in_the_store() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;

    let saved = client.get(&format!("/api/workspaces/{id}/connection")).await.text();
    assert!(saved.contains(r#""hasPassword":true"#));
    assert!(!saved.contains("MARKER"));
    assert_eq!(app.db.state.lock().unwrap().secrets.last().unwrap().password, "MARKER-db-pass", "introspect opens it again");

    for file in std::fs::read_dir(app.data.path()).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        assert!(!bytes.windows(7).any(|w| w == b"MARKER-"));
    }
}

#[tokio::test]
async fn the_provider_endpoints_are_gone() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let body = json!({ "apiKey": "k", "baseUrl": "http://example.com" });
    assert_eq!(client.get("/api/providers").await.status, 404);
    assert_eq!(client.put("/api/providers/ollama", &body).await.status, 404);
}

#[tokio::test]
async fn introspect_fills_knowledge_keeps_user_edits_and_refuses_stale_saves() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;
    let url = format!("/api/workspaces/{id}");
    let introspect = async || client.send("POST", &format!("{url}/introspect"), None, Vec::new()).await;
    assert_eq!(introspect().await.code(), "NO_CONNECTION");
    assert_eq!(client.get(&format!("{url}/knowledge")).await.json()["version"], 0);
    client.put(&format!("{url}/connection"), &connection()).await.ok();
    assert_eq!(introspect().await.ok(), json!({ "added": 1, "removed": 0, "tables": 1, "joins": 0 }));
    assert_eq!(client.get(&url).await.json()["tableCount"], 1);

    let saved = client.get(&format!("{url}/knowledge")).await.ok();
    let mut doc = saved["doc"].clone();
    doc["tables"][0]["meaning"] = "One row per order".into();
    let update = json!({ "version": saved["version"], "doc": doc });
    assert_eq!(client.put(&format!("{url}/knowledge"), &update).await.ok(), json!({ "version": 2 }));
    let stale = client.put(&format!("{url}/knowledge"), &update).await;
    assert_eq!((stale.status.as_u16(), stale.code().as_str()), (409, "STALE"));
    assert_eq!(client.put(&format!("{url}/knowledge"), &json!({ "version": 2 })).await.code(), "INVALID");

    introspect().await.ok();
    let after = client.get(&format!("{url}/knowledge")).await.ok();
    assert_eq!(after["doc"]["tables"][0]["meaning"], "One row per order");

    app.db.state.lock().unwrap().rights = vec!["UPDATE on x".into()];
    assert_eq!(introspect().await.code(), "ACCOUNT_CAN_WRITE", "rights are checked again");
}

#[tokio::test]
async fn settings_are_validated_and_saved() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let url = format!("/api/workspaces/{}", client.new_workspace().await);

    let defaults = client.get(&url).await.ok();
    let both = json!({ "maxRows": 500, "timeoutSeconds": 30, "shareDataValues": true,
                       "shareDataValuesCloud": false, "localOnly": true });
    assert_eq!(defaults["settings"], both);

    let settings = |max: i64, timeout: i64| {
        json!({ "maxRows": max, "timeoutSeconds": timeout, "shareDataValues": false, "shareDataValuesCloud": false,
                "localOnly": true })
    };
    let path = format!("{url}/settings");
    assert_eq!(client.put(&path, &settings(5001, 30)).await.status, 400);
    assert_eq!(client.put(&path, &settings(0, 30)).await.json()["error"]["message"], "Max rows is 1 to 5000.");
    assert_eq!(client.put(&path, &settings(10, 301)).await.status, 400);
    assert_eq!(client.put(&path, &settings(100, 30)).await.ok(), settings(100, 30));
    assert_eq!(client.get(&url).await.json()["settings"], settings(100, 30));
}

#[tokio::test]
async fn a_data_folder_from_before_local_models_still_opens() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let id = client.new_workspace().await;
    app.store
        .connect()
        .unwrap()
        .execute_batch(
            r#"UPDATE workspaces SET settings_json='{"provider":"claude","model":"claude-opus-5-6","effort":"medium","temperature":0,"numCtx":8192,"maxRows":42,"timeoutSeconds":7,"shareDataValues":false,"maxRepairs":1}';
               CREATE TABLE IF NOT EXISTS provider_keys (id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, kind TEXT NOT NULL, secret BLOB, base_url TEXT, UNIQUE(user_id, kind));
               INSERT INTO provider_keys(user_id, kind, secret, base_url) SELECT id, 'ollama', NULL, 'http://example.com' FROM users;"#,
        )
        .unwrap();

    let workspace: Value = client.get(&format!("/api/workspaces/{id}")).await.ok();

    assert_eq!(
        workspace["settings"].to_string(),
        r#"{"maxRows":42,"timeoutSeconds":7,"shareDataValues":false,"shareDataValuesCloud":false,"localOnly":true}"#
    );
    assert!(!client.get("/api/ai/options").await.text().contains("example.com"));
}

async fn delete_workspace(client: &Client, id: i64) {
    assert_eq!(client.delete(&format!("/api/workspaces/{id}")).await.status, 204);
}

#[tokio::test]
async fn a_new_workspace_never_gets_a_used_number() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let first = client.new_workspace().await;
    let highest = client.new_workspace().await;
    // Neither has a line in the audit log.
    delete_workspace(&client, highest).await;
    let next = client.new_workspace().await;
    assert!(next > highest, "{next}");
    delete_workspace(&client, first).await;
    delete_workspace(&client, next).await;
    assert!(client.new_workspace().await > next);
}

/// A number that was deleted before the counter existed is only known from its audit lines.
#[tokio::test]
async fn a_data_folder_from_before_skips_numbers_in_the_audit_log() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    app.store
        .connect()
        .unwrap()
        .execute("INSERT INTO audit_log(user_id, workspace_id, at, sql, verdict) VALUES(1, 7, 'then', 'SELECT 7', 'allowed')", [])
        .unwrap();

    let id = client.new_workspace().await;

    assert_eq!(id, 8);
    assert_eq!(client.get(&format!("/api/workspaces/{id}/audit")).await.ok(), json!([]));
}

/// F-4, the reviewer's input: A asks, deletes the workspace, B makes one and reads its audit log.
#[tokio::test]
async fn a_deleted_workspace_keeps_its_audit_lines() {
    let app = TestApp::new();
    let (first, id) = app.connected("a@example.com").await;
    app.model.push(sql_reply("SELECT * FROM public.ord_hdr WHERE o_id = 4242"));
    first.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": "q" })).await.ok();
    delete_workspace(&first, id).await;

    let second = app.signed_in("b@example.com").await;
    let theirs = second.new_workspace().await;

    assert_ne!(theirs, id);
    assert_eq!(second.get(&format!("/api/workspaces/{theirs}/audit")).await.ok(), json!([]));
    assert_eq!(first.get(&format!("/api/workspaces/{id}/audit")).await.status, 404);
    let db = app.store.connect().unwrap();
    let kept: i64 = db.query_row("SELECT COUNT(*) FROM audit_log WHERE workspace_id=?1", [id], |r| r.get(0)).unwrap();
    assert_eq!(kept, 1);
}
