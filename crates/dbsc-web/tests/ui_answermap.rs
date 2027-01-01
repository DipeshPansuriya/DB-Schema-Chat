//! The answer map in "Used in this answer" (PLAN.md section 17, web/explain.js and web/answermap.js). The code is run
//! as the binary serves it, so these tests need `node` on the PATH.

use std::io::Write;
use std::process::{Command, Stdio};

use dbsc_web::APP_JS;
use serde_json::{Value, json};

/// The part of the served script between two marker lines.
fn part(name: &str) -> &'static str {
    let from = APP_JS.find(&format!("// ---- {name} ----")).expect("start marker");
    let to = APP_JS.find(&format!("// ---- end of {name} ----")).expect("end marker");
    &APP_JS[from..to]
}

/// Runs a script and gives the JSON it wrote.
fn node(script: &str) -> Value {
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

/// The stored descriptions of the sample shop, as far as names go.
fn shop(schema: &str) -> Value {
    let table = |name: &str, columns: &str| {
        let columns: Vec<Value> = columns.split(' ').map(|c| json!({ "name": c, "meaning": "" })).collect();
        json!({ "schema": schema, "name": name, "meaning": "", "columns": columns })
    };
    json!({ "tables": [
        table("cust_mst", "c_id c_nm c_city c_seg"),
        table("prd_mst", "p_id p_nm p_cat price"),
        table("ord_hdr", "o_id c_id o_dt ship_dt sts"),
        table("ord_ln", "o_id p_id qty rate disc_pct"),
        table("pay_txn", "pay_id o_id pay_dt amt pay_mode"),
    ] })
}

/// What `sqlJoinPairs` gives for each SQL text, each pair written `table.column=table.column`.
fn pairs(doc: &Value, sqls: &[&str]) -> Vec<Value> {
    let script = format!(
        "const longestNamedSql = 20000;\n{}\n{}\nconst doc = {doc};\nprocess.stdout.write(JSON.stringify({}.map(sql => {{
            const found = sqlJoinPairs(sql, doc);
            return found && found.map(pair => pair.map(end => `${{end.schema}}.${{end.name}}.${{end.column}}`).join('='));
        }})));\n",
        part("names in SQL"),
        part("what the SQL does"),
        json!(sqls),
    );
    serde_json::from_value(node(&script)).expect("one answer for each text")
}

/// The reference SQL of the sample, with the dialect each block is written for ("" for both).
fn reference() -> Vec<(&'static str, &'static str)> {
    include_str!("../../../samples/shop/questions.md")
        .split("```sql")
        .skip(1)
        .map(|block| {
            let (tag, rest) = block.split_once('\n').expect("a tag line");
            (tag.trim(), rest.split("```").next().expect("a closed block").trim())
        })
        .collect()
}

#[test]
fn the_pairs_of_every_reference_sql_are_read_in_both_dialects() {
    let lines = "s.ord_hdr.o_id=s.ord_ln.o_id";
    let products = "s.prd_mst.p_id=s.ord_ln.p_id";
    let customers = "s.cust_mst.c_id=s.ord_hdr.c_id";
    let expected = [
        json!([]),
        json!([]),
        json!([]),
        json!([lines]),
        json!([lines, products]),
        json!([lines, products]),
        json!([lines, customers]),
        json!([]),
        json!([]),
        json!([]),
        json!([]),
        json!([lines]),
        json!([lines]),
        json!([lines, customers]),
        json!([lines, customers]),
    ];
    let blocks = reference();
    assert_eq!(blocks.len(), expected.len(), "the sample questions changed");
    assert_eq!(blocks.iter().filter(|b| b.0 != "sqlserver").count(), 11);
    assert_eq!(blocks.iter().filter(|b| b.0 != "postgres").count(), 11);
    let sqls: Vec<&str> = blocks.iter().map(|b| b.1).collect();
    for ((sql, expected), got) in sqls.iter().zip(expected).zip(pairs(&shop("s"), &sqls)) {
        assert_eq!(got, expected, "{sql}");
    }
}

#[test]
fn joins_of_one_and_two_columns_are_read_with_and_without_aliases() {
    let one = json!(["s.ord_ln.o_id=s.ord_hdr.o_id"]);
    let two = json!(["s.ord_ln.o_id=s.pay_txn.o_id", "s.ord_ln.p_id=s.pay_txn.pay_id"]);
    for (sql, expected) in [
        ("SELECT * FROM ord_ln JOIN ord_hdr ON ord_ln.o_id = ord_hdr.o_id", &one),
        ("SELECT * FROM s.ord_ln AS l LEFT OUTER JOIN s.ord_hdr o ON l.o_id = o.o_id", &one),
        (r#"SELECT * FROM "s"."ord_ln" AS "l" INNER JOIN "s"."ord_hdr" AS "o" ON (("l"."o_id") = ("o"."o_id"))"#, &one),
        ("SELECT * FROM [s].[ord_ln] JOIN [s].[ord_hdr] ON [s].[ord_ln].[o_id] = [s].[ord_hdr].[o_id]", &one),
        ("SELECT * FROM ord_ln JOIN pay_txn ON ord_ln.o_id = pay_txn.o_id AND ord_ln.p_id = pay_txn.pay_id", &two),
        ("SELECT * FROM [ord_ln] [l] JOIN [pay_txn] [p] ON ([l].[o_id] = [p].[o_id] AND [l].[p_id] = [p].[pay_id])", &two),
        (
            r#"SELECT * FROM "ord_ln" JOIN "pay_txn" ON "ord_ln"."o_id" = "pay_txn"."o_id" AND "ord_ln"."p_id" = "pay_txn"."pay_id""#,
            &two,
        ),
    ] {
        assert_eq!(&pairs(&shop("s"), &[sql])[0], expected, "{sql}");
    }
}

#[test]
fn a_text_that_cannot_be_read_fully_gives_no_pairs() {
    let on = "FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id";
    let sqls = [
        format!("SELECT * {on} WHERE l.p_id IN (SELECT p_id FROM prd_mst)"),
        format!("WITH x AS (SELECT * FROM cust_mst) SELECT * {on}"),
        format!("SELECT l.o_id {on} UNION SELECT o_id FROM pay_txn"),
        "SELECT * FROM ord_ln l, ord_hdr o WHERE o.o_id = l.o_id".to_string(),
        "SELECT * FROM ord_ln JOIN ord_hdr USING (o_id)".to_string(),
        "SELECT * FROM ord_ln l CROSS JOIN ord_hdr o".to_string(),
        "SELECT * FROM ord_ln l JOIN nothing n ON n.o_id = l.o_id".to_string(),
        "SELECT * FROM ord_ln l JOIN ord_hdr o ON o.nothing = l.o_id".to_string(),
        "SELECT * FROM ord_ln a JOIN ord_ln b ON b.o_id = a.o_id".to_string(),
        "SELECT * FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id AND o.sts = 'S'".to_string(),
        format!("SELECT * {on} WHERE o.sts = 'S"),
        String::new(),
    ];
    let sqls: Vec<&str> = sqls.iter().map(String::as_str).collect();
    for (sql, got) in sqls.iter().zip(pairs(&shop("s"), &sqls)) {
        assert_eq!(got, Value::Null, "{sql}");
    }
}

// ---- the answer map (M3) ----

const UNREAD: &str = "These are the stored joins. Which of them this SQL uses could not be read.";
const ALONE: &str = "No stored join to the other tables here.";

fn join(from: &str, to: &str, origin: &str, confirmed: bool, excluded: bool) -> Value {
    json!({ "from": format!("s.{from}"), "to": format!("s.{to}"), "origin": origin,
        "confirmed": confirmed, "excluded": excluded })
}

/// The sample shop with its keys: a foreign key, a guess and a confirmed join, and one for the payments.
fn joined_shop() -> Value {
    let mut doc = shop("s");
    doc["joins"] = json!([
        join("ord_ln.o_id", "ord_hdr.o_id", "fk", true, false),
        join("ord_ln.p_id", "prd_mst.p_id", "diagram", false, false),
        join("ord_hdr.c_id", "cust_mst.c_id", "inferred", true, false),
        join("pay_txn.o_id", "ord_hdr.o_id", "fk", true, false),
    ]);
    doc
}

/// Runs `body` with the answer map's code, a stand-in for the page and the stored descriptions.
fn run(doc: &Value, body: &str) -> Value {
    // An element is kept as its tag, what was set on it and what is inside it.
    let page = "const make = tag => ({ tag, set: {}, inside: [],
        setAttribute(name, value) { this.set[name] = String(value); }, append(...nodes) { this.inside.push(...nodes); } });
        const document = { createElement: make, createElementNS: (space, tag) => make(tag) };
        const longestNamedSql = 20000;";
    let from = |start: &str, end: &str| {
        let at = APP_JS.find(start).expect("start marker");
        &APP_JS[at..at + APP_JS[at..].find(end).expect("end marker")]
    };
    let script = format!(
        "{page}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\nconst doc = {doc};
        const facts = sql => answerMapFacts(namedInSql(sql, doc).tables, sql, doc);
        process.stdout.write(JSON.stringify({body}));\n",
        from("function el(", "// Own line icons"),
        from("function resultsSvg(", "// Bars lying flat"),
        part("names in SQL"),
        part("what the SQL does"),
        part("map"),
        part("table map"),
        part("answer map"),
    );
    node(&script)
}

fn facts(doc: &Value, sql: &str) -> Value {
    run(doc, &format!("facts({})", json!(sql)))
}

/// One field of each entry of a list.
fn each(list: &Value, field: &str) -> Vec<String> {
    list.as_array().expect("a list").iter().map(|v| v[field].as_str().expect("a text").to_string()).collect()
}

const TWO_JOINS: &str = "SELECT p.p_nm FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN prd_mst p ON p.p_id = l.p_id";

#[test]
fn a_stored_join_says_whether_this_sql_uses_it() {
    let got = facts(&joined_shop(), TWO_JOINS);
    assert_eq!(
        each(&got["rows"], "text"),
        ["ord_ln.o_id → ord_hdr.o_id, foreign key, used here", "ord_ln.p_id → prd_mst.p_id, guess, used here",]
    );
    assert_eq!(each(&got["rows"], "line"), ["map-solid", "map-guess"]);
    assert_eq!((&got["alone"], &got["notes"], &got["picture"]), (&json!([]), &json!([]), &json!(true)));

    // A second stored join between two of the tables, which this SQL does not use.
    let mut doc = joined_shop();
    doc["joins"].as_array_mut().unwrap().push(join("ord_ln.qty", "ord_hdr.o_id", "user", true, false));
    assert_eq!(each(&facts(&doc, TWO_JOINS)["rows"], "used"), ["used here", "used here", "not used here"]);
}

#[test]
fn the_reference_sql_of_the_sample_uses_the_stored_joins_in_both_dialects() {
    let doc = joined_shop();
    let blocks = reference();
    let sqls: Vec<&str> = blocks.iter().map(|b| b.1).collect();
    let all = run(&doc, &format!("{}.map(facts)", json!(sqls)));
    let mut maps = 0;
    for (sql, got) in sqls.iter().zip(all.as_array().unwrap()) {
        if !sql.contains("JOIN") {
            assert_eq!(*got, Value::Null, "one table, no map: {sql}");
            continue;
        }
        maps += 1;
        assert!(each(&got["rows"], "used").iter().all(|used| used == "used here"), "{sql}");
        assert_eq!(got["rows"].as_array().unwrap().len(), sql.matches("JOIN").count(), "{sql}");
        assert_eq!((&got["alone"], &got["notes"]), (&json!([]), &json!([])), "{sql}");
    }
    assert_eq!(maps, 8);
}

#[test]
fn a_join_that_is_not_stored_is_said_in_words_and_never_drawn() {
    let sql = "SELECT * FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN pay_txn t ON t.o_id = l.o_id";
    let got = facts(&joined_shop(), sql);
    assert_eq!(
        each(&got["rows"], "text"),
        ["ord_ln.o_id → ord_hdr.o_id, foreign key, used here", "pay_txn.o_id → ord_hdr.o_id, foreign key, not used here",]
    );
    assert_eq!(got["notes"], json!(["The SQL also joins pay_txn.o_id to ord_ln.o_id. That join is not stored."]));

    // Nothing is stored between these two: each stands alone, and no row joins them.
    let got = facts(&joined_shop(), "SELECT * FROM cust_mst c JOIN prd_mst p ON p.p_nm = c.c_nm");
    assert_eq!(got["rows"], json!([]));
    assert_eq!(each(&got["alone"], "text"), [format!("cust_mst: {ALONE}"), format!("prd_mst: {ALONE}")]);
    assert_eq!(got["notes"], json!(["The SQL also joins prd_mst.p_nm to cust_mst.c_nm. That join is not stored."]));
}

#[test]
fn an_unreadable_sql_shows_the_stored_joins_without_the_used_mark() {
    let sql = "SELECT * FROM ord_ln l, ord_hdr o, cust_mst c WHERE o.o_id = l.o_id";
    let got = facts(&joined_shop(), sql);
    assert_eq!(
        each(&got["rows"], "text"),
        ["ord_ln.o_id → ord_hdr.o_id, foreign key", "ord_hdr.c_id → cust_mst.c_id, confirmed"]
    );
    assert_eq!(got["notes"], json!([UNREAD]));
    // With no stored join to show there is nothing the sentence could be about.
    let got = facts(&joined_shop(), "SELECT * FROM cust_mst, prd_mst");
    assert_eq!((&got["rows"], &got["notes"]), (&json!([]), &json!([])));
}

#[test]
fn a_join_marked_wrong_says_so_and_a_table_without_a_join_stands_alone() {
    let mut doc = joined_shop();
    doc["joins"][0]["excluded"] = json!(true);
    let got = facts(&doc, "SELECT * FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN cust_mst c ON c.c_nm = o.sts");
    assert_eq!(each(&got["rows"], "text")[0], "ord_ln.o_id → ord_hdr.o_id, marked wrong, used here");
    assert_eq!(each(&got["rows"], "line")[0], "map-wrong");
    let got = facts(
        &doc,
        "SELECT * FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN cust_mst c ON c.c_id = o.c_id JOIN prd_mst p ON p.p_id = c.c_id",
    );
    assert_eq!(got["alone"], json!([]));
    let got = facts(&doc, "SELECT * FROM prd_mst p JOIN cust_mst c ON p.p_id = c.c_id");
    assert_eq!(each(&got["alone"], "name"), ["prd_mst", "cust_mst"]);
}

#[test]
fn an_edit_of_the_sql_changes_the_key_of_the_map() {
    let sqls = [
        TWO_JOINS,
        "SELECT p.p_nm FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN prd_mst p ON p.p_id = l.o_id",
        "SELECT p.p_nm FROM ord_ln l, ord_hdr o, prd_mst p",
        "SELECT p_nm FROM prd_mst",
    ];
    let keys = run(&joined_shop(), &format!("{}.map(sql => answerMapKey(sql, doc))", json!(sqls)));
    let keys: std::collections::BTreeSet<&str> = keys.as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
    assert_eq!(keys.len(), sqls.len());
}

/// All the elements of a tree with this tag.
fn tagged<'a>(node: &'a Value, tag: &str, found: &mut Vec<&'a Value>) {
    if node["tag"] == tag {
        found.push(node);
    }
    for inside in node["inside"].as_array().into_iter().flatten() {
        tagged(inside, tag, found);
    }
}

/// The text inside a tree, each piece on its own line.
fn texts(node: &Value) -> String {
    match node.as_str() {
        Some(text) => format!("{text}\n"),
        None => node["inside"].as_array().into_iter().flatten().map(texts).collect(),
    }
}

fn drawn(doc: &Value, sql: &str) -> Value {
    run(doc, &format!("answerMap(namedInSql({0}, doc).tables, {0}, doc)", json!(sql)))
}

#[test]
fn the_map_is_a_hidden_picture_with_a_list_that_says_the_same() {
    let map = drawn(&joined_shop(), "SELECT * FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN cust_mst c ON c.c_nm = o.sts");
    let said = texts(&map);
    for line in [
        "How the tables join",
        "ord_ln.o_id → ord_hdr.o_id, foreign key, used here",
        "ord_hdr.c_id → cust_mst.c_id, confirmed, not used here",
        "The SQL also joins cust_mst.c_nm to ord_hdr.sts. That join is not stored.",
    ] {
        assert!(said.lines().any(|l| l == line), "{line}\n{said}");
    }
    let (mut pictures, mut rows, mut items) = (Vec::new(), Vec::new(), Vec::new());
    tagged(&map, "div", &mut pictures);
    tagged(&map, "p", &mut rows);
    tagged(&map, "li", &mut items);
    // One picture, not read out, with a row for each stored join: the join that is not stored has none.
    let pictured = pictures.iter().find(|div| div["ariaHidden"] == "true").expect("a hidden picture");
    assert_eq!((pictured["inside"].as_array().unwrap().len(), items.len()), (2, 2));
    assert!(texts(pictured).contains("ord_ln\no_id to o_id\nforeign key, used here\nord_hdr\n"), "{}", texts(pictured));
    assert!(!texts(pictured).contains("c_nm"), "{}", texts(pictured));
}

#[test]
fn one_table_has_no_map_and_more_than_eight_have_the_list_only() {
    assert_eq!(drawn(&joined_shop(), "SELECT * FROM ord_ln"), Value::Null);

    let names: Vec<String> = (1..=9).map(|i| format!("t{i}")).collect();
    let tables: Vec<Value> = names.iter().map(|n| json!({ "schema": "s", "name": n, "columns": [{ "name": "id" }] })).collect();
    let joins: Vec<Value> = names[1..].iter().map(|n| join(&format!("{n}.id"), "t1.id", "fk", true, false)).collect();
    let doc = json!({ "tables": tables, "joins": joins });
    let sql =
        |n: usize| names[1..n].iter().fold("SELECT * FROM t1".to_string(), |sql, t| format!("{sql} JOIN {t} ON {t}.id = t1.id"));
    assert_eq!(facts(&doc, &sql(8))["picture"], json!(true));
    assert_eq!(facts(&doc, &sql(9))["picture"], json!(false));
    let map = drawn(&doc, &sql(9));
    let (mut rows, mut items, mut lists) = (Vec::new(), Vec::new(), Vec::new());
    tagged(&map, "p", &mut rows);
    tagged(&map, "li", &mut items);
    tagged(&map, "ul", &mut lists);
    assert!(rows.iter().all(|p| p["className"] == "muted"), "no picture rows");
    assert_eq!((items.len(), lists[0]["className"].as_str()), (8, Some("")));
}

#[test]
fn each_join_end_of_a_large_schema_is_looked_up_once() {
    let started = std::time::Instant::now();
    // 2,000 tables and 40,000 joins, made in the script; every call of mapEnd is counted.
    let body = "(() => {
        let calls = 0;
        const real = mapEnd;
        mapEnd = (...all) => { calls++; return real(...all); };
        const big = { tables: Array.from({ length: 2000 }, (_, i) => ({ schema: 's', name: `t${i}`, meaning: '', columns: [] })),
          joins: Array.from({ length: 40000 }, (_, i) =>
            ({ from: `s.t${i % 2000}.a`, to: `s.t${(i * 7 + 1) % 2000}.b`, origin: 'fk', confirmed: true })) };
        const data = tableMapData(big);
        let table = tableMapStart(data);
        const first = tableMapLayout(data, table, 900, { parents: 0, children: 0 });
        const mapCalls = calls;
        let drawn = first;
        for (let page = 0; page < 20; page++) {
          drawn = tableMapLayout(data, table, 900, { parents: page % 3, children: page % 3 });
          table = drawn.boxes.find(b => b.side === 'parents').table;
          tableMapMove(drawn.boxes, 0, 'ArrowDown', true);
        }
        const moved = calls - mapCalls;
        const four = [0, 1, 8, 57].map(i => ({ item: big.tables[i] }));
        const answer = answerMapFacts(four, 'SELECT 1', big);
        const answerCalls = calls - mapCalls - moved;
        answerMapFacts(four, 'SELECT 1', big);
        const again = calls - mapCalls - moved - answerCalls;
        return { mapCalls, moved, answerCalls, again, boxes: first.boxes.length, rows: answer.rows.length,
          firstRow: answer.rows[0].text };
      })()";
    let got = run(&json!({ "tables": [], "joins": [] }), body);
    // One look-up for each end: 80,000 for the table map, as many for the answer map, and none after that.
    assert_eq!(
        (&got["mapCalls"], &got["moved"], &got["answerCalls"], &got["again"]),
        (&json!(80_000), &json!(0), &json!(80_000), &json!(0)),
        "{got}"
    );
    assert_eq!(got["boxes"], 3, "{got}");
    assert_eq!(got["rows"], 60, "{got}");
    assert_eq!(got["firstRow"], "t0.a → t1.b, foreign key");
    // A second guard only, far above what it takes.
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
}

#[test]
fn joins_that_are_replaced_in_the_document_are_read_again() {
    let body = "(() => {
        const tables = doc.tables.slice(2, 5).map(item => ({ item }));
        const rows = () => answerMapFacts(tables, 'SELECT 1', doc).rows.map(r => `${r.from} ${r.word}`);
        const before = rows();
        doc.joins[0].excluded = true;
        const marked = rows();
        doc.joins = doc.joins.slice(1);
        return [before, marked, rows()];
      })()";
    assert_eq!(
        run(&joined_shop(), body),
        json!([
            ["ord_ln foreign key", "pay_txn foreign key"],
            ["ord_ln marked wrong", "pay_txn foreign key"],
            ["pay_txn foreign key"]
        ])
    );
}
