//! What a person does with their chats: a rating of an answer.

mod common;

use common::*;
use dbsc_core::{Store, rusqlite};
use serde_json::{Value, json};

/// A chat with `turns` answers, written as the app stores them; the ids of the chat and of its answers.
fn chat(app: &TestApp, wid: i64, title: &str, turns: usize) -> (i64, Vec<i64>) {
    let db = app.store.connect().unwrap();
    db.execute("INSERT INTO conversations(workspace_id, title, created_at) VALUES(?1, ?2, ?3)", (wid, title, Store::now()))
        .unwrap();
    let cid = db.last_insert_rowid();
    let turns = (0..turns)
        .map(|n| {
            db.execute(
                "INSERT INTO messages(conversation_id, role, question, status, created_at) VALUES(?1, 'turn', ?2, 'cannot', ?3)",
                (cid, format!("question {n}"), Store::now()),
            )
            .unwrap();
            db.last_insert_rowid()
        })
        .collect();
    (cid, turns)
}

async fn user_with_workspace(app: &TestApp, email: &str) -> (Client, i64) {
    let client = app.signed_in(email).await;
    let wid = client.new_workspace().await;
    (client, wid)
}

async fn ratings(client: &Client, wid: i64, cid: i64) -> Vec<Value> {
    let chat = client.get(&format!("/api/workspaces/{wid}/conversations/{cid}")).await.ok();
    chat.as_array().unwrap().iter().map(|turn| turn["rating"].clone()).collect()
}

fn rating_of(wid: i64, cid: i64, mid: i64) -> String {
    format!("/api/workspaces/{wid}/conversations/{cid}/messages/{mid}/rating")
}

#[tokio::test]
async fn a_rating_is_stored_taken_back_and_comes_back_with_the_chat() {
    let app = TestApp::new();
    let (client, wid) = user_with_workspace(&app, "a@example.com").await;
    let (cid, turns) = chat(&app, wid, "Orders", 2);
    assert_eq!(ratings(&client, wid, cid).await, [Value::Null, Value::Null]);

    for (first, second) in [("up", "down"), ("down", "up")] {
        let answer = client.put(&rating_of(wid, cid, turns[0]), &json!({ "rating": first })).await.ok();
        assert_eq!(answer, json!({ "messageId": turns[0], "rating": first }));
        client.put(&rating_of(wid, cid, turns[1]), &json!({ "rating": second })).await.ok();
        assert_eq!(ratings(&client, wid, cid).await, [first, second]);
    }

    let answer = client.put(&rating_of(wid, cid, turns[0]), &json!({ "rating": null })).await.ok();
    assert_eq!(answer, json!({ "messageId": turns[0], "rating": null }));
    assert_eq!(ratings(&client, wid, cid).await, [Value::Null, json!("up")]);
}

#[tokio::test]
async fn a_rating_is_up_down_or_null_and_nothing_else_is_stored() {
    let app = TestApp::new();
    let (client, wid) = user_with_workspace(&app, "a@example.com").await;
    let (cid, turns) = chat(&app, wid, "Orders", 1);
    client.put(&rating_of(wid, cid, turns[0]), &json!({ "rating": "up" })).await.ok();

    for body in [json!({}), json!({ "rating": "" }), json!({ "rating": "UP" }), json!({ "rating": 1 }), json!({ "rating": true })]
    {
        let reply = client.put(&rating_of(wid, cid, turns[0]), &body).await;
        assert_eq!((reply.status.as_u16(), reply.code()), (400, "INVALID".to_string()), "{body}");
        assert_eq!(reply.json()["error"]["message"], "A rating is up, down or null.");
    }
    assert_eq!(ratings(&client, wid, cid).await, ["up"]);
}

#[tokio::test]
async fn only_an_answer_of_the_own_chat_is_rated() {
    let app = TestApp::new();
    let (client, wid) = user_with_workspace(&app, "a@example.com").await;
    let (cid, turns) = chat(&app, wid, "Orders", 1);
    let (other_chat, other_turns) = chat(&app, wid, "Items", 1);
    let (stranger, strange_wid) = user_with_workspace(&app, "b@example.com").await;
    let (strange_cid, strange_turns) = chat(&app, strange_wid, "Theirs", 1);
    let up = json!({ "rating": "up" });

    // Another account, its own workspace with my numbers, my workspace with its numbers, and another chat's answer.
    for (who, path) in [
        (&stranger, rating_of(wid, cid, turns[0])),
        (&stranger, rating_of(strange_wid, cid, turns[0])),
        (&client, rating_of(wid, strange_cid, strange_turns[0])),
        (&client, rating_of(wid, cid, other_turns[0])),
        (&client, rating_of(wid, other_chat, turns[0])),
        (&client, rating_of(wid, cid, 999_999)),
    ] {
        let reply = who.put(&path, &up).await;
        assert_eq!((reply.status.as_u16(), reply.code()), (404, "NOT_FOUND".to_string()), "{path}");
    }
    assert_eq!(ratings(&client, wid, cid).await, [Value::Null]);
    assert_eq!(ratings(&client, wid, other_chat).await, [Value::Null]);
    assert_eq!(ratings(&stranger, strange_wid, strange_cid).await, [Value::Null]);
}

#[tokio::test]
async fn a_data_folder_from_before_ratings_opens_and_gets_the_column() {
    let dir = tempfile::tempdir().unwrap();
    let old = rusqlite::Connection::open(dir.path().join("app.db")).unwrap();
    old.execute_batch(
        "CREATE TABLE conversations (id INTEGER PRIMARY KEY, workspace_id INTEGER NOT NULL, title TEXT NOT NULL, created_at TEXT NOT NULL);
         CREATE TABLE messages (id INTEGER PRIMARY KEY, conversation_id INTEGER NOT NULL, role TEXT NOT NULL, question TEXT, status TEXT, sql TEXT, explanation TEXT, assumptions_json TEXT, options_json TEXT, model TEXT, created_at TEXT NOT NULL);
         INSERT INTO conversations(id, workspace_id, title, created_at) VALUES(1, 1, 'Orders', 'then');
         INSERT INTO messages(id, conversation_id, role, created_at) VALUES(1, 1, 'turn', 'then');",
    )
    .unwrap();
    drop(old);
    Store::open(dir.path()).unwrap();
    // A second start finds the columns there.
    let db = Store::open(dir.path()).unwrap().connect().unwrap();
    let rating: Option<String> = db.query_row("SELECT rating FROM messages", [], |r| r.get(0)).unwrap();
    assert_eq!(rating, None);
}
