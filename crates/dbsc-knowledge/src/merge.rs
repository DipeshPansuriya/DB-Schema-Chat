use std::collections::{HashMap, HashSet};

use dbsc_core::{ColumnInfo, KnowledgeModel, TableInfo};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MergeSummary {
    pub added: usize,
    pub removed: usize,
    pub tables: usize,
    pub joins: usize,
    /// Texts a person or an uploaded file wrote on columns that a kept table no longer has. Not part of the answer to a
    /// read of a database, which lists the columns that are gone.
    #[serde(skip)]
    pub lost_texts: usize,
}

/// A stored text that a person or an uploaded file wrote. A comment has no origin and follows the new comment.
fn written(meaning: &str, origin: &str) -> bool {
    !meaning.is_empty() && !origin.is_empty()
}

/// Structure comes from the live database; what people wrote about it is kept (PLAN.md D9).
pub fn merge(existing: KnowledgeModel, mut live: KnowledgeModel) -> (KnowledgeModel, MergeSummary) {
    let mut old: HashMap<String, TableInfo> =
        existing.tables.into_iter().map(|t| (format!("{}.{}", t.schema, t.name), t)).collect();
    let mut added = 0;
    let mut lost_texts = 0;
    for table in &mut live.tables {
        let Some(before) = old.remove(&format!("{}.{}", table.schema, table.name)) else {
            added += 1;
            continue;
        };
        if written(&before.meaning, &before.origin) {
            (table.meaning, table.origin, table.file) = (before.meaning, before.origin, before.file);
        }
        table.usage = before.usage;
        table.excluded = before.excluded;
        let mut columns: HashMap<String, ColumnInfo> = before.columns.into_iter().map(|c| (c.name.clone(), c)).collect();
        for column in &mut table.columns {
            let Some(was) = columns.remove(&column.name) else { continue };
            if written(&was.meaning, &was.origin) {
                (column.meaning, column.origin, column.file) = (was.meaning, was.origin, was.file);
            }
            column.values = was.values;
            column.excluded = was.excluded;
        }
        lost_texts += columns.values().filter(|c| written(&c.meaning, &c.origin)).count();
    }

    let names: HashSet<String> =
        live.tables.iter().flat_map(|t| t.columns.iter().map(move |c| format!("{}.{}.{}", t.schema, t.name, c.name))).collect();
    // A foreign key marked wrong stays so: the join read again takes the mark over.
    let wrong: HashSet<(String, String)> =
        existing.joins.iter().filter(|j| j.excluded).map(|j| (j.from.clone(), j.to.clone())).collect();
    for join in &mut live.joins {
        join.excluded |= wrong.contains(&(join.from.clone(), join.to.clone()));
    }
    let mut joins: Vec<_> =
        existing.joins.into_iter().filter(|j| names.contains(&j.from) && names.contains(&j.to) && j.origin != "fk").collect();
    let known: HashSet<(String, String)> = joins.iter().map(|j| (j.from.clone(), j.to.clone())).collect();
    joins.extend(live.joins.into_iter().filter(|j| !known.contains(&(j.from.clone(), j.to.clone()))));
    live.joins = joins;
    live.description = existing.description;
    live.glossary = existing.glossary;
    live.views = existing.views;
    let summary = MergeSummary { added, removed: old.len(), tables: live.tables.len(), joins: live.joins.len(), lost_texts };
    (live, summary)
}
