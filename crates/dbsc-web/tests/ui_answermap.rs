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
