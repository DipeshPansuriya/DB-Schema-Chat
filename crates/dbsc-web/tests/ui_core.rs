//! The screen's request helper, `api` in web/core.js. It is run as the binary serves it, with `fetch` standing in for
//! the server, because what matters is what would be asked for; so these tests need `node` on the PATH.

use std::io::Write;
use std::process::{Command, Stdio};

use dbsc_web::APP_JS;
use serde_json::{Value, json};

/// For each path: the addresses `fetch` was given, and whether the call was refused.
fn run(paths: &[&str]) -> Vec<Value> {
    let from = APP_JS.find("async function api(").expect("start marker");
    let to = from + APP_JS[from..].find("function field(").expect("end marker");
    let script = format!(
        "const localStorage = {{ getItem: () => null }};
        let asked = [];
        const fetch = async url => {{ asked.push(url); return {{ ok: true, text: async () => '' }}; }};
        {}
        (async () => {{
            const got = [];
            for (const path of {}) {{
                asked = [];
                const refused = await api('GET', path).then(() => false, () => true);
                got.push({{ asked, refused }});
            }}
            process.stdout.write(JSON.stringify(got));
        }})();",
        &APP_JS[from..to],
        json!(paths),
    );
    let mut node = Command::new("node")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("node is needed to run the screen's script");
    node.stdin.take().expect("stdin").write_all(script.as_bytes()).expect("script sent");
    let out = node.wait_with_output().expect("node ran");
    assert!(out.status.success(), "node failed");
    serde_json::from_slice(&out.stdout).expect("JSON")
}

#[test]
fn a_path_of_the_app_is_asked_for_under_api() {
    let paths = [
        "/ai",
        "/auth/registration",
        "/workspaces/12",
        "/workspaces/12/conversations/7/messages/31/rating",
        "/ai/models/qwen2.5-coder:7b/download",
        "/ai/cloud/keys/openai",
        "/deleted-workspaces/3/audit?take=100",
        "/workspaces/12/schema?dialect=postgres",
        "/workspaces/12/schema?dialect=postgres&mode=add",
        "/workspaces/12/knowledge?version=3",
    ];
    for (path, got) in paths.iter().zip(run(&paths)) {
        assert_eq!(got, json!({ "asked": [format!("/api{path}")], "refused": false }), "{path}");
    }
}

#[test]
fn a_path_that_could_leave_api_is_refused_before_any_request() {
    let paths = [
        "",
        "ai",
        "@other.example/x",
        ".other.example/x",
        "https://other.example/x",
        "//other.example/x",
        "/workspaces//12",
        "/..",
        "/workspaces/../../health",
        "/%2e%2e/health",
        "/workspaces/.%2E/health",
        "/workspaces\\..\\health",
        "/workspaces\\12",
        "/workspaces/12#x",
        "/workspaces/12 ",
        "/workspaces/\t12",
        "/workspaces/\n12",
        "/workspaces/\u{0}12",
        "/workspaces/\u{7f}12",
        "/user@other.example",
        "/workspaces/12?take=1#x",
    ];
    for (path, got) in paths.iter().zip(run(&paths)) {
        assert_eq!(got, json!({ "asked": [], "refused": true }), "{path:?}");
    }
}
