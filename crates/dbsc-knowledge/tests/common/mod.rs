#![allow(dead_code)]

pub mod samples;

use std::io::{Cursor, Write};

use dbsc_core::{ColumnInfo, GuardLimits, KnowledgeModel, TableInfo};
use dbsc_knowledge::{ImportError, ImportReport, import};

pub fn table(schema: &str, name: &str, columns: &[&str]) -> TableInfo {
    TableInfo {
        schema: schema.into(),
        name: name.into(),
        columns: columns
            .iter()
            .enumerate()
            .map(|(i, c)| ColumnInfo { name: (*c).into(), type_name: "int".into(), pk: i == 0, ..Default::default() })
            .collect(),
        ..Default::default()
    }
}

pub fn doc() -> KnowledgeModel {
    KnowledgeModel {
        tables: vec![table("public", "cust_mst", &["c_id", "c_nm"]), table("public", "ord_hdr", &["o_id", "c_id", "sts"])],
        ..Default::default()
    }
}

pub fn run(doc: &mut KnowledgeModel, name: &str, content: &[u8]) -> Result<ImportReport, ImportError> {
    import(doc, name, content, &GuardLimits::default())
}

pub fn ok(doc: &mut KnowledgeModel, name: &str, text: &str) -> ImportReport {
    run(doc, name, text.as_bytes()).expect("import")
}

pub fn refused(name: &str, content: &[u8]) -> String {
    run(&mut doc(), name, content).expect_err("must be refused").0
}

pub fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

pub fn docx(body: &str) -> Vec<u8> {
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
    );
    zip_of(&[("word/document.xml", xml.as_bytes())])
}

pub fn joins(doc: &KnowledgeModel) -> Vec<(&str, &str, &str, &str, bool)> {
    doc.joins.iter().map(|j| (j.from.as_str(), j.to.as_str(), j.kind.as_str(), j.origin.as_str(), j.confirmed)).collect()
}

/// The tables and text of a choice that is not a question back.
pub fn unwrap_sent(choice: dbsc_knowledge::schema_prompt::Choice<'_>) -> dbsc_knowledge::schema_prompt::Sent<'_> {
    match choice {
        dbsc_knowledge::schema_prompt::Choice::Send(sent) => sent,
        dbsc_knowledge::schema_prompt::Choice::Ask(options) => panic!("asked back: {options:?}"),
    }
}
