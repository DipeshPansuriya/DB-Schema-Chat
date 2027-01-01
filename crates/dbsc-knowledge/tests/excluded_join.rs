//! A join marked wrong (`excluded`): not sent to the model, not used to pick tables, and it stays.

mod common;

use common::*;
use dbsc_core::{JoinInfo, KnowledgeModel, SendTables};
use dbsc_knowledge::{merge, schema_prompt};

fn join(from: &str, to: &str, origin: &str) -> JoinInfo {
    JoinInfo { from: from.into(), to: to.into(), origin: origin.into(), confirmed: true, ..Default::default() }
}

const FK: (&str, &str) = ("public.ord_hdr.c_id", "public.cust_mst.c_id");

fn live() -> KnowledgeModel {
    KnowledgeModel { dialect: "postgres".into(), joins: vec![join(FK.0, FK.1, "fk")], ..doc() }
}

fn excluded(mut doc: KnowledgeModel) -> KnowledgeModel {
    doc.joins[0].excluded = true;
    doc
}

#[test]
fn an_excluded_join_is_in_no_prompt_and_in_no_repair_list() {
    let doc = excluded(live());
    let tables: Vec<_> = doc.tables.iter().collect();
    let without = KnowledgeModel { joins: Vec::new(), ..doc.clone() };
    let bare: Vec<_> = without.tables.iter().collect();
    assert_eq!(schema_prompt::build(&doc, &tables), schema_prompt::build(&without, &bare));
    let sql = "SELECT * FROM ord_hdr";
    assert_eq!(
        schema_prompt::columns_for_repair(&doc, &tables, &[], sql),
        schema_prompt::columns_for_repair(&without, &bare, &[], sql)
    );
    assert!(schema_prompt::build(&live(), &live().tables.iter().collect::<Vec<_>>()).contains("-> public.cust_mst.c_id"));
}

#[test]
fn an_excluded_join_does_not_pick_a_table() {
    let mut doc = live();
    doc.tables.extend((0..30).map(|i| table("public", &format!("zz{i}"), &["id", "a", "b", "c"])));
    doc.joins[0].from = "public.ord_hdr.c_id".into();
    let sent = |doc: &KnowledgeModel| {
        let choice = schema_prompt::select(doc, &[], &["ord_hdr"], false, 300, SendTables::Strict);
        unwrap_sent(choice).tables.iter().map(|t| t.name.clone()).collect::<Vec<_>>()
    };
    assert!(sent(&doc).contains(&"cust_mst".to_string()), "{:?}", sent(&doc));
    assert!(!sent(&excluded(doc.clone())).contains(&"cust_mst".to_string()), "{:?}", sent(&excluded(doc)));
}

#[test]
fn it_stays_after_a_reread_and_the_same_upload_and_can_be_set_back() {
    let (merged, _) = merge(excluded(live()), live());
    assert_eq!(merged.joins.len(), 1);
    assert!(merged.joins[0].excluded, "a foreign key read again");

    for origin in ["diagram", "dictionary"] {
        let mut doc = excluded(live());
        doc.joins[0].origin = origin.into();
        doc.joins[0].confirmed = false;
        ok(&mut doc, "d.csv", "table,column,meaning,joins_to\nord_hdr,c_id,,cust_mst.c_id\n");
        assert_eq!(doc.joins.len(), 1);
        assert!(doc.joins[0].excluded, "{origin}");
        let (merged, _) = merge(doc, live());
        assert!(merged.joins[0].excluded, "{origin}");
    }

    let mut back = excluded(live());
    back.joins[0].excluded = false;
    assert_eq!(serde_json::to_string(&back).unwrap(), serde_json::to_string(&live()).unwrap());
    assert!(!serde_json::to_string(&live()).unwrap().contains("\"excluded\":false,\"from\""));
    assert!(!serde_json::to_string(&live().joins).unwrap().contains("excluded"));
}
