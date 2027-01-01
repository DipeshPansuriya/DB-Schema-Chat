//! "Open in Superset" on the screen (PLAN.md 16.9): the link, its card in Settings and its place under an answer.
//! The part is run as the binary serves it, so these tests need `node` on the PATH.

use std::io::Write;
use std::process::{Command, Stdio};

use dbsc_web::{APP_CSS, APP_JS};
use serde_json::{Value, json};

/// The part of the served script between its two marker lines.
fn part() -> &'static str {
    let from = APP_JS.find("// ---- open in Superset ----").expect("start marker");
    let to = APP_JS.find("// ---- end of open in Superset ----").expect("end marker");
    &APP_JS[from..to]
}

/// Enough of a page for the part: `el` gives plain objects, and `text` reads what a person would see.
const PAGE: &str = r#"
let hosted = false;
const el = (tag, props, ...children) => ({
  tag, ...props, children: children.filter(c => c !== null && c !== undefined && c !== false), listeners: {},
  addEventListener(kind, run) { this.listeners[kind] = run; },
  replaceChildren(...nodes) { this.children = nodes; },
});
const field = (label, props, hint) => { const input = el('input', props); return [el('label', {}, label, input, hint), input]; };
const card = (title, ...children) => el('section', {}, el('h2', {}, title), ...children);
const text = node => (typeof node === 'string' ? node : node.children.map(text).join(''));
const find = (node, tag) => typeof node === 'string' ? null : node.tag === tag ? node : node.children.map(c => find(c, tag)).find(Boolean) ?? null;
let copied = null;
let refuseCopy = false;
Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { clipboard: { writeText: async t => {
  if (refuseCopy) throw new Error('no');
  copied = t;
} } } });
const S = { supersetUrl: 'https://superset.example.com', supersetDatabaseId: 3, supersetSchema: 'public' };
"#;

/// Runs `body`, which ends in `return`, with the part loaded.
fn run(body: &str) -> Value {
    let script =
        format!("{PAGE}\n{}\n(async () => {{ {body} }})().then(r => process.stdout.write(JSON.stringify(r)));\n", part());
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
fn the_link_is_built_from_the_stored_values_and_the_sql() {
    let links = run(r#"
        return [
            supersetLink(S, 'SELECT 1'),
            supersetLink({ supersetUrl: 'http://localhost:8088/tools/bi', supersetDatabaseId: 1 }, 'SELECT 1'),
            supersetLink({ supersetUrl: 'http://127.0.0.1:8088', supersetDatabaseId: 2147483647 }, 'SELECT 1'),
        ];
    "#);
    assert_eq!(
        links,
        json!([
            { "href": "https://superset.example.com/sqllab/?dbid=3&sql=SELECT%201&schema=public", "copy": false },
            { "href": "http://localhost:8088/tools/bi/sqllab/?dbid=1&sql=SELECT%201", "copy": false },
            { "href": "http://127.0.0.1:8088/sqllab/?dbid=2147483647&sql=SELECT%201", "copy": false },
        ])
    );
}

#[test]
fn any_sql_and_schema_arrive_unchanged_and_nothing_runs() {
    let sql = "SELECT 'a&autorun=true#%+ \u{e9}\u{4e2d}' AS \"x\"\nFROM t";
    let schema = "a b&autorun=true";
    let got = run(&format!(
        r#"const url = new URL(supersetLink({{ ...S, supersetSchema: {} }}, {}).href);
           return [[...url.searchParams.keys()], url.searchParams.get('sql'), url.searchParams.get('schema'), url.host, url.pathname, url.hash];"#,
        json!(schema),
        json!(sql),
    ));
    assert_eq!(got, json!([["dbid", "sql", "schema"], sql, schema, "superset.example.com", "/sqllab/", ""]));
}

#[test]
fn a_stored_value_that_breaks_a_rule_makes_no_link() {
    let addresses = [
        "",
        "javascript:alert(1)",
        "JavaScript://superset.example.com/%0aalert(1)",
        "data:text/html,x",
        "ftp://superset.example.com",
        "file:///etc/hosts",
        "//superset.example.com",
        "superset.example.com",
        "http://superset.example.com",
        "http://localhost.example.com",
        "http://127.1",
        "https://user@superset.example.com",
        "https://user:secret@superset.example.com",
        "https://superset.example.com?x=1",
        "https://superset.example.com#a",
        "https://superset.example.com/a b",
        "https://superset.example.com\\@evil.example",
        "https://superset.example.com/..",
        "https://superset.example.com/%2e%2e",
        "https://superset.example.com:99999",
        " https://superset.example.com",
        "https://superset.example.com\n",
        "https://sup\terset.example.com",
        "https://superset.example.com\u{0}",
    ];
    let long = format!("https://{}.com", "a".repeat(189));
    let mut settings: Vec<Value> =
        addresses.iter().chain([&long.as_str()]).map(|a| json!({ "supersetUrl": a, "supersetDatabaseId": 3 })).collect();
    let good = "https://superset.example.com";
    settings.push(json!({}));
    settings.push(json!({ "supersetUrl": [good], "supersetDatabaseId": 3 }));
    settings.push(json!({ "supersetUrl": good }));
    for number in [json!(0), json!(-1), json!(1.5), json!("3"), json!(2_147_483_648_i64), json!(null)] {
        settings.push(json!({ "supersetUrl": good, "supersetDatabaseId": number }));
    }
    let got = run(&format!("return {}.map(s => supersetLink(s, 'SELECT 1'));", json!(settings)));
    for (setting, link) in settings.iter().zip(got.as_array().unwrap()) {
        assert_eq!(link, &Value::Null, "{setting}");
    }
    // No checked SQL, no link.
    assert_eq!(
        run("return [supersetLink(S, undefined), supersetLink(S, ''), supersetButton(S, null)];"),
        json!([null, null, null])
    );
}

#[test]
fn a_link_of_more_than_4000_characters_is_not_made() {
    let got = run(r#"
        const base = supersetLink(S, 'x').href.length - 1;
        const fits = supersetLink(S, 'x'.repeat(4000 - base));
        const long = supersetLink(S, 'x'.repeat(4001 - base));
        return [fits.href.length, fits.copy, long];
    "#);
    assert_eq!(got, json!([4000, false, { "href": "https://superset.example.com/sqllab/", "copy": true }]));
}

#[test]
fn the_button_opens_a_new_tab_and_says_what_does_not_apply_there() {
    let got = run(r#"
        const made = supersetButton(S, 'SELECT 1');
        const a = find(made, 'a');
        return [a.href, a.target, a.rel, text(a), text(made), a.listeners.click === undefined];
    "#);
    assert_eq!(
        got,
        json!([
            "https://superset.example.com/sqllab/?dbid=3&sql=SELECT%201&schema=public",
            "_blank",
            "noopener noreferrer",
            "Open in Superset",
            "Open in Superset Runs under your Superset rights, without this app's check. The SQL is put into the link's address, so it can stay in your browser history and in that Superset server's logs. ",
            true,
        ])
    );
}

#[test]
fn a_long_sql_is_copied_and_sql_lab_opens_without_it() {
    let got = run(r#"
        const sql = 'x'.repeat(5000);
        const made = supersetButton(S, sql);
        const a = find(made, 'a');
        const said = () => text(made.children.at(-2));
        const box = () => made.children.at(-1);
        const shown = () => [box().tag, box().hidden, box().readOnly ?? null, box().value === sql];
        const before = box().hidden;
        await a.listeners.click();
        const first = [a.href, a.target, a.rel, text(a), copied === sql, said(), before, box().hidden];
        // The long link carries no SQL, so the button does not say that it does.
        if (text(made).includes("link's address")) throw new Error('said of a link without SQL');
        refuseCopy = true;
        await a.listeners.click();
        const failed = [said(), ...shown()];
        refuseCopy = false;
        await a.listeners.click();
        return [...first, ...failed, said(), box().hidden];
    "#);
    assert_eq!(
        got,
        json!([
            "https://superset.example.com/sqllab/",
            "_blank",
            "noopener noreferrer",
            "Copy SQL and open SQL Lab",
            true,
            "Copied. Paste it into SQL Lab.",
            true,
            true,
            "Copying did not work. Select this text and copy it.",
            "textarea",
            false,
            true,
            true,
            "Copied. Paste it into SQL Lab.",
            true,
        ])
    );
}

#[test]
fn public_mode_has_no_button_and_no_card() {
    let got = run(r#"
        hosted = true;
        const made = supersetCard(S);
        const slot = supersetSlot(S);
        slot.put('SELECT 1', 'SELECT 1');
        return [supersetButton(S, 'SELECT 1'), made.card, made.read(), slot.node.children.length];
    "#);
    // The server returns none of the three in public mode; the card is not there to send any.
    assert_eq!(got, json!([null, null, { "supersetUrl": "", "supersetDatabaseId": null, "supersetSchema": "" }, 0]));
}

#[test]
fn the_link_is_hidden_while_the_sql_is_edited_and_not_run() {
    let got = run(r#"
        const slot = supersetSlot(S);
        const seen = () => (slot.node.hidden || !slot.node.children.length ? null : find(slot.node.children[0], 'a').href);
        const steps = [];
        slot.typed('SELECT 1');
        slot.put('SELECT 1', 'SELECT 1');
        steps.push(seen());
        slot.typed('SELECT 2');
        steps.push(seen());
        slot.typed('SELECT 1');
        steps.push(seen() !== null);
        // A run: nothing while it goes on, then the checked text of what ran.
        slot.typed('SELECT 2');
        slot.put(null, 'SELECT 2');
        steps.push(seen());
        slot.put('SELECT 2 AS two', 'SELECT 2');
        steps.push(seen());
        // Typed on while the run went on: the result's link is not shown for other text.
        slot.typed('SELECT 3');
        slot.put('SELECT 2', 'SELECT 2');
        steps.push(seen());
        return steps;
    "#);
    let link = |sql: &str| format!("https://superset.example.com/sqllab/?dbid=3&sql={sql}&schema=public");
    assert_eq!(got, json!([link("SELECT%201"), null, true, null, link("SELECT%202%20AS%20two"), null]));
}

#[test]
fn the_card_shows_the_stored_values_and_gives_back_what_is_typed() {
    let got = run(r#"
        const made = supersetCard(S);
        const before = made.read();
        const [url, number, schema] = ['label'].flatMap(tag => made.card.children.filter(c => c.tag === tag)).map(l => find(l, 'input'));
        url.value = ' ';
        number.value = '';
        schema.value = ' sales ';
        return [before, made.read(), text(made.card)];
    "#);
    assert_eq!(
        got[0],
        json!({ "supersetUrl": "https://superset.example.com", "supersetDatabaseId": 3, "supersetSchema": "public" })
    );
    assert_eq!(got[1], json!({ "supersetUrl": "", "supersetDatabaseId": null, "supersetSchema": "sales" }));
    let words = got[2].as_str().unwrap();
    for said in [
        "Superset address",
        "https://, or http:// for localhost only.",
        "Database number in Superset",
        "Schema (optional)",
        "Your database must be added in your Superset first.",
        "In Superset, open Datasets and choose your database in the Database filter. The page address then shows value:1 (or another number). That is the number to type here.",
        "If Superset says the database could not be found, the number is wrong.",
        "The SQL runs in Superset under your Superset sign-in and rights. This app's check does not apply there.",
        "The SQL text is put into the link's address, so it can stay in your browser history and in that Superset server's logs.",
    ] {
        assert!(words.contains(said), "{said}: {words}");
    }
}

#[test]
fn settings_and_chat_use_the_part_and_only_the_checked_text() {
    let from = |start: &str, end: &str| {
        let at = APP_JS.find(start).unwrap();
        &APP_JS[at..at + APP_JS[at..].find(end).unwrap()]
    };
    let settings = from("async function settings(view, id)", "await draw();\n}");
    assert!(settings.contains("const superset = supersetCard(s);"));
    assert!(settings.contains("superset.card,"));
    for key in ["supersetUrl", "supersetDatabaseId", "supersetSchema"] {
        assert!(settings.contains(&format!("{key}: linked.{key},")), "{key}");
    }
    let chat = from("function answerCard(", "return { turn, details: panel, rerun };");
    assert!(chat.contains("const link = supersetSlot(workspace.settings);"));
    assert!(chat.contains("link.put(answer.checkedSql, asShown);"));
    assert!(chat.contains("link.put(result.checkedSql, sql);"));
    assert!(chat.contains("editor.addEventListener('input', () => link.typed(editor.value));"));
    // The link stands with the actions of Details, not inside the folded SQL.
    assert!(chat.contains("el('div', { className: 'links superset-links' }, link.node)"));
    // The part takes no SQL of its own, and never asks Superset to run it.
    assert!(!part().contains("answer.sql") && !part().contains("autorun"));
    assert!(APP_CSS.contains(".superset {"));
}
