//! Tables from one more schema file, on top of the stored ones (`add_schema`).

use dbsc_core::{DbKind, KnowledgeModel};
use dbsc_knowledge::{add_schema, read_schema};

fn stored(sql: &str, kind: DbKind) -> KnowledgeModel {
    read_schema(sql.as_bytes(), kind).unwrap().0
}

fn names(model: &KnowledgeModel) -> Vec<&str> {
    model.tables.iter().map(|t| t.name.as_str()).collect()
}

fn keys(model: &KnowledgeModel) -> Vec<(&str, &str)> {
    model.joins.iter().map(|j| (j.from.as_str(), j.to.as_str())).collect()
}

#[test]
fn tables_are_added_or_updated_and_the_others_stay() {
    let old = stored(
        "CREATE TABLE cust (id int PRIMARY KEY); CREATE TABLE ord (id int PRIMARY KEY, c int REFERENCES cust (id));\n\
         CREATE TABLE gone_col (x int PRIMARY KEY); CREATE TABLE ref_it (x int REFERENCES gone_col (x));",
        DbKind::Postgres,
    );
    let file = "CREATE TABLE ord_ln (o int REFERENCES ord, c int REFERENCES public.cust (id), q int);\n\
                CREATE TABLE gone_col (y int);\nCREATE TABLE bad (z int REFERENCES nowhere (z));";

    let added = add_schema(file.as_bytes(), DbKind::Postgres, &old, "more.sql").unwrap();

    assert_eq!(names(&added.model), ["bad", "cust", "gone_col", "ord", "ord_ln", "ref_it"]);
    assert_eq!((added.updated, added.kept), (1, 3));
    assert_eq!(
        keys(&added.model),
        [("public.ord.c", "public.cust.id"), ("public.ord_ln.c", "public.cust.id"), ("public.ord_ln.o", "public.ord.id")],
        "a key to a column the new file no longer has goes"
    );
    assert_eq!((added.report.tables, added.report.joins), (3, 2), "the report counts the file");
    assert_eq!(added.report.unknown, ["public.nowhere.z"]);
}

#[test]
fn sqlserver_keeps_the_stored_spelling_of_a_name() {
    let old = stored("CREATE TABLE Cust (Id int PRIMARY KEY);", DbKind::SqlServer);
    let file = "CREATE TABLE CUST (ID int PRIMARY KEY, nm int); CREATE TABLE ord (c int REFERENCES cust (id));";

    let added = add_schema(file.as_bytes(), DbKind::SqlServer, &old, "more.sql").unwrap();

    assert_eq!(names(&added.model), ["Cust", "ord"]);
    assert_eq!(added.model.tables[0].columns[0].name, "Id");
    assert_eq!(keys(&added.model), [("dbo.ord.c", "dbo.Cust.Id")]);
    assert_eq!((added.updated, added.kept), (1, 0));
}

#[test]
fn the_limits_of_the_reader_hold_for_the_sum() {
    let many = |from: usize, to: usize| (from..to).map(|i| format!("CREATE TABLE t{i} (a int);\n")).collect::<String>();
    let old = stored(&many(0, 1_500), DbKind::Postgres);
    assert!(
        add_schema(many(1_000, 2_000).as_bytes(), DbKind::Postgres, &old, "more.sql").is_ok(),
        "an updated table counts once"
    );
    let refused = add_schema(many(1_500, 2_001).as_bytes(), DbKind::Postgres, &old, "more.sql").unwrap_err();
    assert!(refused.0.contains("2000 tables"), "{}", refused.0);
}
