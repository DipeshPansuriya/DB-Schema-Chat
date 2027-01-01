//! The shared parts of the pictures of how tables relate (PLAN.md section 17, web/map.js). They are run as the binary
//! serves them, not looked for as text, because what matters is what they give; so these tests need `node` on the PATH.

use std::io::Write;
use std::process::{Command, Stdio};

use dbsc_web::APP_JS;
use serde_json::{Value, json};

/// The served script from one line to just before another.
fn between(start: &str, end: &str) -> &'static str {
    let from = APP_JS.find(start).expect("start marker");
    let to = from + APP_JS[from..].find(end).expect("end marker");
    &APP_JS[from..to]
}

/// What `expression` gives, with the map helpers, the chart's drawing helpers and a stand-in for the page.
fn run(expression: &str) -> Value {
    // An element is kept as its tag, its attributes and what is inside it.
    let page = "const document = { createElementNS: (space, tag) => ({ tag, set: {}, inside: [],
        setAttribute(name, value) { this.set[name] = String(value); }, append(...nodes) { this.inside.push(...nodes); } }) };";
    let script = format!(
        "{page}\n{}\n{}\nprocess.stdout.write(JSON.stringify({expression}));\n",
        between("function resultsSvg(", "// Bars lying flat"),
        between("// ---- map ----", "// ---- end of map ----"),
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
fn a_join_end_is_split_by_the_stored_table_names() {
    let tables = json!([
        { "schema": "shop", "name": "ord" },
        { "schema": "shop", "name": "ord.ln" },
        { "schema": "my.data", "name": "cust" },
        { "schema": "shop", "name": "Item" },
        { "schema": "shop", "name": "item" },
        { "schema": "a.b", "name": "c" },
        { "schema": "a", "name": "b.c" },
    ]);
    for (end, schema, name, column, stored) in [
        ("shop.ord.o_id", "shop", "ord", "o_id", true),
        ("shop.ord.ln.o_id", "shop", "ord.ln", "o_id", true),
        ("my.data.cust.c.id", "my.data", "cust", "c.id", true),
        ("SHOP.ORD.o_id", "shop", "ord", "o_id", true),
        ("shop.item.id", "shop", "item", "id", true),
        ("shop.Item.id", "shop", "Item", "id", true),
        ("shop.cur_mst.cur_cd", "shop", "cur_mst", "cur_cd", false),
        // Two tables written the same way: the first stored one. Only a case apart, the same.
        ("a.b.c.id", "a.b", "c", "id", true),
        ("Shop.ITEM.id", "shop", "Item", "id", true),
    ] {
        let got = run(&format!("mapEnd({}, mapIndex({tables}))", json!(end)));
        assert_eq!((&got["schema"], &got["name"], &got["column"]), (&json!(schema), &json!(name), &json!(column)), "{end}");
        let table = if stored { json!({ "schema": schema, "name": name }) } else { Value::Null };
        assert_eq!(got["table"], table, "{end}");
    }
}

#[test]
fn a_join_has_a_word_and_a_line() {
    for (join, word, line) in [
        (json!({ "origin": "fk", "confirmed": true, "excluded": false }), "foreign key", "map-solid"),
        (json!({ "origin": "fk", "confirmed": false }), "foreign key", "map-solid"),
        (json!({ "origin": "inferred", "confirmed": true }), "confirmed", "map-solid"),
        (json!({ "origin": "diagram", "confirmed": false }), "guess", "map-guess"),
        (json!({ "origin": "fk", "confirmed": true, "excluded": true }), "marked wrong", "map-wrong"),
        (json!({ "origin": "user", "confirmed": false, "excluded": true }), "marked wrong", "map-wrong"),
    ] {
        assert_eq!(run(&format!("mapJoin({join})")), json!({ "word": word, "line": line }), "{join}");
    }
}

#[test]
fn a_box_holds_its_lines_of_text_as_text() {
    let got = run("mapBox(10, 20, 150, 44, ['<cur_mst>', 'not stored'], 'map-gone')");
    assert_eq!(got["tag"], "g");
    assert_eq!(got["set"]["class"], "map-box map-gone");
    let rect = &got["inside"][0];
    assert_eq!(rect["tag"], "rect");
    assert_eq!(rect["set"], json!({ "x": "10", "y": "20", "width": "150", "height": "44", "rx": "6" }));
    let lines: Vec<&Value> = got["inside"].as_array().unwrap()[1..].iter().map(|text| &text["inside"][0]).collect();
    assert_eq!(lines, ["<cur_mst>", "not stored"]);
    // A name too long for the box is cut, and the whole name is its title.
    let long = run("mapBox(0, 0, 80, 28, ['a_very_long_table_name'])");
    assert_eq!(long["set"]["class"], "map-box");
    assert!(long["inside"][1]["inside"][0].as_str().unwrap().ends_with('…'));
    assert_eq!(long["inside"][1]["inside"][1]["inside"][0], "a_very_long_table_name");
}

#[test]
fn a_line_runs_through_its_points_with_an_arrow_at_the_last() {
    let got = run("mapLine([[0, 0], [20, 0], [20, 30]], 'map-guess')");
    assert_eq!(got["set"]["class"], "map-line map-guess");
    assert_eq!(got["inside"][0]["set"]["d"], "M0 0L20 0L20 30");
    // Drawn as a path of its own, pointing the way the last piece runs: here downwards.
    assert_eq!(got["inside"][1]["set"], json!({ "class": "map-head", "d": "M16 23L20 30L24 23" }));
    let left = run("mapLine([[40, 8], [0, 8]], 'map-solid')");
    assert_eq!(left["inside"][1]["set"]["d"], "M7 4L0 8L7 12");
}
