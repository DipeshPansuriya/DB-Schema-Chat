//! The diagram of all tables (PLAN.md section 17, C; web/diagram.js). Where the boxes and lines go is worked out by
//! functions that are run here as the binary serves them; so these tests need `node` on the PATH.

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

/// What `body` returns, with the working out of the map, the table map and the diagram.
fn run(doc: &Value, body: &str) -> Value {
    let script = format!(
        "{}\n{}\n{}\nconst data = tableMapData({doc});\n\
         const all = {{ schema: '', search: '', near: false }};\n\
         const drawn = filters => diagramLayout(data, diagramShown(data, {{ ...all, ...filters }}).tables);\n\
         const covered = p => p.boxes.flatMap(a => p.boxes.filter(b => a !== b && a.x < b.x + b.w && b.x < a.x + a.w\n\
           && a.y < b.y + b.h && b.y < a.y + a.h).map(b => [a.name, b.name]));\n\
         process.stdout.write(JSON.stringify((() => {{ {body} }})()));\n",
        between("// ---- map ----", "// ---- end of map ----"),
        between("// ---- table map ----", "// ---- end of table map ----"),
        between("// ---- diagram ----", "// ---- end of diagram ----"),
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

fn table(schema: &str, name: &str) -> Value {
    json!({ "schema": schema, "name": name, "meaning": "", "excluded": false, "columns": [] })
}

fn join(from: &str, to: &str) -> Value {
    json!({ "from": from, "to": to, "origin": "fk", "confirmed": true, "excluded": false })
}

fn doc(tables: &[&str], joins: Vec<Value>) -> Value {
    json!({ "tables": tables.iter().map(|name| table("s", name)).collect::<Vec<_>>(), "joins": joins })
}

/// The left edge of each box, by name.
fn places(doc: &Value) -> Value {
    run(doc, "return Object.fromEntries(drawn({}).boxes.map(b => [b.name, [b.x, b.y]]));")
}

#[test]
fn bigshop_is_drawn_with_no_box_over_another_and_the_same_way_each_time() {
    let got = run(
        &bigshop(),
        "const p = drawn({});
        const inside = (x, y) => x >= 0 && x <= p.width && y >= 0 && y <= p.height;
        const outside = [...p.boxes.filter(b => !inside(b.x, b.y) || !inside(b.x + b.w, b.y + b.h)),
          ...p.lines.filter(l => !l.points.every(([x, y]) => inside(x, y)))];
        const same = JSON.stringify(p) === JSON.stringify(drawn({}));
        return [p.boxes.length, p.lines.length, p.lines.reduce((n, l) => n + l.pairs.length, 0), covered(p), outside, same];",
    );
    // 101 joins between 97 pairs of tables, each pair one line.
    assert_eq!(got, json!([69, 97, 101, [], [], true]));
}

#[test]
fn a_table_stands_one_column_right_of_the_furthest_table_it_refers_to() {
    let joins = vec![join("s.c.b_id", "s.b.id"), join("s.b.a_id", "s.a.id"), join("s.c.a_id", "s.a.id")];
    let mut reversed = joins.clone();
    reversed.reverse();
    let got = places(&doc(&["c", "a", "lone", "b"], joins));
    let x = |name: &str| got[name][0].as_f64().unwrap();
    assert!(x("a") < x("b") && x("b") < x("c"), "{got}");
    // A table without a join stands below the columns, under its own head.
    assert!(got["lone"][1].as_f64() > got["a"][1].as_f64(), "{got}");
    assert_eq!(run(&doc(&["lone"], vec![]), "return drawn({}).heads.map(h => h.text);"), json!(["No joins"]));
    // Neither the order of the tables nor that of the joins moves a box.
    assert_eq!(places(&doc(&["a", "b", "c", "lone"], reversed)), got);
}

#[test]
fn inside_a_column_tables_follow_the_places_of_what_they_refer_to() {
    let got = places(&doc(&["a", "b", "x", "y"], vec![join("s.x.b_id", "s.b.id"), join("s.y.a_id", "s.a.id")]));
    assert!(got["y"][1].as_f64() < got["x"][1].as_f64(), "{got}");
}

#[test]
fn a_circle_of_keys_ends_and_is_cut_at_its_first_table_by_name() {
    // `a` hangs on the circle of `b`, `c` and `d`; `b` is the first of the circle by name, so its key is not counted.
    let circle = doc(
        &["a", "b", "c", "d"],
        vec![join("s.a.c", "s.c.id"), join("s.b.c", "s.c.id"), join("s.c.d", "s.d.id"), join("s.d.b", "s.b.id")],
    );
    let got = places(&circle);
    let x = |name: &str| got[name][0].as_f64().unwrap();
    assert!(x("b") < x("d") && x("d") < x("c") && x("c") < x("a"), "{got}");
    assert_eq!(run(&circle, "const p = drawn({}); return [p.lines.length, covered(p)];"), json!([4, []]));

    // A hundred tables, each referring to every other: it still ends.
    let got = run(
        &doc(&[], vec![]),
        "const tables = Array.from({ length: 100 }, (_, i) => 't' + String(i).padStart(3, '0'));
        const joins = tables.flatMap(a => tables.filter(b => a !== b)
          .map(b => ({ from: `s.${a}.${b}`, to: `s.${b}.id`, origin: 'fk', confirmed: true, excluded: false })));
        const big = tableMapData({ tables: tables.map(name => ({ schema: 's', name })), joins });
        const p = diagramLayout(big, diagramShown(big, all).tables);
        return [p.boxes.length, p.lines.length, covered(p).length];",
    );
    assert_eq!(got, json!([100, 9900, 0]));
}

#[test]
fn a_join_marked_wrong_and_a_join_to_itself_are_drawn_but_place_nothing() {
    let mut wrong = join("s.a.b_id", "s.b.id");
    wrong["excluded"] = json!(true);
    let mut guess = join("s.b.n", "s.b.id");
    guess["origin"] = json!("diagram");
    guess["confirmed"] = json!(false);
    let both = doc(&["a", "b"], vec![wrong, guess]);
    let got = run(&both, "const p = drawn({}); return [p.lines.map(l => l.line), p.boxes[0].x === p.boxes[1].x];");
    assert_eq!(got, json!([["map-wrong", "map-guess"], true]));
}

#[test]
fn more_than_a_hundred_tables_ask_for_a_filter() {
    let mut big = doc(&[], vec![]);
    let tables: Vec<Value> = (0..101).map(|i| table(if i < 60 { "one" } else { "two" }, &format!("t{i}"))).collect();
    big["tables"] = json!(tables);
    big["joins"] = json!([join("one.t1.x", "two.t100.id")]);
    let got = run(
        &big,
        "const of = f => { const s = diagramShown(data, { ...all, ...f }); return [s.total, s.over, s.tables.length]; };
        return [of({}), diagramOver(101), of({ schema: 'two' }), of({ search: ' ONE.T1 ' }),
          of({ search: 'one.t1', near: true }), of({ schema: 'two', search: 't6' }), of({ near: true })];",
    );
    assert_eq!(
        got,
        json!([
            [101, true, 0],
            "101 tables. Choose a schema or search to show 100 or fewer.",
            [41, false, 41],
            // t1 and t10 to t19; with what they join to, t100 as well.
            [11, false, 11],
            [12, false, 12],
            [10, false, 10],
            [101, true, 0],
        ])
    );
}

#[test]
fn the_list_says_every_join_of_each_shown_table() {
    let mut wrong = join("s.m.a_id", "s.a.id");
    wrong["excluded"] = json!(true);
    let two = doc(&["a", "m"], vec![wrong, join("s.m.m_id", "s.m.id"), join("s.m.cur", "other.cur_mst.cd")]);
    let got = run(
        &two,
        "const list = f => diagramList(data, diagramShown(data, { ...all, ...f }).tables)
          .map(e => [e.name, e.joins, e.more]);
        return [list({}), list({ search: 's.m' })[0][1][0]];",
    );
    // Two schemas are in sight, so every name says its own.
    assert_eq!(
        got,
        json!([
            [
                ["s.a", ["referred to by s.m: a_id → id, marked wrong"], 0],
                [
                    "s.m",
                    [
                        "refers to s.a: a_id → id, marked wrong",
                        "refers to itself: m_id → id, foreign key",
                        "refers to other.cur_mst (not stored): cur → cd, foreign key"
                    ],
                    0
                ]
            ],
            "refers to s.a (not shown): a_id → id, marked wrong",
        ])
    );
    // Past fifty joins the rest are counted.
    let many = doc(&["m", "p"], (0..60).map(|i| join(&format!("s.m.c{i}"), &format!("s.p.k{i}"))).collect());
    let got = run(
        &many,
        "const e = diagramList(data, diagramShown(data, all).tables)[0];
        return [e.joins.length, e.more, diagramSay(2, 60), diagramSay(1, 1)];",
    );
    assert_eq!(got, json!([50, 10, "2 tables and 60 joins shown.", "1 table and 1 join shown."]));
}

#[test]
fn a_chosen_table_brings_out_its_lines_and_writes_their_columns() {
    let mut guess = join("s.m.b_id", "s.b.id");
    guess["origin"] = json!("diagram");
    guess["confirmed"] = json!(false);
    let some = doc(
        &["a", "b", "far", "m", "z"],
        vec![join("s.m.a_id", "s.a.id"), guess, join("s.z.m_id", "s.m.id"), join("s.z.m2", "s.m.id"), join("s.far.a", "s.a.id")],
    );
    let got = run(
        &some,
        "const p = drawn({});
        const marks = diagramMarks(p, p.boxes.findIndex(b => b.name === 'm'));
        return [[...marks.boxes].map(i => p.boxes[i].name).sort(), marks.lines.size, marks.labels.map(l => l.text).sort()];",
    );
    assert_eq!(got, json!([["a", "b", "m", "z"], 3, ["a_id → id", "b_id → id, guess", "m_id → id +1"]]));
}

#[test]
fn a_filtered_big_document_is_worked_out_from_the_joins_of_the_shown_tables_only() {
    // 2,000 tables and 40,000 joins, each table referring to the twenty before it; a search leaves 100.
    let got = run(
        &doc(&[], vec![]),
        "const name = i => 't' + String(i).padStart(4, '0');
        const tables = Array.from({ length: 2000 }, (_, i) => ({ schema: 's', name: (i < 100 ? 'near_' : '') + name(i) }));
        const joins = tables.flatMap((t, i) => Array.from({ length: 20 }, (_, k) => ({ from: `s.${t.name}.c${k}`,
          to: `s.${tables[(i + 2000 - k - 1) % 2000].name}.id`, origin: 'fk', confirmed: true, excluded: false })));
        const big = tableMapData({ tables, joins });
        let read = 0;
        const counted = new Map([...big.of].map(([table, list]) =>
          [table, new Proxy(list, { get: (to, key) => { if (typeof key === 'string' && /^\\d+$/.test(key)) read++; return to[key]; } })]));
        const shown = diagramShown(big, { ...all, search: 'near_' });
        const watched = { ...big, of: counted, tables: null };
        const p = diagramLayout(watched, shown.tables);
        diagramList(watched, shown.tables);
        const over = diagramShown({ ...big, of: counted }, { ...all, near: true, search: 't' });
        return [joins.length, shown.total, p.lines.length, over.over, read];",
    );
    // 100 tables with 40 joins each: read once for the lines, once for the list, and a look at whether they have any.
    assert_eq!(got[0], 40000);
    assert_eq!((&got[1], &got[3]), (&json!(100), &json!(true)));
    assert!(got[4].as_u64().unwrap() <= 2 * 100 * 40, "{got}");
}

#[test]
fn the_card_has_both_views_and_the_words_of_the_design() {
    for text in [
        "'One table'",
        "'All tables'",
        "'Schema'",
        "'All schemas'",
        "'Search tables'",
        "'Also show the tables they join to'",
        "'No joins'",
        "'No table matches.'",
        "role: 'application'",
        "'Solid line: foreign key or confirmed. Dashed: guess. Dotted: marked wrong. '",
    ] {
        assert!(APP_JS.contains(text), "{text}");
    }
    for rule in [".diagram-frame svg", ".diagram-picked", ".diagram-list"] {
        assert!(APP_CSS.contains(rule), "{rule}");
    }
}
