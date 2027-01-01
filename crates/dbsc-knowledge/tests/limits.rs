//! Finding H3: an upload is untrusted. It is refused with a plain message and the process lives on.
mod common;

use common::*;

const WORD: &str = "That is not a readable Word document.";

#[test]
fn an_oversized_upload_is_refused() {
    let content = vec![b'a'; 10 * 1024 * 1024 + 1];
    for name in ["a.csv", "a.json", "a.md", "a.docx", "a.mmd", "a.dbml", "a.png"] {
        assert_eq!(refused(name, &content), "The file is larger than 10 MB.", "{name}");
    }
}

const SQL_MAX: usize = 2 * 1024 * 1024;

/// A script of exactly `size` bytes: one table after another, each with a comment in front of it.
fn script(size: usize) -> Vec<u8> {
    let one = format!("-- {}\nCREATE TABLE cust_mst (c_id int);\n", "a".repeat(200));
    let mut text = one.repeat(size / one.len());
    text.push_str(&" ".repeat(size - text.len()));
    text.into_bytes()
}

/// The tokenizer holds every token of the file, so a script has a smaller limit than other uploads.
#[test]
fn a_sql_file_up_to_2_mb_is_read() {
    for dialect in ["postgres", "sqlserver"] {
        let mut doc = doc();
        doc.dialect = dialect.into();
        let content = script(SQL_MAX);
        assert_eq!(content.len(), SQL_MAX);
        let report = run(&mut doc, "s.sql", &content).unwrap();
        assert!(report.skipped.is_empty() && report.unknown.is_empty(), "{dialect}");
    }
}

#[test]
fn a_sql_file_over_2_mb_is_refused() {
    for (name, size) in [("s.sql", SQL_MAX + 1), ("S.SQL", SQL_MAX + 1), ("s.sql", 10 * 1024 * 1024 + 1)] {
        assert_eq!(refused(name, &script(size)), "The SQL file is larger than 2 MB.", "{name} {size}");
    }
}

#[test]
fn another_file_type_over_2_mb_is_still_read() {
    run(&mut doc(), "a.csv", "table,column,meaning\n".repeat(150_000).as_bytes()).unwrap();
}

#[test]
fn deeply_nested_json_is_refused_before_it_is_parsed() {
    for text in [
        "[".repeat(5_000_000),
        format!("{{\"x\":{}{}}}", "[".repeat(64), "]".repeat(64)),
        format!("{{\"x\":{}1{}}}", "{\"a\":".repeat(70), "}".repeat(70)),
    ] {
        assert!(refused("d.json", text.as_bytes()).contains("could not be read"));
    }
    // brackets inside a string are text, and 64 levels are allowed
    let fine = format!("{{\"description\":\"\\\"{}\",\"x\":{}{}}}", "[".repeat(100), "[".repeat(63), "]".repeat(63));
    run(&mut doc(), "d.json", fine.as_bytes()).unwrap();
}

#[test]
fn a_docx_with_a_huge_document_is_refused() {
    let body = format!("<w:p><w:r><w:t>{}</w:t></w:r></w:p>", "a".repeat(5_000_001));
    assert_eq!(refused("d.docx", &docx(&body)), WORD);
}

#[test]
fn a_docx_that_expands_too_far_is_refused() {
    let big = vec![0u8; 30 * 1024 * 1024];
    let file = zip_of(&[("word/document.xml", b"<a/>"), ("a", &big), ("b", &big), ("c", &big), ("d", &big)]);
    assert!(file.len() < 1024 * 1024);
    assert_eq!(refused("d.docx", &file), WORD);
}

#[test]
fn a_docx_with_too_many_entries_is_refused() {
    let names: Vec<String> = (0..2_001).map(|i| format!("f{i}")).collect();
    let mut entries: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b""[..])).collect();
    entries.push(("word/document.xml", b"<a/>"));
    assert_eq!(refused("d.docx", &zip_of(&entries)), WORD);
}

#[test]
fn a_docx_that_lies_about_its_size_is_not_read_past_the_limit() {
    let body = format!("<w:p><w:r><w:t>{}</w:t></w:r></w:p>", "a".repeat(6_000_000));
    let mut file = docx(&body);
    // The uncompressed size in the local header and the central directory is rewritten to 10.
    for (signature, offset) in [(&b"PK\x03\x04"[..], 22), (&b"PK\x01\x02"[..], 24)] {
        let at = file.windows(4).position(|w| w == signature).unwrap();
        file[at + offset..at + offset + 4].copy_from_slice(&10u32.to_le_bytes());
    }
    refused("d.docx", &file);
}

#[test]
fn deeply_nested_or_broken_xml_is_refused() {
    for body in [
        format!("{}{}", "<a>".repeat(100_000), "</a>".repeat(100_000)),
        "<w:p>".into(),
        "</w:x>".into(),
        "<w:p><w:r><w:t>&nope;</w:t></w:r></w:p>".into(),
    ] {
        assert!(refused("d.docx", &docx(&body)).contains("could not be read"));
    }
    let dtd = zip_of(&[("word/document.xml", b"<!DOCTYPE a [<!ENTITY b \"c\">]><a>&b;</a>")]);
    assert!(refused("d.docx", &dtd).contains("could not be read"));
    assert_eq!(refused("d.docx", &zip_of(&[("other.xml", b"<a/>")])), WORD);
}

#[test]
fn nested_paragraphs_cannot_multiply_the_text() {
    let body = format!("{}<w:r><w:t>{}</w:t></w:r>{}", "<w:p>".repeat(200), "a".repeat(100_000), "</w:p>".repeat(200));
    assert!(refused("d.docx", &docx(&body)).contains("longer than 50000"));
}

#[test]
fn a_column_with_too_many_values_is_refused_at_once() {
    let many: String = (0..300_000).map(|i| format!("{i}=x;")).collect();
    let csv = format!("table,column,values\nord_hdr,sts,{many}\n");
    assert_eq!(refused("d.csv", csv.as_bytes()), "A column would have more than 10000 values.");
    let entries: Vec<String> = (0..300_000).map(|i| format!("\"{i}\":\"x\"")).collect();
    let json = format!(r#"{{"tables":[{{"name":"ord_hdr","columns":[{{"name":"sts","values":{{{}}}}}]}}]}}"#, entries.join(","));
    assert_eq!(refused("d.json", json.as_bytes()), "A column would have more than 10000 values.");
}

#[test]
fn a_docx_that_piles_up_namespaces_is_refused() {
    let declarations: String = (0..200).map(|i| format!(" xmlns:n{i}=\"u\"")).collect();
    let body = format!("{}{}", format!("<a{declarations}>").repeat(10), "</a>".repeat(10));
    assert!(refused("d.docx", &docx(&body)).contains("could not be read"));
}

#[test]
fn a_sql_file_of_countless_statements_is_refused() {
    for dialect in ["postgres", "sqlserver"] {
        let mut doc = doc();
        doc.dialect = dialect.into();
        let error = run(&mut doc, "s.sql", "x;".repeat(20_001).as_bytes()).expect_err(dialect);
        assert_eq!(error.0, "The SQL file has more than 20000 statements.");
        assert_eq!(run(&mut doc, "s.sql", "x;".repeat(20_000).as_bytes()).unwrap().skipped.len(), 20_000);
    }
}
