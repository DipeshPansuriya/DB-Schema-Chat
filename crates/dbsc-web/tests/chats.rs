//! What a person does with their chats: a rating of an answer, a new name, a pin.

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
async fn a_data_folder_from_before_ratings_and_pins_opens_and_takes_both() {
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
    let chat: (String, i64) =
        db.query_row("SELECT title, pinned FROM conversations", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(chat, ("Orders".into(), 0));
    let rating: Option<String> = db.query_row("SELECT rating FROM messages", [], |r| r.get(0)).unwrap();
    assert_eq!(rating, None);
}

fn chat_path(wid: i64, cid: i64) -> String {
    format!("/api/workspaces/{wid}/conversations/{cid}")
}

async fn list(client: &Client, wid: i64) -> Vec<(i64, String, bool)> {
    let list = client.get(&format!("/api/workspaces/{wid}/conversations")).await.ok();
    list.as_array()
        .unwrap()
        .iter()
        .map(|c| (c["id"].as_i64().unwrap(), c["title"].as_str().unwrap().to_string(), c["pinned"].as_bool().unwrap()))
        .collect()
}

#[tokio::test]
async fn a_chat_is_renamed_and_pinned_and_the_pinned_come_first() {
    let app = TestApp::new();
    let (client, wid) = user_with_workspace(&app, "a@example.com").await;
    let (first, _) = chat(&app, wid, "First", 1);
    let (second, _) = chat(&app, wid, "Second", 1);
    let (third, _) = chat(&app, wid, "Third", 1);
    let item = |cid, title: &str, pinned| (cid, title.to_string(), pinned);
    assert_eq!(
        list(&client, wid).await,
        [item(third, "Third", false), item(second, "Second", false), item(first, "First", false)]
    );

    let answer = client.put(&chat_path(wid, first), &json!({ "title": "  Sales by month  " })).await.ok();
    assert_eq!(answer, json!({ "id": first, "title": "Sales by month", "pinned": false }));
    let answer = client.put(&chat_path(wid, first), &json!({ "pinned": true })).await.ok();
    assert_eq!(answer, json!({ "id": first, "title": "Sales by month", "pinned": true }));
    assert_eq!(
        list(&client, wid).await,
        [item(first, "Sales by month", true), item(third, "Third", false), item(second, "Second", false)]
    );

    // Both in one call, and a pin taken back.
    let answer = client.put(&chat_path(wid, second), &json!({ "title": "Items", "pinned": true })).await.ok();
    assert_eq!(answer, json!({ "id": second, "title": "Items", "pinned": true }));
    client.put(&chat_path(wid, first), &json!({ "pinned": false })).await.ok();
    assert_eq!(
        list(&client, wid).await,
        [item(second, "Items", true), item(third, "Third", false), item(first, "Sales by month", false)]
    );
}

#[tokio::test]
async fn a_pinned_chat_stays_in_the_list_of_20() {
    let app = TestApp::new();
    let (client, wid) = user_with_workspace(&app, "a@example.com").await;
    let (oldest, _) = chat(&app, wid, "Oldest", 0);
    for n in 0..25 {
        chat(&app, wid, &format!("Chat {n}"), 0);
    }
    client.put(&chat_path(wid, oldest), &json!({ "pinned": true })).await.ok();
    let shown = list(&client, wid).await;
    assert_eq!(shown.len(), 20);
    assert_eq!(shown[0], (oldest, "Oldest".to_string(), true));
    assert_eq!(shown[1].1, "Chat 24");
}

#[tokio::test]
async fn an_11th_pin_in_a_workspace_is_refused() {
    let app = TestApp::new();
    let (client, wid) = user_with_workspace(&app, "a@example.com").await;
    let chats: Vec<i64> = (0..11).map(|n| chat(&app, wid, &format!("Chat {n}"), 0).0).collect();
    for &cid in &chats[..10] {
        client.put(&chat_path(wid, cid), &json!({ "pinned": true })).await.ok();
    }
    // Nothing of a refused call is kept, the new name too.
    let reply = client.put(&chat_path(wid, chats[10]), &json!({ "pinned": true, "title": "Late" })).await;
    assert_eq!((reply.status.as_u16(), reply.code()), (409, "TOO_MANY_PINS".to_string()));
    assert_eq!(reply.json()["error"]["message"], "You can pin 10 chats. Unpin one first.");
    assert!(list(&client, wid).await.contains(&(chats[10], "Chat 10".to_string(), false)));

    // One that is pinned already may be pinned again, and renamed.
    client.put(&chat_path(wid, chats[0]), &json!({ "pinned": true, "title": "Again" })).await.ok();
    // The count is of one workspace.
    let other = client.new_workspace().await;
    let (there, _) = chat(&app, other, "There", 0);
    client.put(&chat_path(other, there), &json!({ "pinned": true })).await.ok();
    client.put(&chat_path(wid, chats[0]), &json!({ "pinned": false })).await.ok();
    client.put(&chat_path(wid, chats[10]), &json!({ "pinned": true })).await.ok();
}

#[tokio::test]
async fn a_name_has_1_to_80_characters_and_no_control_characters() {
    let app = TestApp::new();
    let (client, wid) = user_with_workspace(&app, "a@example.com").await;
    let (cid, _) = chat(&app, wid, "Orders", 0);
    // Counted in characters, not in bytes.
    let longest = "\u{e4}".repeat(80);
    client.put(&chat_path(wid, cid), &json!({ "title": longest })).await.ok();

    let too_long = "x".repeat(81);
    for (body, message) in [
        (json!({ "title": "" }), "Type a name."),
        (json!({ "title": "   " }), "Type a name."),
        (json!({ "title": too_long }), "A name is at most 80 characters."),
        (json!({ "title": "two\nlines" }), "A name cannot hold line breaks or other control characters."),
        (json!({ "title": "nul\u{0}" }), "A name cannot hold line breaks or other control characters."),
        (json!({}), "Send a name, a pin or both."),
        (json!({ "title": null }), "Send a name, a pin or both."),
    ] {
        let reply = client.put(&chat_path(wid, cid), &body).await;
        assert_eq!((reply.status.as_u16(), reply.code()), (400, "INVALID".to_string()), "{body}");
        assert_eq!(reply.json()["error"]["message"], message, "{body}");
    }
    for body in [json!({ "title": 5 }), json!({ "pinned": "yes" })] {
        assert_eq!(client.put(&chat_path(wid, cid), &body).await.status.as_u16(), 400, "{body}");
    }
    assert_eq!(list(&client, wid).await, [(cid, longest, false)]);
}

#[tokio::test]
async fn a_name_holds_no_hidden_or_turning_characters_and_shows_something() {
    let app = TestApp::new();
    let (client, wid) = user_with_workspace(&app, "a@example.com").await;
    let (cid, _) = chat(&app, wid, "Orders", 0);

    let refused = "A name cannot hold line breaks or other control characters.";
    let hidden = [
        '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}', '\u{200e}',
        '\u{200f}', '\u{061c}', '\u{2028}', '\u{2029}', '\u{200b}', '\u{2060}', '\u{feff}',
    ];
    let cases = hidden.iter().map(|c| (format!("Or{c}ders"), refused));
    // Nothing to see: a soft hyphen, fillers and a blank Braille cell.
    let unseen = ["\u{200c}\u{200d}", "\u{200d} \u{200c}", "\u{ad}", "\u{3164}", "\u{2800} \u{2800}", "\u{115f}\u{fe0f}"];
    for (given, message) in cases.chain(unseen.map(|given| (given.to_string(), "Type a name."))) {
        let reply = client.put(&chat_path(wid, cid), &json!({ "title": given })).await;
        assert_eq!((reply.status.as_u16(), reply.code()), (400, "INVALID".to_string()), "{given:?}");
        assert_eq!(reply.json()["error"]["message"], message, "{given:?}");
    }
    assert_eq!(list(&client, wid).await, [(cid, "Orders".to_string(), false)]);
    // Letters of other scripts and a picture are names like any other.
    // The joiners are part of real writing: Gujarati, Hindi, Persian and a picture joined from several.
    for given in ["ઓર્ડર", "طلبات", "📦", "ક્\u{200d}ષ", "क्\u{200c}ष", "می\u{200c}شود", "👩\u{200d}💻"]
    {
        client.put(&chat_path(wid, cid), &json!({ "title": given })).await.ok();
        assert_eq!(list(&client, wid).await, [(cid, given.to_string(), false)]);
    }
}

#[tokio::test]
async fn only_the_own_chat_is_renamed_or_pinned() {
    let app = TestApp::new();
    let (client, wid) = user_with_workspace(&app, "a@example.com").await;
    let (cid, _) = chat(&app, wid, "Mine", 0);
    let (stranger, strange_wid) = user_with_workspace(&app, "b@example.com").await;
    let (strange_cid, _) = chat(&app, strange_wid, "Theirs", 0);
    let body = json!({ "title": "Taken", "pinned": true });
    for (who, path) in [
        (&stranger, chat_path(wid, cid)),
        (&stranger, chat_path(strange_wid, cid)),
        (&client, chat_path(wid, strange_cid)),
        (&client, chat_path(wid, 999_999)),
    ] {
        let reply = who.put(&path, &body).await;
        assert_eq!((reply.status.as_u16(), reply.code()), (404, "NOT_FOUND".to_string()), "{path}");
    }
    assert_eq!(list(&client, wid).await, [(cid, "Mine".to_string(), false)]);
    assert_eq!(list(&stranger, strange_wid).await, [(strange_cid, "Theirs".to_string(), false)]);
}

#[tokio::test]
async fn the_list_says_when_each_chat_was_last_asked_in() {
    let app = TestApp::new();
    let (client, wid) = user_with_workspace(&app, "a@example.com").await;
    let (cid, turns) = chat(&app, wid, "Orders", 2);
    let (empty, _) = chat(&app, wid, "Nothing yet", 0);
    let db = app.store.connect().unwrap();
    db.execute("UPDATE conversations SET created_at='2026-01-01T00:00:00Z'", []).unwrap();
    db.execute("UPDATE messages SET created_at='2026-02-02T00:00:00Z' WHERE id=?1", [turns[0]]).unwrap();
    db.execute("UPDATE messages SET created_at='2026-03-03T00:00:00Z' WHERE id=?1", [turns[1]]).unwrap();

    let list = client.get(&format!("/api/workspaces/{wid}/conversations")).await.ok();
    assert_eq!(
        list,
        json!([
            { "id": empty, "title": "Nothing yet", "pinned": false, "lastAt": "2026-01-01T00:00:00Z" },
            { "id": cid, "title": "Orders", "pinned": false, "lastAt": "2026-03-03T00:00:00Z" },
        ])
    );
}

/// The list of chats reads the latest message of each one: by an index, which an older database gets when it is opened.
#[test]
fn an_older_database_gets_the_index_of_messages_when_it_is_opened() {
    let dir = tempfile::tempdir().expect("folder");
    let count = || {
        let db = dbsc_core::Store::open(dir.path()).expect("open").connect().expect("connect");
        let sql = "SELECT count(*) FROM sqlite_master WHERE type='index' AND name='messages_chat'";
        db.query_row(sql, [], |r| r.get::<_, i64>(0)).expect("count")
    };
    assert_eq!(count(), 1);
    let store = dbsc_core::Store::open(dir.path()).expect("open");
    store.connect().expect("connect").execute_batch("DROP INDEX messages_chat").expect("as made by an older version");
    assert_eq!(count(), 1);
}
