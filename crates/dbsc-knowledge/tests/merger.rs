mod common;

use common::*;
use dbsc_core::{JoinInfo, KnowledgeModel, TableInfo};
use dbsc_knowledge::{MergeSummary, merge};

fn join(from: &str, to: &str, origin: &str, confirmed: bool) -> JoinInfo {
    JoinInfo { from: from.into(), to: to.into(), origin: origin.into(), confirmed, ..Default::default() }
}

/// As introspection gives it: the foreign key to a column that cannot be seen is already left out.
fn live() -> KnowledgeModel {
    let mut b = table("public", "b", &["a_id"]);
    b.meaning = "db comment".into();
    KnowledgeModel {
        dialect: "postgres".into(),
        tables: vec![table("public", "a", &["id"]), b],
        joins: vec![join("public.b.a_id", "public.a.id", "fk", true)],
        ..Default::default()
    }
}

#[test]
fn keeps_edits_and_own_joins_drops_what_the_database_no_longer_has() {
    let mut old = live();
    old.tables[1].excluded = true;
    old.tables.push(TableInfo { schema: "public".into(), name: "gone".into(), ..Default::default() });
    old.joins = vec![join("public.a.id", "public.b.a_id", "user", true), join("public.gone.x", "public.a.id", "user", false)];

    let (merged, summary) = merge(old, live());

    assert!(merged.tables[1].excluded);
    assert_eq!(merged.tables[1].meaning, "db comment");
    assert_eq!(merged.joins.iter().map(|j| j.origin.as_str()).collect::<Vec<_>>(), ["user", "fk"]);
    assert_eq!(summary, MergeSummary { added: 0, removed: 1, tables: 2, joins: 2, lost_texts: 0 });
}

#[test]
fn keeps_what_people_wrote_and_takes_structure_from_the_database() {
    let mut old = live();
    old.description = "d".into();
    old.tables[0].meaning = "mine".into();
    old.tables[0].origin = "user".into();
    old.tables[0].usage = "u".into();
    old.tables[1].meaning = String::new();
    old.tables[0].columns[0].meaning = "key".into();
    old.tables[0].columns[0].origin = "user".into();
    old.tables[0].columns[0].excluded = true;
    old.tables[0].columns[0].values.insert("1".into(), "one".into());
    old.tables[0].columns[0].type_name = "old type".into();
    old.tables.remove(1);

    let (merged, summary) = merge(old, live());

    let a = &merged.tables[0];
    assert_eq!((a.meaning.as_str(), a.origin.as_str(), a.usage.as_str()), ("mine", "user", "u"));
    assert_eq!((a.columns[0].meaning.as_str(), a.columns[0].type_name.as_str(), a.columns[0].excluded), ("key", "int", true));
    assert_eq!(a.columns[0].values.get("1"), Some("one"));
    assert_eq!(merged.description, "d");
    assert_eq!(summary, MergeSummary { added: 1, removed: 0, tables: 2, joins: 1, lost_texts: 0 });
}

#[test]
fn a_comment_follows_the_new_one_and_a_written_text_stays() {
    let mut old = live();
    (old.tables[0].meaning, old.tables[0].columns[0].meaning) = ("old comment".into(), "old comment".into());
    (old.tables[1].meaning, old.tables[1].origin) = ("from a file".into(), "dictionary".into());
    (old.tables[1].columns[0].meaning, old.tables[1].columns[0].origin) = ("typed".into(), "user".into());
    let mut new = live();
    (new.tables[0].meaning, new.tables[0].columns[0].meaning) = ("new comment".into(), String::new());
    new.tables[1].columns[0].meaning = "new comment".into();

    let (merged, _) = merge(old, new);

    assert_eq!(merged.tables[0].meaning, "new comment");
    assert_eq!(merged.tables[0].columns[0].meaning, "", "a removed comment goes too");
    assert_eq!(merged.tables[1].meaning, "from a file");
    assert_eq!(merged.tables[1].columns[0].meaning, "typed");
}

#[test]
fn a_written_text_on_a_column_that_is_gone_is_counted() {
    let mut old = live();
    old.tables[0] = table("public", "a", &["id", "typed", "filed", "commented", "bare"]);
    for (column, meaning, origin) in [(1, "mine", "user"), (2, "uploaded", "dictionary"), (3, "comment", "")] {
        old.tables[0].columns[column].meaning = meaning.into();
        old.tables[0].columns[column].origin = origin.into();
    }

    let (_, summary) = merge(old, live());

    // A comment goes with its column in the database or the file; a column with no text loses none.
    assert_eq!(summary.lost_texts, 2);
}
