//! With `sendViews` false a confirmed view changes no prompt (PLAN.md 11.3, step 4, 4c), shown on the sample schemas.

mod common;
/// The sample knowledge as the app has it, read from the sample's own files: no database.
#[allow(dead_code)]
#[path = "../../dbsc-knowledge/tests/common/samples.rs"]
mod samples;

use common::*;
use dbsc_core::{GuardLimits, KnowledgeModel, ReadTable, SendTables, ViewColumn, ViewInfo};
use samples::{questions, sample};
use serde_json::{Value, json};

/// `samples` reads the uploads with this.
fn ok(doc: &mut KnowledgeModel, name: &str, text: &str) {
    dbsc_knowledge::import(doc, name, text.as_bytes(), &GuardLimits::default()).expect("import");
}

/// An app with `doc` as the workspace's catalog and knowledge, and `model` selected.
async fn holding(app: TestApp, doc: &KnowledgeModel, model: &str) -> (TestApp, Client, i64) {
    let (client, id) = app.connected("a@example.com").await;
    let json = serde_json::to_string(doc).unwrap();
    let db = app.store.connect().unwrap();
    for table in ["catalog", "knowledge"] {
        let sql = format!("UPDATE {table} SET doc_json=?1 WHERE workspace_id=?2");
        assert_eq!(db.execute(&sql, (&json, id)).unwrap(), 1, "{table}");
    }
    {
        let mut fake = app.db.state.lock().unwrap();
        fake.allow_sql = true;
        fake.read = vec![ReadTable { schema: "public".into(), name: "t".into(), columns: Vec::new() }];
    }
    assert_eq!(client.put("/api/ai/selected", &json!({ "modelId": model })).await.status, 204);
    (app, client, id)
}

/// Stores one confirmed view made of the words of `question`, so it is chosen whenever views are offered; or none.
fn store_view(app: &TestApp, id: i64, question: Option<&str>) {
    let db = app.store.connect().unwrap();
    let json: String = db.query_row("SELECT doc_json FROM knowledge WHERE workspace_id=?1", [id], |r| r.get(0)).unwrap();
    let mut doc: KnowledgeModel = serde_json::from_str(&json).unwrap();
    let sql = "SELECT 1 AS probe";
    doc.views = question
        .map(|question| ViewInfo {
            name: "v_probe".into(),
            // the longest meaning a usable view may have
            meaning: question.chars().take(200).collect(),
            sql: sql.into(),
            columns: vec![ViewColumn { name: "probe".into(), type_name: "integer".into(), ..Default::default() }],
            confirmed: true,
            origin: "user".into(),
            checked: format!("WITH v_probe AS ({sql}) SELECT * FROM v_probe"),
            ..Default::default()
        })
        .into_iter()
        .collect();
    let json = serde_json::to_string(&doc).unwrap();
    db.execute("UPDATE knowledge SET doc_json=?1 WHERE workspace_id=?2", (json, id)).unwrap();
}

/// Everything told to the model for one new conversation, and the question asked back when there was none to tell.
async fn told((app, client, id): &(TestApp, Client, i64), question: &str) -> (Option<(Vec<String>, String)>, Value) {
    let calls = app.model.calls();
    app.model.push(sql_reply("SELECT 1"));
    let answer = client.post(&format!("/api/workspaces/{id}/ask"), &json!({ "question": question })).await.ok();
    let request = (app.model.calls() > calls).then(|| app.model.request(calls));
    (request.map(|r| (r.system, r.user)), answer["options"].clone())
}

#[tokio::test]
async fn a_stored_view_leaves_every_sample_prompt_unchanged() {
    let models = dbsc_ai::catalog::models();
    for send in [SendTables::Wide, SendTables::Strict] {
        assert!(models.iter().any(|m| m.send_tables == send), "{send:?}");
    }
    let samples: [(&str, &[&str]); 2] = [("shop", &["questions.md"]), ("bigshop", &["questions.md", "questions-easy.md"])];
    for (name, files) in samples {
        let doc = sample(name);
        for model in models {
            let off = holding(TestApp::new(), &doc, &model.id).await;
            // the same with views offered, to show that the stored view is one that would be sent
            let on = holding(TestApp::with_views(), &doc, &model.id).await;
            let mut offered = 0;
            for question in files.iter().flat_map(|file| questions(name, file)) {
                let (text, label) = (&question.text, format!("{name} {} {}", question.id, model.id));
                store_view(&off.0, off.2, None);
                let without = told(&off, text).await;
                store_view(&off.0, off.2, Some(text));
                assert_eq!(told(&off, text).await, without, "{label}");

                store_view(&on.0, on.2, Some(text));
                if let (Some((system, _)), _) = told(&on, text).await {
                    assert!(system.join("\n").contains("view v_probe"), "{label}");
                    offered += 1;
                }
            }
            assert!(offered > 0, "{name} {}", model.id);
        }
    }
}
