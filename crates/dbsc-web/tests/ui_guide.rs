//! The guide parts of the screen: "What the SQL does", the first steps and the sample (PLAN.md section 16).
//! The reader of "What the SQL does" is run as the binary serves it, so these tests need `node` on the PATH.

use std::io::Write;
use std::process::{Command, Stdio};

use dbsc_web::{APP_CSS, APP_JS};
use serde_json::{Value, json};

/// The part of the served script between two marker lines.
fn part(name: &str) -> &'static str {
    let from = APP_JS.find(&format!("// ---- {name} ----")).expect("start marker");
    let to = APP_JS.find(&format!("// ---- end of {name} ----")).expect("end marker");
    &APP_JS[from..to]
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

/// What the screen's reader says about each SQL text; "" where it says nothing.
fn read(doc: &Value, sqls: &[&str]) -> Vec<String> {
    let script = format!(
        "const longestNamedSql = 20000;\n{}\n{}\nconst doc = {doc};\nprocess.stdout.write(JSON.stringify({}.map(sql => sqlInWords(sql, doc))));\n",
        part("names in SQL"),
        part("what the SQL does"),
        json!(sqls),
    );
    serde_json::from_value(node(&script)).expect("a list of lines")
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

fn check(doc: &Value, cases: &[(&str, &str)]) {
    let sqls: Vec<&str> = cases.iter().map(|c| c.0).collect();
    for ((sql, expected), got) in cases.iter().zip(read(doc, &sqls)) {
        assert_eq!(&got, expected, "{sql}");
    }
}

const SALES: &str = "adds up a calculation on qty, rate and disc_pct from ord_ln joined with ord_hdr";
const KEPT: &str = "only rows where sts is neither 'C' nor 'R'";

#[test]
fn every_reference_sql_of_the_sample_gets_a_true_line_in_both_dialects() {
    let questions = include_str!("../../../samples/shop/questions.md");
    let blocks: Vec<(&str, &str)> = questions
        .split("```sql")
        .skip(1)
        .map(|block| {
            let (tag, rest) = block.split_once('\n').expect("a tag line");
            (tag.trim(), rest.split("```").next().expect("a closed block").trim())
        })
        .collect();
    let by_customer = "cust_mst for each cust_mst.c_id and c_nm";
    let expected = [
        "counts rows of cust_mst for each c_city".to_string(),
        "counts rows of ord_hdr for each sts".to_string(),
        "counts rows of prd_mst for each p_cat".to_string(),
        format!("{SALES}, {KEPT} and o_dt is from '2026-01-01' to '2026-12-31'"),
        format!("{SALES} and prd_mst for each prd_mst.p_id and p_nm, {KEPT}, sorted by the total, highest first, first 5 rows"),
        format!("{SALES} and prd_mst for each prd_mst.p_id and p_nm, {KEPT}, sorted by the total, highest first, first 5 rows"),
        format!("{SALES} and cust_mst for each c_seg, {KEPT}"),
        "counts rows of ord_hdr, only rows where o_dt is from '2026-03-01' to '2026-03-31'".to_string(),
        "averages a calculation on ship_dt and o_dt from ord_hdr, only rows where sts is 'S'".to_string(),
        "averages a calculation on o_dt and ship_dt from ord_hdr, only rows where sts is 'S'".to_string(),
        "adds up amt from pay_txn for each pay_mode".to_string(),
        format!("{SALES}, {KEPT} and a condition on o_dt holds"),
        format!("{SALES}, {KEPT} and a condition on o_dt holds"),
        format!("{SALES} and {by_customer}, {KEPT}, sorted by the total, highest first, first 5 rows"),
        format!("{SALES} and {by_customer}, {KEPT}, sorted by the total, highest first, first 5 rows"),
    ];
    assert_eq!(blocks.len(), expected.len(), "the sample questions changed");
    assert_eq!(blocks.iter().filter(|b| b.0 != "sqlserver").count(), 11);
    assert_eq!(blocks.iter().filter(|b| b.0 != "postgres").count(), 11);
    let cases: Vec<(&str, &str)> = blocks.iter().zip(&expected).map(|(b, e)| (b.1, e.as_str())).collect();
    check(&shop("public"), &cases);
}

// The safety check writes SQL anew: every name quoted, every operation in brackets, PostgreSQL texts in a CAST.
#[test]
fn the_checked_text_reads_the_same_as_the_written_one() {
    let sales = r#"pg_catalog . sum ( ( ( "l" . "qty" ) * ( "l" . "rate" ) ) ) AS "s""#;
    let postgres = format!(
        r#"SELECT "p" . "p_nm" , {sales} FROM "public" . "ord_ln" AS "l" INNER JOIN "public" . "ord_hdr" AS "o" ON ( ( "o" . "o_id" ) = ( "l" . "o_id" ) ) INNER JOIN "public" . "prd_mst" AS "p" ON ( ( "p" . "p_id" ) = ( "l" . "p_id" ) ) WHERE ( ( ( "o" . "sts" ) NOT IN ( CAST ( 'C' AS TEXT ) , CAST ( 'R' AS TEXT ) ) ) AND ( ( "o" . "o_dt" ) >= ( CAST ( '2026-01-01' AS TEXT ) ) ) ) GROUP BY "p" . "p_id" , "p" . "p_nm" ORDER BY "s" DESC LIMIT 5"#
    );
    check(
        &shop("public"),
        &[(
            &postgres,
            "adds up a calculation on qty and rate from ord_ln joined with ord_hdr and prd_mst for each prd_mst.p_id and p_nm, only rows where sts is neither 'C' nor 'R' and o_dt is on or after '2026-01-01', sorted by the total, highest first, first 5 rows",
        )],
    );
    check(
        &shop("dbo"),
        &[
            (
                "SELECT TOP ( 5 ) [c_nm] , [c_city] FROM [dbo].[cust_mst] WHERE ( ( [c_city] ) LIKE ( N'P%' ) ) ORDER BY [c_nm] ASC",
                "lists c_nm and c_city from cust_mst, only rows where c_city matches the pattern 'P%', sorted by c_nm, first 5 rows",
            ),
            (
                "SELECT CAST ( AVG ( ( DATEDIFF ( DAY , [o_dt] , [ship_dt] ) * 1.0 ) ) AS DECIMAL(10,2) ) FROM [dbo] . [ord_hdr] WHERE ( [sts] = 'S' )",
                "averages a calculation on o_dt and ship_dt from ord_hdr, only rows where sts is 'S'",
            ),
        ],
    );
}

#[test]
fn other_understood_shapes_are_said_in_words() {
    check(
        &shop("public"),
        &[
            ("SELECT * FROM cust_mst;", "lists all columns of cust_mst"),
            ("SELECT DISTINCT c_city FROM cust_mst", "lists the different values of c_city from cust_mst"),
            (
                "select count(distinct c_id) from ord_hdr where ship_dt is null",
                "counts the different values of c_id from ord_hdr, only rows where ship_dt has no value",
            ),
            ("SELECT MIN(price), MAX(price) FROM prd_mst", "finds the smallest price and finds the largest price from prd_mst"),
            (
                "SELECT c_city, COUNT(*) AS n FROM cust_mst GROUP BY 1 HAVING COUNT(*) > 5 ORDER BY 2 DESC",
                "counts rows of cust_mst for each c_city, only groups where the number of rows is more than 5, sorted by the count, highest first",
            ),
            (
                "SELECT c_city, COUNT(*) FROM cust_mst GROUP BY c_city HAVING COUNT(*) > 5 AND COUNT(*) < 9",
                "counts rows of cust_mst for each c_city, only groups that pass a further condition",
            ),
            (
                "SELECT p_nm FROM prd_mst WHERE price > 10 OR p_cat = 'Toys' LIMIT 1",
                "lists p_nm from prd_mst, only rows where a condition on price and p_cat holds, no more than 1 row",
            ),
            (
                "SELECT o.o_id FROM ord_hdr o LEFT JOIN pay_txn t ON t.o_id = o.o_id WHERE t.pay_id IS NULL",
                "lists ord_hdr.o_id from ord_hdr joined with pay_txn, only rows where pay_id has no value",
            ),
        ],
    );
}

#[test]
fn a_shape_that_is_not_fully_read_says_nothing() {
    let doc = shop("public");
    let long = format!("SELECT c_nm FROM cust_mst{}", " ".repeat(20_000));
    let sqls = [
        "",
        "DELETE FROM cust_mst",
        "SELECT 1",
        "SELECT c_nm FROM cust_mst UNION SELECT p_nm FROM prd_mst",
        "WITH a AS (SELECT c_id FROM cust_mst) SELECT c_id FROM a",
        "SELECT c_nm FROM cust_mst WHERE c_id IN (SELECT c_id FROM ord_hdr)",
        "SELECT c_nm FROM cust_mst WHERE EXISTS (SELECT 1 FROM ord_hdr)",
        "SELECT x.c_nm FROM (SELECT c_nm FROM cust_mst) x",
        "SELECT (SELECT COUNT(*) FROM ord_hdr), c_nm FROM cust_mst",
        "SELECT c_nm, ROW_NUMBER() OVER (ORDER BY c_nm) FROM cust_mst",
        "SELECT SUM(amt) OVER () FROM pay_txn",
        "SELECT COUNT(*) FILTER (WHERE sts = 'S') FROM ord_hdr",
        "SELECT c_nm FROM cust_mst, ord_hdr",
        "SELECT c_nm FROM cust_mst CROSS JOIN prd_mst",
        "SELECT a.c_nm FROM cust_mst a JOIN cust_mst b ON a.c_id = b.c_id",
        "SELECT COUNT(*) FROM ord_hdr o JOIN ord_ln l ON l.o_id = o.o_id AND o.sts = 'S'",
        "SELECT COUNT(*) FROM ord_hdr o JOIN ord_ln l USING (o_id)",
        "SELECT c_nm FROM customers",
        "SELECT nothing FROM cust_mst",
        "SELECT c_nm FROM other.cust_mst",
        "SELECT secret(c_nm) FROM cust_mst",
        "SELECT public.upper(c_nm) FROM cust_mst",
        "SELECT c_city, c_nm, COUNT(*) FROM cust_mst GROUP BY c_city",
        "SELECT SUM(amt) / COUNT(*) FROM pay_txn",
        "SELECT c_nm FROM cust_mst ORDER BY c_nm OFFSET 5 ROWS",
        "SELECT c_nm FROM cust_mst ORDER BY c_nm OFFSET 0 ROWS FETCH NEXT 5 ROWS ONLY",
        "SELECT TOP 5 PERCENT c_nm FROM cust_mst",
        "SELECT TOP (5) WITH TIES c_nm FROM cust_mst ORDER BY c_nm",
        "SELECT DISTINCT ON (c_city) c_nm FROM cust_mst",
        "SELECT c_nm FROM cust_mst WHERE c_city = 'Pune",
        "SELECT c_nm FROM cust_mst; DROP TABLE cust_mst",
        "SELECT c_nm FROM cust_mst FOR UPDATE",
        // The SQL Server way to name a value reads like a comparison.
        "SELECT price = p_nm FROM prd_mst",
        "SELECT c_city, COUNT(*) FROM cust_mst GROUP BY c_city HAVING c_city = 'Pune'",
        long.as_str(),
    ];
    for (sql, got) in sqls.iter().zip(read(&doc, &sqls)) {
        assert_eq!(got, "", "{sql}");
    }
}

/// What Home offers for these workspaces: the one to ask in, else the one that needs the database.
fn state(list: &Value, last: &str, demo: bool) -> Value {
    let script = format!(
        "const hasSchema = w => w.hasConnection || !!w.schemaSource;\n{}\n\
         const {{ open, next }} = homeState({list}, '{last}', {demo});\n\
         process.stdout.write(JSON.stringify([open?.id ?? null, next?.id ?? null]));\n",
        part("first steps state"),
    );
    node(&script)
}

#[test]
fn the_first_steps_follow_what_the_workspaces_hold() {
    let empty = json!({ "id": 1, "name": "a", "hasConnection": false });
    let unread = json!({ "id": 2, "name": "b", "hasConnection": true, "unread": true });
    let file = json!({ "id": 3, "name": "c", "hasConnection": false, "schemaSource": "file" });
    let live = json!({ "id": 4, "name": "d", "hasConnection": true, "schemaSource": "database" });
    let demo = json!({ "id": 5, "name": "Shop demo", "hasConnection": true, "schemaSource": "database" });
    assert_eq!(state(&json!([]), "", false), json!([null, null]));
    assert_eq!(state(&json!([empty]), "", false), json!([null, 1]));
    // A connected database that is not read yet is the nearer next step.
    assert_eq!(state(&json!([empty, unread]), "", false), json!([null, 2]));
    // Ready: the one visited last, else one with a database, else one from a file.
    assert_eq!(state(&json!([empty, file, live]), "3", false), json!([3, null]));
    assert_eq!(state(&json!([empty, file, live]), "1", false), json!([4, null]));
    assert_eq!(state(&json!([empty, file]), "", false), json!([3, null]));
    // A demo points to its prepared shop.
    assert_eq!(state(&json!([live, demo]), "4", true), json!([5, null]));
    assert_eq!(state(&json!([live, demo]), "4", false), json!([4, null]));
}

#[test]
fn home_reads_the_chats_and_saved_questions_of_workspaces_with_tables_one_at_a_time() {
    let list = json!([
        { "id": 1, "hasConnection": false },
        { "id": 3, "hasConnection": false, "schemaSource": "file" },
        { "id": 4, "hasConnection": true },
    ]);
    let script = format!(
        "const hasSchema = w => w.hasConnection || !!w.schemaSource;\n{}\nconst asked = [];\nlet open = 0, most = 0;\n\
         const get = async path => {{ asked.push(path); most = Math.max(most, ++open); await null; open--;\n\
           if (path === '/workspaces/3/conversations') return [{{ id: 9, title: 'pinned old' }}, {{ id: 12, title: 'newest' }}];\n\
           if (path === '/workspaces/4/conversations') return [{{ id: 11, title: 'middle' }}];\n\
           if (path === '/workspaces/3/examples') return [{{ question: 'old', createdAt: '2026-01-01' }}, {{ question: 'broken', createdAt: '2026-03-01', problem: 'gone' }}];\n\
           throw new Error('refused'); }};\n\
         guideRead({list}, get).then(({{ recent, saved }}) => process.stdout.write(JSON.stringify(\n\
           [recent.map(c => [c.title, c.workspace.id]), saved.map(q => q.question), asked, most])));\n",
        part("first steps state"),
    );
    assert_eq!(
        node(&script),
        json!([
            [["newest", 3], ["middle", 4], ["pinned old", 3]],
            ["old"],
            ["/workspaces/3/conversations", "/workspaces/3/examples", "/workspaces/4/conversations", "/workspaces/4/examples"],
            1,
        ])
    );
}

#[test]
fn the_three_steps_give_way_to_the_ask_box_when_a_workspace_is_ready() {
    for text in [
        "stepList([null, null, null], 0, [false, false, false])",
        "if (open) return askBox(ready, open, read);",
        "homeState(list, localStorage.getItem('dbsc-workspace'), hosted)",
    ] {
        assert!(APP_JS.contains(text), "{text}");
    }
    assert!(!APP_JS.contains("All set") && !APP_CSS.contains(".allset"));
}

#[test]
fn one_press_makes_the_sample_and_opens_its_chat_except_in_a_demo() {
    assert!(APP_JS.contains("api('POST', '/workspaces/sample')"));
    assert!(APP_JS.contains("location.hash = `#/w/${id}/ask`;"));
    assert!(APP_JS.contains("hosted ? null : guideSample("));
    assert!(APP_JS.contains("'Try the sample shop'"));
    assert!(APP_JS.contains("'The sample shop has made-up tables and no rows, so you see the SQL but no numbers.'"));
}

/// The workspace the Chat and Your tables links take, and never none while there is a workspace.
#[test]
fn chat_and_your_tables_lead_somewhere_after_a_fresh_sign_in() {
    let take = |list: &Value, id: &str, last: &str| {
        let script = format!(
            "const hasSchema = w => w.hasConnection || !!w.schemaSource;\n{}\n\
             process.stdout.write(JSON.stringify(barWorkspace({list}, {id}, {last}, false)));\n",
            part("first steps state"),
        );
        node(&script)
    };
    let file = json!({ "id": 3, "name": "c", "schemaSource": "file" });
    let live = json!({ "id": 4, "name": "d", "hasConnection": true });
    let empty = json!({ "id": 1, "name": "a", "hasConnection": false });
    // A fresh sign-in has no workspace in the address and none visited: the one Home's button picks.
    assert_eq!(take(&json!([file, live]), "null", "null"), json!("4"));
    // The address wins, then the last visited one; one that is gone is not kept.
    assert_eq!(take(&json!([file, live]), "'3'", "'4'"), json!("3"));
    assert_eq!(take(&json!([file, live]), "null", "'3'"), json!("3"));
    assert_eq!(take(&json!([file, live]), "null", "'9'"), json!("4"));
    // The only one, and one of several with none ready.
    assert_eq!(take(&json!([empty]), "null", "null"), json!("1"));
    assert_eq!(take(&json!([empty, empty]), "null", "null"), json!("1"));
    assert_eq!(take(&json!([]), "null", "null"), json!(null));
    assert!(APP_JS.contains("barWorkspace(list, id, last, hosted)"));
}

/// A workspace with no tables is at step 1, whatever step the screen is.
#[test]
fn the_steps_mark_the_first_unfinished_one() {
    let at = |done: &str| node(&format!("{}\nprocess.stdout.write(JSON.stringify(stepAt(2, {done})));", part("step at")));
    assert_eq!(at("{ ai: true }"), json!([0, [false, false, false]]));
    assert_eq!(at("{ connect: true, ai: true }"), json!([2, [true, false, false]]));
    assert_eq!(at("{ connect: true, ask: true }"), json!([2, [true, false, true]]));
    assert!(APP_JS.contains("stepAt(at[current] ?? -1, done)"));
}
