//! The two sample databases as the app knows them after the harness has set them up (`samples/model_test.py`): the
//! catalog, then the three uploads, then every guessed join confirmed. The catalog is read from the sample's own
//! `postgres.sql`, so no database is needed.

use std::path::PathBuf;

use dbsc_core::{ColumnInfo, KnowledgeModel, TableInfo};
use sqlparser::ast::{ColumnOption, DataType, Statement, TableConstraint};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

use super::ok;

pub fn folder(sample: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../samples").join(sample)
}

pub fn read(sample: &str, file: &str) -> String {
    std::fs::read_to_string(folder(sample).join(file)).unwrap_or_else(|e| panic!("{sample}/{file}: {e}"))
}

/// As PostgreSQL's `format_type` writes it, which is what introspection stores.
fn type_name(data_type: &DataType) -> String {
    let text = data_type.to_string().to_lowercase().replace(", ", ",");
    match text.as_str() {
        "int" => "integer".into(),
        "time" => "time without time zone".into(),
        "timestamp" => "timestamp without time zone".into(),
        _ => text.replace("varchar(", "character varying(").replace("char(", "character("),
    }
}

fn table_of(statement: &str) -> TableInfo {
    let parsed = Parser::parse_sql(&PostgreSqlDialect {}, statement).unwrap_or_else(|e| panic!("{statement}: {e}"));
    let Statement::CreateTable(create) = &parsed[0] else { panic!("{statement}") };
    let mut keys: Vec<String> = Vec::new();
    for constraint in &create.constraints {
        if let TableConstraint::PrimaryKey(key) = constraint {
            keys.extend(key.columns.iter().map(|c| c.to_string()));
        }
    }
    let columns = create
        .columns
        .iter()
        .map(|column| {
            let name = column.name.value.clone();
            let pk = keys.contains(&name) || column.options.iter().any(|o| matches!(o.option, ColumnOption::PrimaryKey(_)));
            ColumnInfo { name, type_name: type_name(&column.data_type), pk, ..Default::default() }
        })
        .collect();
    TableInfo { schema: "public".into(), name: create.name.to_string(), columns, ..Default::default() }
}

/// The statements that start with `start`, each up to its `;`.
fn statements<'a>(sql: &'a str, start: &'a str) -> impl Iterator<Item = &'a str> {
    sql.match_indices(start).map(|(at, _)| &sql[at..at + sql[at..].find(';').expect("a `;`") + 1])
}

pub fn sample(name: &str) -> KnowledgeModel {
    let sql = read(name, "postgres.sql").replace("CREATE UNLOGGED TABLE", "CREATE TABLE");
    let mut doc = KnowledgeModel { dialect: "postgres".into(), ..Default::default() };
    doc.tables = statements(&sql, "CREATE TABLE ").map(table_of).collect();
    // The one view of the samples; introspection lists views with the tables.
    if sql.contains("CREATE VIEW v_order_total") {
        let column = |name: &str, kind: &str| ColumnInfo { name: name.into(), type_name: kind.into(), ..Default::default() };
        let columns = vec![column("o_id", "integer"), column("total", "numeric")];
        doc.tables.push(TableInfo { schema: "public".into(), name: "v_order_total".into(), columns, ..Default::default() });
    }
    let keys_and_comments: Vec<&str> = statements(&sql, "CREATE TABLE ").chain(statements(&sql, "COMMENT ON ")).collect();
    ok(&mut doc, "schema.sql", &keys_and_comments.join("\n"));
    for file in ["dictionary.csv", "description.md", "er.mmd"] {
        ok(&mut doc, file, &read(name, file));
    }
    doc.joins.iter_mut().for_each(|join| join.confirmed = true);
    doc
}

/// One block of a question file.
pub struct Question {
    pub id: String,
    pub text: String,
    pub sql: String,
}

/// The questions of a file that are scored (a `void` one is not).
pub fn questions(sample: &str, file: &str) -> Vec<Question> {
    let text = read(sample, file);
    let field = |block: &str, key: &str| block.lines().find_map(|l| l.strip_prefix(key)).map(str::to_string);
    text.split("\n## ")
        .skip(1)
        .filter(|block| field(block, "void: ").is_none())
        .filter_map(|block| {
            let sql: Vec<&str> =
                block.split("```sql").skip(1).filter_map(|part| part.split_once('\n')?.1.split("```").next()).collect();
            Some(Question {
                id: block.split_whitespace().next()?.to_string(),
                text: field(block, "question: ")?,
                sql: sql.join("\n"),
            })
        })
        .collect()
}

/// The tables of `doc` a reference query names, without their schema.
pub fn tables_named<'a>(doc: &'a KnowledgeModel, sql: &str) -> Vec<&'a str> {
    // text in quotes is data, not a name
    let outside: String = sql.split('\'').step_by(2).collect::<Vec<_>>().join(" ").to_lowercase();
    let words: std::collections::HashSet<&str> = outside.split(|c: char| !(c.is_alphanumeric() || c == '_')).collect();
    doc.tables.iter().map(|t| t.name.as_str()).filter(|name| words.contains(name)).collect()
}
