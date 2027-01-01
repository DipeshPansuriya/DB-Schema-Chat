//! What an upload is refused with (screen test D3, D4, D8).

mod common;

use common::*;

fn refusal(reply: &Reply) -> (u16, String, String) {
    (reply.status.as_u16(), reply.code(), reply.json()["error"]["message"].as_str().unwrap().to_string())
}

/// D4: far over the limit the whole request is cut off, and the answer is the one of a file just over it.
#[tokio::test]
async fn a_file_over_the_request_limit_is_too_large_not_invalid() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let url = format!("/api/workspaces/{}/sources", client.new_workspace().await);
    let too_large = (413, "TOO_LARGE".to_string(), "The file is larger than 10 MB.".to_string());

    for size in [10 * 1024 * 1024 + 1024, 12 * 1024 * 1024] {
        assert_eq!(refusal(&client.upload(&url, "file", "d.csv", &vec![b'a'; size]).await), too_large, "{size}");
    }
}

/// D8: a chosen file with nothing in it is not the same as no file.
#[tokio::test]
async fn an_empty_file_is_said_to_be_empty() {
    let app = TestApp::new();
    let client = app.signed_in("a@example.com").await;
    let url = format!("/api/workspaces/{}/sources", client.new_workspace().await);
    let invalid = |message: &str| (400, "INVALID".to_string(), message.to_string());

    assert_eq!(refusal(&client.upload(&url, "file", "empty.csv", b"").await), invalid("The file is empty."));
    assert_eq!(refusal(&client.upload(&url, "file", "", b"").await), invalid("Choose a file."));
    assert_eq!(refusal(&client.upload(&url, "other", "d.csv", b"x").await), invalid("Choose a file."));
}

/// D3: the refusal of another type names SQL too, and SQL files have their own smaller limit.
#[tokio::test]
async fn the_refusals_agree_with_what_is_read() {
    let app = TestApp::new();
    let (client, id) = app.connected("a@example.com").await;
    let url = format!("/api/workspaces/{id}/sources");

    let (status, code, message) = refusal(&client.upload(&url, "file", "x.exe", &[1]).await);
    assert_eq!((status, code.as_str()), (422, "BAD_FILE"));
    assert!(message.contains("SQL"), "{message}");

    let large = client.upload(&url, "file", "d.sql", &vec![b' '; 2 * 1024 * 1024 + 1]).await;
    assert_eq!(refusal(&large), (422, "BAD_FILE".into(), "The SQL file is larger than 2 MB.".into()));
    client.upload(&url, "file", "d.sql", b"COMMENT ON TABLE ord_hdr IS 'Orders';").await.ok();
}
