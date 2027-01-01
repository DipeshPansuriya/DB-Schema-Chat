//! The table map on "Your tables" (PLAN.md section 17, A; web/tablemap.js). What is drawn is worked out by functions
//! that give boxes and lines, and those are run here as the binary serves them; so these tests need `node` on the PATH.

use std::io::Write;
use std::process::{Command, Stdio};

use dbsc_web::{APP_CSS, APP_JS};
use serde_json::{Value, json};

const BIGSHOP: &str = include_str!("../../../samples/schema-only/bigshop-postgres.catalog.json");

/// The served script from one line to just before another.
fn between(start: &str, end: &str) -> &'static str {
    let from = APP_JS.find(start).expect("start marker");
    let to = from + APP_JS[from..].find(end).expect("end marker");
    &APP_JS[from..to]
}

/// What `body` returns, with the map helpers and the table map's working out.
fn run(doc: &Value, body: &str) -> Value {
    let script = format!(
        "{}\n{}\nconst data = tableMapData({doc});\nconst pick = name => data.tables.find(t => t.name === name);\n\
         process.stdout.write(JSON.stringify((() => {{ {body} }})()));\n",
        between("// ---- map ----", "// ---- end of map ----"),
        between("// ---- table map ----", "// ---- end of table map ----"),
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

fn bigshop() -> Value {
    serde_json::from_str(BIGSHOP).expect("sample")
}

fn table(name: &str) -> Value {
    json!({ "schema": "s", "name": name, "meaning": "", "excluded": false, "columns": [] })
}

fn join(from: &str, to: &str) -> Value {
    json!({ "from": from, "to": to, "origin": "fk", "confirmed": true, "excluded": false })
}

fn doc(tables: &[&str], joins: Vec<Value>) -> Value {
    json!({ "tables": tables.iter().map(|name| table(name)).collect::<Vec<_>>(), "joins": joins })
}

/// The picture of one table: boxes as [side, x, y, w, h, lines, kind, press, label], and the rest as made.
fn picture(doc: &Value, name: &str, width: u32, pages: &str) -> Value {
    run(doc, &format!("const t = pick({}); return tableMapLayout(data, t, {width}, {pages});", json!(name)))
}

fn boxes<'a>(got: &'a Value, side: &str) -> Vec<&'a Value> {
    got["boxes"].as_array().expect("boxes").iter().filter(|b| b["side"] == side).collect()
}

fn names<'a>(boxes: &[&'a Value]) -> Vec<&'a str> {
    boxes.iter().map(|b| b["lines"][0].as_str().expect("name")).collect()
}

/// Every line of words in the picture: of the boxes and of those beside the lines.
fn words(got: &Value) -> Vec<String> {
    let in_boxes = got["boxes"].as_array().unwrap().iter().flat_map(|b| b["lines"].as_array().unwrap().clone());
    let beside = got["texts"].as_array().unwrap().iter().map(|t| t["text"].clone());
    in_boxes.chain(beside).map(|v| v.as_str().unwrap().to_owned()).collect()
}

#[test]
fn neighbours_are_split_into_the_tables_referred_to_and_those_that_refer() {
    let got = run(
        &bigshop(),
        "const near = tableMapNear(data, pick('emp_mst'));
        return [near.parents.map(n => n.name), near.children.map(n => n.name), near.self.map(p => p.text)];",
    );
    let (parents, children) = (got[0].as_array().unwrap(), got[1].as_array().unwrap());
    assert_eq!((parents.len(), children.len()), (3, 12), "{got}");
    for list in [parents, children] {
        let found: Vec<&str> = list.iter().map(|n| n.as_str().unwrap()).collect();
        assert!(found.windows(2).all(|pair| pair[0] < pair[1]), "sorted by name: {found:?}");
        assert!(!found.contains(&"emp_mst"), "a join to itself is no neighbour");
    }
    assert_eq!(got[2].as_array().unwrap().len(), 1);
}

#[test]
fn a_side_shows_eight_and_pages_through_the_rest() {
    let first = picture(&bigshop(), "emp_mst", 900, "{ parents: 0, children: 0 }");
    let second = picture(&bigshop(), "emp_mst", 900, "{ parents: 0, children: 1 }");
    assert_eq!(boxes(&first, "children").len(), 8);
    assert_eq!(boxes(&second, "children").len(), 4);
    assert_eq!(first["more"]["children"], json!({ "page": 0, "pages": 2, "hidden": 4 }));
    assert_eq!(second["more"]["children"], json!({ "page": 1, "pages": 2, "hidden": 8 }));
    assert_eq!(first["more"]["parents"], json!({ "page": 0, "pages": 1, "hidden": 0 }));
    let all: Vec<&str> = [names(&boxes(&first, "children")), names(&boxes(&second, "children"))].concat();
    assert!(all.windows(2).all(|pair| pair[0] < pair[1]), "{all:?}");
    // A page past the end, after a save took tables away, is the last one.
    assert_eq!(picture(&bigshop(), "emp_mst", 900, "{ parents: 5, children: 5 }")["more"]["children"]["page"], 1);
}

#[test]
fn no_box_of_any_bigshop_table_lies_over_another_or_outside_the_picture() {
    let got = run(
        &bigshop(),
        "const bad = [];
        for (const table of data.tables) for (const width of [270, 600, 1100]) {
          const p = tableMapLayout(data, table, width, { parents: 0, children: 0 });
          const inside = (x, y) => x >= 0 && x <= width && y >= 0 && y <= p.height;
          for (const a of p.boxes) {
            if (!inside(a.x, a.y) || !inside(a.x + a.w, a.y + a.h)) bad.push([table.name, width, 'outside', a.lines[0]]);
            for (const b of p.boxes) if (a !== b && a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h)
              bad.push([table.name, width, 'over', a.lines[0], b.lines[0]]);
          }
          for (const line of p.lines) for (const [x, y] of line.points) if (!inside(x, y)) bad.push([table.name, width, 'line']);
          for (const t of p.texts) {
            const left = t.anchor === 'middle' ? t.x - t.room / 2 : t.anchor === 'end' ? t.x - t.room : t.x;
            if (left < -1 || left + t.room > width + 1) bad.push([table.name, width, 'words', t.text]);
          }
        }
        return [data.tables.length, bad.slice(0, 10)];",
    );
    assert_eq!(got, json!([69, []]));
}

#[test]
fn wide_puts_the_two_sides_left_and_right_and_narrow_stacks_them() {
    let doc = doc(&["a", "m", "z"], vec![join("s.m.a_id", "s.a.id"), join("s.z.m_id", "s.m.id")]);
    let wide = picture(&doc, "m", 900, "{ parents: 0, children: 0 }");
    let (a, m, z) = (boxes(&wide, "parents")[0], boxes(&wide, "middle")[0], boxes(&wide, "children")[0]);
    assert!(a["x"].as_f64() < m["x"].as_f64() && m["x"].as_f64() < z["x"].as_f64());
    assert!(words(&wide).contains(&"m looks up".to_owned()) && words(&wide).contains(&"These point to m".to_owned()));
    // The columns are written beside the lines, and a foreign key has no word on the picture.
    assert!(words(&wide).contains(&"a_id → id".to_owned()) && words(&wide).contains(&"m_id → id".to_owned()));
    assert!(!words(&wide).iter().any(|w| w.contains("foreign key")));
    // The arrow points at the table pointed at: the parent on the left, and the middle from the right.
    let ends: Vec<f64> = wide["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["points"].as_array().unwrap().last().unwrap()[0].as_f64().unwrap())
        .collect();
    let right = |b: &Value| b["x"].as_f64().unwrap() + b["w"].as_f64().unwrap();
    assert_eq!(ends, [right(a), right(m)]);

    let narrow = picture(&doc, "m", 280, "{ parents: 0, children: 0 }");
    let (a, m, z) = (boxes(&narrow, "parents")[0], boxes(&narrow, "middle")[0], boxes(&narrow, "children")[0]);
    assert!(m["y"].as_f64() < a["y"].as_f64() && a["y"].as_f64() < z["y"].as_f64());
    // Narrow, the columns are written under the name, inside the box.
    assert_eq!(a["lines"], json!(["a", "a_id → id"]));
    assert_eq!(narrow["wide"], false);
}

#[test]
fn several_joins_to_one_table_are_one_box_with_three_pairs_and_the_rest_counted() {
    let two = doc(&["m", "p"], vec![join("s.m.ship_id", "s.p.id"), join("s.m.bill_id", "s.p.id")]);
    let got = picture(&two, "m", 900, "{ parents: 0, children: 0 }");
    assert_eq!(boxes(&got, "parents").len(), 1);
    assert!(words(&got).contains(&"ship_id → id".to_owned()) && words(&got).contains(&"bill_id → id".to_owned()));
    assert!(!words(&got).iter().any(|w| w.contains("more")));

    let five = doc(&["m", "p"], (1..=5).map(|i| join(&format!("s.m.c{i}"), &format!("s.p.k{i}"))).collect());
    let got = picture(&five, "m", 900, "{ parents: 0, children: 0 }");
    assert!(words(&got).contains(&"c3 → k3".to_owned()) && words(&got).contains(&"+2 more".to_owned()));
    assert!(!words(&got).contains(&"c4 → k4".to_owned()));
    // Every pair is still there for the list under the picture.
    let all = run(&five, "return tableMapNear(data, pick('m')).parents[0].pairs.length;");
    assert_eq!(all, 5);
}

#[test]
fn a_join_to_itself_is_words_under_the_middle_box_and_both_ways_shows_twice() {
    let own = doc(
        &["emp", "dept"],
        vec![join("s.emp.mgr_id", "s.emp.emp_id"), join("s.emp.dept_id", "s.dept.id"), join("s.dept.head_id", "s.emp.emp_id")],
    );
    let got = picture(&own, "emp", 900, "{ parents: 0, children: 0 }");
    assert_eq!(names(&boxes(&got, "parents")), ["dept"]);
    assert_eq!(names(&boxes(&got, "children")), ["dept"]);
    let middle = boxes(&got, "middle")[0];
    let below = got["texts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["text"] == "mgr_id → emp_id")
        .expect("the columns of the join to itself");
    assert!(below["y"].as_f64().unwrap() > middle["y"].as_f64().unwrap() + middle["h"].as_f64().unwrap());
    assert!(words(&got).contains(&"Refers to itself:".to_owned()));
}

#[test]
fn a_guess_and_a_join_marked_wrong_have_their_line_and_their_word() {
    let mut wrong = join("s.m.a_id", "s.a.id");
    wrong["excluded"] = json!(true);
    let mut guess = join("s.m.b_id", "s.b.id");
    guess["origin"] = json!("diagram");
    guess["confirmed"] = json!(false);
    let both = doc(&["m", "a", "b"], vec![wrong, guess]);
    for width in [900, 280] {
        let got = picture(&both, "m", width, "{ parents: 0, children: 0 }");
        let classes: Vec<&str> = got["lines"].as_array().unwrap().iter().map(|l| l["line"].as_str().unwrap()).collect();
        assert_eq!(classes, ["map-wrong", "map-guess"]);
        assert!(words(&got).contains(&"marked wrong".to_owned()) && words(&got).contains(&"guess".to_owned()), "{got}");
    }
    let labels = picture(&both, "m", 900, "{ parents: 0, children: 0 }");
    assert_eq!(boxes(&labels, "parents")[0]["label"], "a, m refers to it, a_id to id, marked wrong");
    assert_eq!(boxes(&labels, "parents")[1]["label"], "b, m refers to it, b_id to id, guess");
}

#[test]
fn names_with_dots_a_far_end_not_stored_and_a_table_left_out() {
    let mut dotted =
        doc(&["ord.ln", "ord"], vec![join("s.ord.ln.o.id", "s.ord.id"), join("s.ord.ln.cur", "other.cur_mst.cur_cd")]);
    dotted["tables"][1]["excluded"] = json!(true);
    let got = picture(&dotted, "ord.ln", 900, "{ parents: 0, children: 0 }");
    assert!(words(&got).contains(&"o.id → id".to_owned()), "{got}");
    let parents = boxes(&got, "parents");
    // Two schemas are in sight, so each name says its own.
    assert_eq!(parents[0]["lines"], json!(["other.cur_mst", "not stored"]));
    assert_eq!((&parents[0]["kind"], &parents[0]["press"]), (&json!("map-gone"), &json!(false)));
    assert_eq!(parents[1]["lines"], json!(["s.ord", "Left out"]));
    assert_eq!(parents[1]["press"], true);
    assert_eq!(boxes(&got, "middle")[0]["label"], "s.ord.ln, in the middle");
}

/// The words under a box of the map on the screen: the columns as "a to b", and only what is not a plain key is said.
#[test]
fn a_box_of_the_map_says_its_columns_in_plain_words() {
    let mut guess = join("s.m.b_id", "s.b.id");
    guess["origin"] = json!("diagram");
    guess["confirmed"] = json!(false);
    let got = picture(&doc(&["m", "a", "b"], vec![join("s.m.a_id", "s.a.id"), guess]), "m", 0, "{ parents: 0, children: 0 }");
    let parents = boxes(&got, "parents");
    assert_eq!((&parents[0]["how"], &parents[0]["guess"]), (&json!(["a_id to id"]), &json!(false)));
    assert_eq!((&parents[1]["how"], &parents[1]["guess"]), (&json!(["b_id to id, a guess"]), &json!(true)));
}

#[test]
fn a_table_without_joins_is_the_middle_box_alone() {
    let got = picture(&doc(&["lone"], vec![]), "lone", 900, "{ parents: 0, children: 0 }");
    assert_eq!(got["boxes"].as_array().unwrap().len(), 1);
    assert_eq!(got["lines"], json!([]));
    assert!(words(&got).contains(&"This table has no stored joins.".to_owned()));
}

#[test]
fn the_map_starts_at_the_most_joined_table_and_finds_a_table_by_name() {
    let got = run(
        &bigshop(),
        "return [tableMapStart(data).name, tableMapFind(data, 'ORD_HDR').name,
        tableMapFind(data, 'public.cust_mst').name, tableMapFind(data, 'rd_hd').name,
        tableMapFind(data, 'no_such'), tableMapFind(data, '  ')];",
    );
    assert_eq!(got, json!(["emp_mst", "ord_hdr", "cust_mst", "ord_hdr", null, null]));
    assert_eq!(run(&doc(&[], vec![]), "return tableMapStart(data);"), Value::Null);
}

#[test]
fn what_the_map_keeps_is_not_changed_by_an_edit_that_is_not_saved() {
    let got = run(
        &doc(&["a"], vec![]),
        "const live = { tables: [{ schema: 's', name: 'a', meaning: 'one', excluded: false }],
          joins: [{ from: 's.a.x', to: 's.a.y', origin: 'fk', confirmed: true, excluded: false }] };
        const kept = tableMapData(live);
        live.tables[0].meaning = 'two'; live.joins[0].excluded = true;
        return [kept.tables[0].meaning, tableMapNear(kept, kept.tables[0]).self[0].word];",
    );
    assert_eq!(got, json!(["one", "foreign key"]));
}

#[test]
fn the_arrow_keys_move_between_the_boxes() {
    let boxes = "[{ side: 'parents', press: true }, { side: 'parents', press: false }, { side: 'parents', press: true },
        { side: 'middle', press: true }, { side: 'children', press: true }, { side: 'children', press: true }]";
    for (at, key, wide, to) in [
        (3, "ArrowLeft", true, 0),
        (3, "ArrowRight", true, 4),
        (0, "ArrowDown", true, 2),
        (2, "ArrowDown", true, 2),
        (2, "ArrowUp", true, 0),
        (5, "ArrowLeft", true, 3),
        (0, "ArrowLeft", true, 0),
        (4, "End", true, 5),
        (5, "Home", true, 4),
        // One above the other, the boxes are one stack as they are seen (referred to, middle, referring), and up and
        // down walk all of them.
        (3, "ArrowDown", false, 4),
        (2, "ArrowDown", false, 3),
        (3, "ArrowUp", false, 2),
        (0, "ArrowUp", false, 0),
        (3, "ArrowRight", false, 4),
        (3, "x", true, 3),
    ] {
        let got = run(&doc(&["a"], vec![]), &format!("return tableMapMove({boxes}, {at}, '{key}', {wide});"));
        assert_eq!(got, to, "from {at} with {key}, wide {wide}");
    }
}

#[test]
fn the_status_and_the_card_are_said_in_words() {
    let got = run(&doc(&["a"], vec![]), "return [tableMapSay('ord_hdr', 4, 7), tableMapSay('a', 1, 1), tableMapSay('a', 0, 0)];");
    assert_eq!(
        got,
        json!([
            "ord_hdr: refers to 4 tables, 7 refer to it.",
            "a: refers to 1 table, 1 refers to it.",
            "a: refers to 0 tables, 0 refer to it.",
        ])
    );
    for text in [
        "'How your tables connect'",
        "'As a list'",
        "'Back'",
        "'Previous'",
        "'Next'",
        "'No table with that name.'",
        "'Edit description'",
        "'No description yet'",
        "role: 'status'",
        "role: 'group'",
    ] {
        assert!(APP_JS.contains(text), "{text}");
    }
    for rule in [".yt .map", ".yt .node"] {
        assert!(APP_CSS.contains(rule), "{rule}");
    }
}
