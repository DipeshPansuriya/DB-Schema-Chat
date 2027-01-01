mod common;

use common::*;

const FK: (&str, &str) = ("public.ord_hdr.c_id", "public.cust_mst.c_id");

#[test]
fn csv_adds_meanings_values_and_joins_and_flags_unknown_names() {
    let mut doc = doc();
    let csv = "table,column,meaning,joins_to,values\nord_hdr,,\"One row, per order\",,\nord_hdr,sts,Order status,,N=New; S=Shipped\npublic.ord_hdr,C_ID,Customer,cust_mst.c_id,\nord_hdr,nope,x,,\nghost,,x,,\n";
    let report = ok(&mut doc, "d.csv", csv);
    assert_eq!(doc.tables[1].meaning, "One row, per order");
    assert_eq!(doc.tables[1].columns[2].values.get("S"), Some("Shipped"));
    assert_eq!(joins(&doc), [(FK.0, FK.1, "many-to-one", "dictionary", true)]);
    assert_eq!(report.unknown, ["ord_hdr.nope", "ghost"]);
}

#[test]
fn upload_never_overrides_a_user_edit_and_a_second_upload_adds_nothing() {
    let mut doc = doc();
    doc.tables[1].meaning = "Mine".into();
    doc.tables[1].origin = "user".into();
    let csv = "table,column,meaning,joins_to\nord_hdr,,Theirs,\nord_hdr,c_id,Customer,cust_mst.c_id\n";
    ok(&mut doc, "d.csv", csv);
    let again = ok(&mut doc, "d.csv", csv);
    assert_eq!(doc.tables[1].meaning, "Mine");
    assert_eq!(doc.joins.len(), 1);
    assert_eq!((again.added, again.updated), (0, 0));
}

#[test]
fn csv_reads_quotes_spaces_blank_lines_and_a_bom() {
    let mut doc = doc();
    let csv = "\u{feff}Table , Column, MEANING\r\n\r\n   \r\n ord_hdr , sts , \"a \"\"b\"\", c\nd\" \r\n";
    ok(&mut doc, "D.CSV", csv);
    assert_eq!(doc.tables[1].columns[2].meaning, "a \"b\", c\nd");
}

#[test]
fn a_badly_quoted_or_headerless_csv_is_refused() {
    for csv in ["table,meaning\nord_hdr,\"open\n", "table,meaning\nord_hdr,\"a\"b\n"] {
        assert!(refused("d.csv", csv.as_bytes()).contains("could not be read"), "{csv}");
    }
    for csv in ["", "name,meaning\nx,y\n"] {
        assert!(refused("d.csv", csv.as_bytes()).contains("needs the header"), "{csv}");
    }
}

#[test]
fn json_dictionary_merges_meanings_glossary_and_description() {
    let mut doc = doc();
    let json = r#"{"description":"Retail","tables":[{"name":"cust_mst","meaning":"Customers","columns":[{"name":"c_nm","meaning":"Name"}]}],"glossary":[{"term":"active","meaning":"ordered lately"}]}"#;
    ok(&mut doc, "d.json", json);
    assert_eq!(doc.description, "Retail");
    assert_eq!(doc.tables[0].meaning, "Customers");
    assert_eq!(doc.tables[0].columns[1].meaning, "Name");
    assert_eq!(doc.glossary[0].term, "active");
}

#[test]
fn json_keys_are_read_in_any_letter_case() {
    let mut doc = doc();
    let json = r#"{"Description":"Retail","TABLES":[{"Schema":"public","NAME":"ord_hdr","Meaning":null,"Usage":"u","Columns":[{"Name":"sts","Values":{"N":"New"}}]}],"Joins":[{"From":"ord_hdr.c_id","TO":"cust_mst.c_id","Kind":"one-to-one"}],"Glossary":[{"Term":"t","Meaning":"m"}],"extra":1}"#;
    let report = ok(&mut doc, "d.json", json);
    assert_eq!(doc.description, "Retail");
    assert_eq!(doc.tables[1].usage, "u");
    assert_eq!(doc.tables[1].columns[2].values.get("N"), Some("New"));
    assert_eq!(joins(&doc), [(FK.0, FK.1, "one-to-one", "dictionary", true)]);
    assert_eq!(doc.glossary[0].meaning, "m");
    assert!(report.unknown.is_empty());
}

#[test]
fn json_of_the_wrong_shape_is_refused_and_changes_nothing() {
    for json in [
        "null",
        "[]",
        "{",
        r#"{"description":null}"#,
        r#"{"description":1}"#,
        r#"{"tables":null}"#,
        r#"{"tables":[null]}"#,
        r#"{"tables":[{"name":"cust_mst","excluded":"yes"}]}"#,
        r#"{"description":"x","tables":[{"name":"cust_mst","columns":[{"name":"c_nm","values":{"a":1}}]}]}"#,
        r#"{"joins":[{"from":null}]}"#,
    ] {
        let mut d = doc();
        let error = run(&mut d, "d.json", json.as_bytes()).expect_err(json);
        assert!(error.0.contains("could not be read"), "{json}: {error}");
        assert_eq!(d, doc(), "{json}");
    }
}

#[test]
fn markdown_and_docx_text_become_the_description() {
    let mut doc = doc();
    ok(&mut doc, "d.md", "Orders of a retail shop.");
    let file = docx("<w:p><w:r><w:t>Sales means </w:t></w:r><w:r><w:t>net value.</w:t></w:r></w:p>");
    run(&mut doc, "d.docx", &file).unwrap();
    ok(&mut doc, "d.md", "Orders of a retail shop.");
    assert_eq!(doc.description, "Orders of a retail shop.\n\nSales means net value.");
}

#[test]
fn docx_paragraphs_entities_and_empty_lines() {
    let mut doc = doc();
    let file = docx(
        r#"<w:p><w:r><w:t>A &amp; B &lt;c&gt; &#65;&#x42;</w:t></w:r></w:p><w:p/><w:tbl><w:tr><w:tc><w:p><w:r><w:t xml:space="preserve">cell </w:t><w:t><![CDATA[<x>]]></w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:r><w:instrText>no</w:instrText></w:r></w:p>"#,
    );
    run(&mut doc, "d.docx", &file).unwrap();
    assert_eq!(doc.description, "A & B <c> AB\ncell <x>");
}

#[test]
fn a_description_has_a_longest_length() {
    assert!(refused("d.md", "a".repeat(50_001).as_bytes()).contains("longer than 50000"));
}

#[test]
fn mermaid_guesses_columns_and_leaves_the_join_unconfirmed() {
    let mut doc = doc();
    let report = ok(&mut doc, "er.mmd", "erDiagram\n  CUST_MST ||--o{ ORD_HDR : places\n  GHOST ||--|| ORD_HDR : x\n");
    assert_eq!(joins(&doc), [(FK.0, FK.1, "many-to-one", "diagram", false)]);
    assert_eq!(report.unknown, ["GHOST"]);
}

#[test]
fn mermaid_lists_what_it_cannot_guess() {
    let mut doc = doc();
    let report = ok(&mut doc, "er.mermaid", "erDiagram\r\n  cust_mst }o--o{ ord_hdr : x\r\n  ord_hdr ||..|| ord_hdr : y\r\n");
    assert!(doc.joins.is_empty());
    assert_eq!(
        report.skipped,
        ["cust_mst - ord_hdr: the join columns cannot be guessed", "ord_hdr - ord_hdr: the join columns cannot be guessed"]
    );
}

#[test]
fn dictionary_confirms_a_join_the_diagram_only_guessed() {
    let mut doc = doc();
    ok(&mut doc, "er.mmd", "erDiagram\n  cust_mst ||--o{ ord_hdr : places\n");
    let report = ok(&mut doc, "d.csv", "table,column,joins_to\nord_hdr,c_id,cust_mst.c_id\n");
    assert_eq!(joins(&doc), [(FK.0, FK.1, "many-to-one", "dictionary", true)]);
    assert_eq!(report.updated, 1);
}

#[test]
fn dbml_refs_become_joins() {
    for dbml in [
        "Ref: ord_hdr.c_id > cust_mst.c_id",
        "Ref: cust_mst.c_id < ord_hdr.c_id",
        "Table ord_hdr {\n  o_id int [pk]\n  c_id int [ref: > cust_mst.c_id]\n}",
        "ref fk_1: public.ord_hdr.\"c_id\" > \"cust_mst\".c_id",
    ] {
        let mut doc = doc();
        ok(&mut doc, "er.dbml", dbml);
        assert_eq!(joins(&doc), [(FK.0, FK.1, "many-to-one", "diagram", true)], "{dbml}");
    }
}

#[test]
fn unsupported_or_damaged_files_are_refused() {
    for name in ["a.exe", "a.png", "a.docx", "a.json", "a", "a.jpg", "a.pdf"] {
        refused(name, b"CREATE TABLE x");
    }
    assert!(refused("a.exe", b"x").starts_with("Use CSV, JSON"));
    assert!(refused("a.md", &[0xff, 0xfe, 0x00]).contains("could not be read"));
}

#[test]
fn images_and_pdf_are_stored_but_not_read() {
    for (name, content) in
        [("er.png", &[0x89, 0x50, 0x4E, 0x47, 1][..]), ("er.JPEG", &[0xFF, 0xD8, 0xFF]), ("er.pdf", b"%PDF-1.7")]
    {
        let report = run(&mut doc(), name, content).unwrap();
        assert!(report.note.contains("not read"), "{name}");
    }
}

#[test]
fn a_docx_may_declare_many_namespaces() {
    let declarations: String = (0..200).map(|i| format!(" xmlns:n{i}=\"u\"")).collect();
    let mut doc = doc();
    let file = docx(&format!("<w:p{declarations}><w:r><w:t>Net value.</w:t></w:r></w:p>"));
    run(&mut doc, "d.docx", &file).unwrap();
    assert_eq!(doc.description, "Net value.");
}

#[test]
fn values_from_a_file_do_not_make_a_comment_a_written_text() {
    let mut doc = doc();
    doc.tables[0].columns[0].meaning = "db comment".into();
    let table = doc.tables[0].name.clone();
    let column = doc.tables[0].columns[0].name.clone();
    let csv = format!("table,column,meaning,joins_to,values\n{table},{column},,,1=one\n");

    ok(&mut doc, "v.csv", &csv);

    let column = &doc.tables[0].columns[0];
    assert_eq!((column.values.get("1"), column.origin.as_str()), (Some("one"), ""));
}

#[test]
fn thousands_of_words_and_joins_are_matched_in_any_letter_case_and_direction() {
    const MANY: usize = 4000;
    let names: Vec<String> = (0..MANY).map(|i| format!("c{i}")).collect();
    let columns: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut doc =
        dbsc_core::KnowledgeModel { tables: vec![table("s", "a", &columns), table("s", "b", &columns)], ..Default::default() };
    let stored = |from: &str, to: &str, origin: &str, excluded: bool| dbsc_core::JoinInfo {
        from: from.into(),
        to: to.into(),
        origin: origin.into(),
        excluded,
        ..Default::default()
    };
    // The first of two stored joins of one pair is the one a file is matched with.
    doc.joins = vec![
        stored("S.B.C0", "s.a.c0", "inferred", false),
        stored("s.a.c0", "s.b.c0", "diagram", false),
        stored("s.a.c1", "s.b.c1", "diagram", true),
    ];
    doc.glossary = vec![dbsc_core::GlossaryTerm { term: "Word0".into(), meaning: "kept".into(), ..Default::default() }];

    let mut glossary = Vec::new();
    let mut joins = Vec::new();
    for i in 0..MANY {
        glossary.push(format!(r#"{{"term":"word{i}","meaning":"first {i}"}}"#));
        glossary.push(format!(r#"{{"term":"WORD{i}","meaning":"second {i}"}}"#));
        joins.push(format!(r#"{{"from":"s.a.c{i}","to":"s.b.c{i}"}}"#));
        joins.push(format!(r#"{{"from":"S.B.C{i}","to":"S.A.C{i}"}}"#));
    }
    let file = format!(r#"{{"glossary":[{}],"joins":[{}]}}"#, glossary.join(","), joins.join(","));
    let report = ok(&mut doc, "d.json", &file);

    // MANY - 1 new words, MANY - 2 new joins.
    assert_eq!((report.added, report.updated), (2 * MANY - 3, 1));
    let words: Vec<_> = doc.glossary.iter().map(|g| (g.term.clone(), g.meaning.clone())).collect();
    let expected: Vec<_> = std::iter::once(("Word0".to_string(), "kept".to_string()))
        .chain((1..MANY).map(|i| (format!("word{i}"), format!("first {i}"))))
        .collect();
    assert_eq!(words, expected);
    let got: Vec<_> = doc.joins.iter().map(|j| (j.from.clone(), j.to.clone(), j.origin.clone())).collect();
    let one = |from: &str, to: &str, origin: &str| (from.to_string(), to.to_string(), origin.to_string());
    let mut expected =
        vec![one("s.a.c0", "s.b.c0", "dictionary"), one("s.a.c0", "s.b.c0", "diagram"), one("s.a.c1", "s.b.c1", "diagram")];
    expected.extend((2..MANY).map(|i| one(&format!("s.a.c{i}"), &format!("s.b.c{i}"), "dictionary")));
    assert_eq!(got, expected);
}
