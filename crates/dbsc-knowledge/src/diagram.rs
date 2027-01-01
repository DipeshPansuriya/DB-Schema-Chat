//! Mermaid and DBML diagrams.

use std::sync::LazyLock;

use dbsc_core::{JoinInfo, KnowledgeModel};
use regex::Regex;

use crate::ImportReport;
use crate::import::{add_join, column_id, find_column, find_table, join_named};

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("a fixed pattern")
}

static MERMAID_LINE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"^\s*([\w."-]+)\s*([|}o]{2})(?:--|\.\.)([|{o]{2})\s*([\w."-]+)"#));
static DBML_REF: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r#"(?i)^\s*(?:ref\b[^:{]*:)?\s*([\w"]+(?:\.[\w"]+)?)\.([\w"]+)\s*([<>-])\s*([\w"]+(?:\.[\w"]+)?)\.([\w"]+)"#)
});
static DBML_TABLE: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(?i)^\s*table\s+([\w."]+)"#));
static DBML_INLINE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"(?i)^\s*([\w"]+).*\bref\s*:\s*([<>-])\s*([\w"]+(?:\.[\w"]+)?)\.([\w"]+)"#));

/// Mermaid names no columns, so they are guessed from the key names and left unconfirmed.
pub(crate) fn mermaid(doc: &mut KnowledgeModel, text: &str, report: &mut ImportReport) {
    for found in text.split('\n').filter_map(|line| MERMAID_LINE.captures(line)) {
        let (_, [left_name, left_end, right_end, right_name]) = found.extract();
        let (left, right) = (find_table(doc, left_name), find_table(doc, right_name));
        if left.is_none() {
            report.unknown.push(left_name.to_string());
        }
        if right.is_none() {
            report.unknown.push(right_name.to_string());
        }
        let (Some(left), Some(right)) = (left, right) else { continue };

        let (left_many, right_many) = (left_end.contains('}'), right_end.contains('{'));
        let (many, one) = if left_many { (left, right) } else { (right, left) };
        let (many_table, one_table) = (&doc.tables[many], &doc.tables[one]);
        let mut keys = one_table.columns.iter().filter(|c| c.pk);
        let key = match (keys.next(), keys.next()) {
            (Some(key), None) => Some(key),
            _ => None,
        };
        let columns = key.and_then(|key| {
            let column = find_column(many_table, &key.name)
                .or_else(|| find_column(many_table, &format!("{}_id", one_table.name)))
                .or_else(|| find_column(many_table, &format!("{}id", one_table.name)))?;
            Some((column_id(many_table, &many_table.columns[column]), column_id(one_table, key)))
        });
        match columns {
            Some((from, to)) if !(left_many && right_many) && many != one => {
                let kind = if left_many || right_many { "many-to-one" } else { "one-to-one" };
                let join = JoinInfo { from, to, kind: kind.into(), origin: "diagram".into(), ..JoinInfo::default() };
                add_join(doc, join, report);
            }
            _ => report.skipped.push(format!("{left_name} - {right_name}: the join columns cannot be guessed")),
        }
    }
}

pub(crate) fn dbml(doc: &mut KnowledgeModel, text: &str, report: &mut ImportReport) {
    let mut table = "";
    for line in text.split('\n') {
        if let Some(start) = DBML_TABLE.captures(line) {
            table = start.extract::<1>().1[0];
        } else if let Some(inline) = DBML_INLINE.captures(line).filter(|_| !table.is_empty()) {
            let (_, [column, sign, to_table, to_column]) = inline.extract();
            join(doc, (table, column), sign, (to_table, to_column), report);
        } else if let Some(found) = DBML_REF.captures(line) {
            let (_, [from_table, column, sign, to_table, to_column]) = found.extract();
            join(doc, (from_table, column), sign, (to_table, to_column), report);
        }
    }
}

fn join(doc: &mut KnowledgeModel, a: (&str, &str), sign: &str, b: (&str, &str), report: &mut ImportReport) {
    let (from, to) = if sign == "<" { (b, a) } else { (a, b) };
    let kind = if sign == "-" { "one-to-one" } else { "many-to-one" };
    join_named(doc, from, to, kind, "diagram", report);
}
