//! The file behind each text (`file`), set by an upload and by a schema file.

mod common;

use common::*;
use dbsc_core::{DbKind, KnowledgeModel};
use dbsc_knowledge::{clean_file_name, merge, named_file, read_schema, schema_prompt};

const CSV: &str = "table,column,meaning,joins_to\nord_hdr,,One row per order,\nord_hdr,c_id,Customer,cust_mst.c_id\n";

#[test]
fn an_upload_names_itself_on_each_text_it_writes() {
    let mut doc = doc();
    ok(&mut doc, "folder/shop.csv", CSV);
    assert_eq!(doc.tables[1].file, "shop.csv");
    assert_eq!(doc.tables[1].columns[1].file, "shop.csv");
    assert_eq!(doc.joins[0].file, "shop.csv");
    assert_eq!((doc.tables[0].file.as_str(), doc.tables[1].columns[0].file.as_str()), ("", ""));

    // The same texts again change nothing; a new text takes the new file.
    ok(&mut doc, "other.csv", CSV);
    assert_eq!(doc.tables[1].file, "shop.csv");
    ok(&mut doc, "new.csv", "table,column,meaning\nord_hdr,,Orders\n");
    assert_eq!(doc.tables[1].file, "new.csv");

    ok(&mut doc, "g.json", r#"{"glossary":[{"term":"open","meaning":"not sent"}]}"#);
    assert_eq!(doc.glossary[0].file, "g.json");
}

#[test]
fn a_typed_text_takes_no_file_name_and_a_long_name_is_cut() {
    let mut doc = doc();
    (doc.tables[1].meaning, doc.tables[1].origin) = ("Mine".into(), "user".into());
    ok(&mut doc, &format!("{}.csv", "n".repeat(500)), CSV);
    assert_eq!(doc.tables[1].file, "");
    assert_eq!(doc.tables[1].columns[1].file.chars().count(), 200);
}

#[test]
fn a_diagram_names_itself_on_its_joins() {
    let mut doc = doc();
    ok(&mut doc, "d.dbml", "Ref: ord_hdr.c_id > cust_mst.c_id\n");
    assert_eq!(doc.joins[0].file, "d.dbml");
}

#[test]
fn a_document_without_the_field_reads_and_writes_as_before_and_the_prompt_is_the_same() {
    let old = r#"{"dialect":"postgres","description":"","tables":[{"schema":"public","name":"a","meaning":"m","usage":"","excluded":false,"origin":"user","columns":[{"name":"id","type":"int","pk":true,"meaning":"","values":{},"excluded":false,"origin":""}]}],"joins":[{"from":"public.a.id","to":"public.a.id","kind":"many-to-one","origin":"fk","confirmed":true}],"glossary":[{"term":"t","meaning":"m","origin":"user"}]}"#;
    let doc: KnowledgeModel = serde_json::from_str(old).unwrap();
    assert_eq!(serde_json::to_string(&doc).unwrap(), old);

    let mut named = doc.clone();
    named_file(&mut named, "shop.sql");
    assert_eq!((named.tables[0].file.as_str(), named.joins[0].file.as_str()), ("shop.sql", "shop.sql"));
    let all = |d: &KnowledgeModel| schema_prompt::build(d, &d.tables.iter().collect::<Vec<_>>());
    assert_eq!(all(&named), all(&doc));
}

#[test]
fn a_schema_file_names_its_comments_and_keys_and_a_reread_keeps_the_right_name() {
    let sql = b"CREATE TABLE a (id int PRIMARY KEY); CREATE TABLE b (a_id int REFERENCES a (id));\nCOMMENT ON TABLE a IS 'c';";
    let (mut first, _) = read_schema(sql, DbKind::Postgres).unwrap();
    named_file(&mut first, "one.sql");
    assert_eq!((first.tables[0].file.as_str(), first.tables[1].file.as_str()), ("one.sql", ""));
    assert_eq!(first.joins[0].file, "one.sql");

    (first.tables[1].meaning, first.tables[1].origin, first.tables[1].file) = ("w".into(), "dictionary".into(), "d.csv".into());
    let (mut second, _) = read_schema(sql, DbKind::Postgres).unwrap();
    named_file(&mut second, "two.sql");
    let (merged, _) = merge(first, second);
    assert_eq!((merged.tables[0].file.as_str(), merged.tables[1].file.as_str()), ("two.sql", "d.csv"));
    assert_eq!(merged.joins[0].file, "two.sql");
}

#[test]
fn a_stored_name_has_no_folder_and_no_invisible_characters() {
    for (sent, kept) in [
        ("shop.sql", "shop.sql"),
        ("C:\\Users\\me\\shop.sql", "shop.sql"),
        ("a/b\\c/shop.sql", "shop.sql"),
        ("sh\to\u{0}p\u{7f}\u{85}.sql\r\n", "shop.sql"),
        ("a\u{202e}b\u{2066}c\u{200f}d\u{200e}e\u{061c}f\u{202a}g\u{2069}.sql", "abcdefg.sql"),
        ("विवरण 表.md", "विवरण 表.md"),
        ("ક્\u{200d}ષ क्\u{200c}ष.md", "ક્\u{200d}ષ क्\u{200c}ष.md"),
        ("a\u{2028}b\u{2029}c\u{200b}d\u{2060}e\u{feff}.sql", "abcde.sql"),
        ("folder/", ""),
        ("\u{202e}\t", ""),
    ] {
        assert_eq!(clean_file_name(sent), kept, "{sent:?}");
    }
    assert_eq!(clean_file_name(&format!("{}{}", "\u{202e}".repeat(300), "n".repeat(500))), "n".repeat(200));

    let mut doc = doc();
    ok(&mut doc, "C:\\temp\\sh\u{202e}op.csv", CSV);
    assert_eq!(doc.tables[1].file, "shop.csv");
}
