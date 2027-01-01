//! Virtual views, the data side (PLAN.md 11.3, step 4, task 1): the stored shape, the merge, the upload, the limits.

mod common;

use common::*;
use dbsc_core::{KnowledgeModel, SendTables, ViewColumn, ViewInfo};
use dbsc_knowledge::schema_prompt::{self, BUDGET};
use dbsc_knowledge::views::definition_problem;
use dbsc_knowledge::{ImportReport, merge};
use serde_json::{Value, json};

fn view(name: &str) -> ViewInfo {
    ViewInfo {
        name: name.into(),
        meaning: "One row per order".into(),
        sql: "SELECT o_id AS order_no FROM public.ord_hdr".into(),
        columns: vec![column("order_no")],
        origin: "user".into(),
        ..Default::default()
    }
}

fn column(name: &str) -> ViewColumn {
    ViewColumn { name: name.into(), ..Default::default() }
}

fn upload(doc: &mut KnowledgeModel, views: Value) -> ImportReport {
    ok(doc, "views.json", &json!({ "views": views }).to_string())
}

fn entry(name: &str) -> Value {
    json!({ "name": name, "sql": "SELECT 1 AS one" })
}

#[test]
fn an_old_document_without_views_reads() {
    let old = r#"{"dialect":"postgres","description":"","tables":[],"joins":[],"glossary":[]}"#;
    let doc: KnowledgeModel = serde_json::from_str(old).unwrap();
    assert!(doc.views.is_empty());
    assert_eq!(serde_json::to_string(&doc).unwrap(), old, "no `views` key appears");

    let stored = r#"{"name":"v_a","meaning":"m","sql":"SELECT 1","columns":[{"name":"c","type":"numeric","meaning":"d"}],"notes":["n"],"confirmed":true,"origin":"user","checked":"SELECT 1"}"#;
    let view: ViewInfo = serde_json::from_str(stored).unwrap();
    assert_eq!(view.columns[0].type_name, "numeric");
    let doc = KnowledgeModel { views: vec![view], ..Default::default() };
    assert!(serde_json::to_string(&doc).unwrap().contains(&format!(r#""views":[{stored}]"#)));
}

#[test]
fn merge_keeps_views() {
    let mut old = doc();
    old.views = vec![ViewInfo { confirmed: true, checked: "SELECT 1".into(), ..view("v_orders") }, view("v_other")];
    let (merged, _) = merge(old.clone(), doc());
    assert_eq!(merged.views, old.views);
}

#[test]
fn import_keeps_views_unconfirmed() {
    let mut doc = doc();
    let before = doc.clone();
    let report = upload(
        &mut doc,
        json!([{ "name": "v_orders", "meaning": "Customer orders", "sql": "SELECT o_id AS order_no FROM public.ord_hdr",
                 "notes": ["Cancelled orders are left out"],
                 "columns": [{ "name": "order_no", "meaning": "Number", "type": "int" }] }]),
    );
    assert_eq!((report.added, report.updated, report.skipped.len()), (1, 0, 0), "{:?}", report.skipped);
    let expected = ViewInfo {
        name: "v_orders".into(),
        meaning: "Customer orders".into(),
        sql: "SELECT o_id AS order_no FROM public.ord_hdr".into(),
        columns: vec![ViewColumn { name: "order_no".into(), meaning: "Number".into(), type_name: String::new() }],
        notes: vec!["Cancelled orders are left out".into()],
        confirmed: false,
        origin: "dictionary".into(),
        checked: String::new(),
    };
    assert_eq!(doc.views, [expected]);

    // A stored view changes no prompt yet, even for a question in its own words.
    let sent = |doc: &KnowledgeModel| {
        unwrap_sent(schema_prompt::select(doc, &[], &["customer orders cancelled"], false, BUDGET, SendTables::Wide)).knowledge
    };
    assert_eq!(sent(&doc), sent(&before));
    assert_eq!(schema_prompt::build(&doc, &[&doc.tables[0]]), schema_prompt::build(&before, &[&before.tables[0]]));
}

#[test]
fn an_uploaded_check_mark_is_ignored() {
    let mut doc = doc();
    let report = upload(
        &mut doc,
        json!([{ "name": "v_a", "sql": "SELECT 1 AS one", "confirmed": true, "checked": "SELECT 1", "origin": "user" },
               { "name": "v_b", "sql": "SELECT 1 AS one", "confirmed": "yes", "checked": 7 }]),
    );
    assert_eq!(report.added, 2, "{:?}", report.skipped);
    for view in &doc.views {
        assert_eq!((view.confirmed, view.checked.as_str(), view.origin.as_str()), (false, "", "dictionary"));
    }
}

#[test]
fn import_never_replaces_a_confirmed_view() {
    let mut doc = doc();
    let confirmed = ViewInfo { confirmed: true, origin: "dictionary".into(), ..view("v_confirmed") };
    let mine = view("v_mine");
    doc.views = vec![confirmed.clone(), mine.clone()];
    let report = upload(&mut doc, json!([entry("v_confirmed"), entry("v_mine"), entry("v_new")]));
    assert_eq!((report.added, report.updated), (1, 0));
    assert_eq!(doc.views[..2], [confirmed, mine]);
    assert_eq!(report.skipped.len(), 2, "{:?}", report.skipped);
    for (line, name) in report.skipped.iter().zip(["v_confirmed", "v_mine"]) {
        assert!(line.contains(name) && line.contains("kept"), "{line}");
    }

    // An unconfirmed uploaded view is replaced, and the same file again changes nothing.
    let changed = json!([{ "name": "v_new", "sql": "SELECT 2 AS two" }]);
    let report = upload(&mut doc, changed.clone());
    assert_eq!((report.added, report.updated, doc.views[2].sql.as_str()), (0, 1, "SELECT 2 AS two"));
    let report = upload(&mut doc, changed);
    assert_eq!((report.added, report.updated, report.skipped.len(), doc.views.len()), (0, 0, 0, 3));
}

#[test]
fn a_view_named_like_a_table_or_column_is_refused() {
    let mut names = doc();
    names.tables.push(table("other", "V_Order_Total", &["V_Amount"]));
    names.views = vec![view("v_other")];
    let problem = |view: &ViewInfo| definition_problem(&names, view);

    assert_eq!(problem(&view("v_orders")), None);
    assert_eq!(problem(&view(&format!("v_{}", "a".repeat(40)))), None);
    for name in ["", "v_", "orders", "V_orders", "v_Orders", "v_a b", "v_a\"", "v_é", &format!("v_{}", "a".repeat(41))] {
        assert!(problem(&view(name)).is_some_and(|p| p.contains("v_")), "{name}");
    }
    // A table or a column of any schema, in any letter case.
    for name in ["v_order_total", "v_amount"] {
        assert!(problem(&view(name)).is_some_and(|p| p.contains("already")), "{name}");
    }

    let with = |columns: &[&str]| {
        let view = ViewInfo { columns: columns.iter().map(|c| column(c)).collect(), ..view("v_orders") };
        problem(&view)
    };
    assert_eq!(with(&["order_no", "a2_", &"a".repeat(63)]), None);
    for bad in ["", "2a", "_a", "Order", "a b", "a-b", &"a".repeat(64)] {
        assert!(with(&[bad]).is_some(), "{bad}");
    }
    assert!(with(&["total", "total"]).is_some_and(|p| p.contains("twice")));
    for taken in ["ord_hdr", "v_order_total", "v_other", "v_orders"] {
        assert!(with(&[taken]).is_some_and(|p| p.contains("table or a view")), "{taken}");
    }

    // An upload reports the reason and keeps the other views.
    let mut doc = doc();
    let report = upload(&mut doc, json!([entry("ord_hdr"), entry("v_ok"), entry("v_ok"), entry(&"x".repeat(5_000))]));
    assert_eq!(doc.views.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["v_ok"]);
    assert_eq!((report.added, report.skipped.len()), (1, 3), "{:?}", report.skipped);
    assert!(report.skipped.iter().all(|line| line.len() < 300), "a long name is cut");
}

#[test]
fn views_over_the_limits_are_refused() {
    let names = doc();
    let problem = |change: &dyn Fn(&mut ViewInfo)| {
        let mut view = view("v_orders");
        change(&mut view);
        definition_problem(&names, &view)
    };
    let text = |n: usize| "a".repeat(n);

    let sql = |length: usize| format!("SELECT '{}'", "a".repeat(length - 9));
    assert_eq!(problem(&|v| v.sql = sql(4_000)), None);
    assert!(problem(&|v| v.sql = sql(4_001)).is_some_and(|p| p.contains("4000")));
    // 1,000 tokens, white space not counted.
    assert_eq!(problem(&|v| v.sql = "a , ".repeat(500)), None);
    assert!(problem(&|v| v.sql = format!("{}a", "a , ".repeat(500))).is_some_and(|p| p.contains("1000")));
    assert!(problem(&|v| v.sql = "SELECT 'open".into()).is_some());

    assert_eq!(problem(&|v| v.meaning = text(200)), None);
    assert!(problem(&|v| v.meaning = text(201)).is_some());
    assert_eq!(problem(&|v| v.columns[0].meaning = text(200)), None);
    assert!(problem(&|v| v.columns[0].meaning = text(201)).is_some());
    assert_eq!(problem(&|v| v.notes = vec![text(200); 5]), None);
    assert!(problem(&|v| v.notes = vec![text(201)]).is_some());
    assert!(problem(&|v| v.notes = vec![text(1); 6]).is_some());

    // The number of columns and of views is the caller's check: here the upload.
    let columns = |n: usize| (0..n).map(|i| json!({ "name": format!("c{i}") })).collect::<Vec<_>>();
    let mut doc = doc();
    let report = upload(
        &mut doc,
        json!([{ "name": "v_wide", "sql": "SELECT 1", "columns": columns(40) },
               { "name": "v_wider", "sql": "SELECT 1", "columns": columns(41) }]),
    );
    assert_eq!((report.added, report.skipped.len()), (1, 1));
    assert!(report.skipped[0].contains("40"), "{}", report.skipped[0]);

    let report = upload(&mut doc, (0..31).map(|i| entry(&format!("v_{i}"))).collect());
    assert_eq!((report.added, report.skipped.len(), doc.views.len()), (29, 2, 30));
    assert!(report.skipped[0].contains("30"), "{}", report.skipped[0]);
    // A stored view can still be replaced when the list is full.
    let report = upload(&mut doc, json!([{ "name": "v_0", "sql": "SELECT 2" }]));
    assert_eq!((report.updated, report.skipped.len()), (1, 0));
}

#[test]
fn a_views_list_of_the_wrong_shape_is_refused_and_changes_nothing() {
    for json in [
        r#"{"views":null}"#,
        r#"{"views":[1]}"#,
        r#"{"views":[{"name":"v_a","sql":1}]}"#,
        r#"{"description":"x","views":[{"name":"v_a","sql":"SELECT 1","notes":"n"}]}"#,
        r#"{"views":[{"name":"v_a","sql":"SELECT 1","notes":[1]}]}"#,
        r#"{"views":[{"name":"v_a","sql":"SELECT 1","columns":[{"name":1}]}]}"#,
    ] {
        let mut d = doc();
        let error = run(&mut d, "d.json", json.as_bytes()).expect_err(json);
        assert!(error.0.contains("could not be read"), "{json}: {error}");
        assert_eq!(d, doc(), "{json}");
    }
}
