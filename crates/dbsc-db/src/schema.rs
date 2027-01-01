//! The introspection rows made into a knowledge model (`Dialects/SchemaRows.cs`).

use std::collections::{HashMap, HashSet};

use dbsc_core::{ColumnInfo, DbKind, JoinInfo, KnowledgeModel, TableInfo};

pub(crate) struct ColumnRow {
    pub schema: String,
    pub table: String,
    pub table_comment: String,
    pub column: String,
    pub data_type: String,
    pub column_comment: String,
    pub pk: bool,
}

/// `keys` are (from, to) as "schema.table.column"; a key to a column the account cannot see is left out.
pub(crate) fn build(kind: DbKind, columns: Vec<ColumnRow>, keys: Vec<(String, String)>) -> KnowledgeModel {
    let mut tables: Vec<TableInfo> = Vec::new();
    let mut at: HashMap<(String, String), usize> = HashMap::new();
    let mut names = HashSet::new();
    for c in columns {
        names.insert(format!("{}.{}.{}", c.schema, c.table, c.column));
        let index = *at.entry((c.schema.clone(), c.table.clone())).or_insert_with(|| {
            tables.push(TableInfo { schema: c.schema, name: c.table, meaning: c.table_comment, ..TableInfo::default() });
            tables.len() - 1
        });
        tables[index].columns.push(ColumnInfo {
            name: c.column,
            type_name: c.data_type,
            pk: c.pk,
            meaning: c.column_comment,
            ..ColumnInfo::default()
        });
    }
    let joins = keys
        .into_iter()
        .filter(|(from, to)| names.contains(from) && names.contains(to))
        .map(|(from, to)| JoinInfo { from, to, origin: "fk".into(), confirmed: true, ..JoinInfo::default() })
        .collect();
    KnowledgeModel { dialect: kind.id().into(), tables, joins, ..KnowledgeModel::default() }
}

#[cfg(test)]
mod tests {
    use dbsc_core::DbKind;

    use super::*;

    fn column(table: &str, name: &str, pk: bool) -> ColumnRow {
        ColumnRow {
            schema: "public".into(),
            table: table.into(),
            table_comment: format!("about {table}"),
            column: name.into(),
            data_type: "integer".into(),
            column_comment: String::new(),
            pk,
        }
    }

    #[test]
    fn rows_become_tables_in_order_and_keys_to_unseen_columns_are_dropped() {
        let model = build(
            DbKind::Postgres,
            vec![column("b", "id", true), column("b", "a_id", false), column("a", "id", true)],
            vec![("public.b.a_id".into(), "public.a.id".into()), ("public.b.a_id".into(), "public.hidden.id".into())],
        );
        assert_eq!(model.dialect, "postgres");
        assert_eq!(model.tables.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(model.tables[0].meaning, "about b");
        assert_eq!(model.tables[0].columns.len(), 2);
        assert!(model.tables[0].columns[0].pk);
        assert_eq!(model.joins.len(), 1);
        let join = &model.joins[0];
        assert_eq!(
            (join.from.as_str(), join.to.as_str(), join.origin.as_str(), join.confirmed),
            ("public.b.a_id", "public.a.id", "fk", true)
        );
        assert_eq!(join.kind, "many-to-one");
    }
}
