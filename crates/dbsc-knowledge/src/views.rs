//! Virtual views (PLAN.md 11.3, step 4): the limits and the rules for a definition, which stored views are usable, and
//! the splice in front of the model's SQL. A view's SQL is hostile text, like model SQL: nothing here makes it safe.
//! The guard reads the whole text after the splice, and only what it prints is run.

use std::collections::{BTreeMap, HashSet};

use dbsc_core::{DbKind, GuardResult, KnowledgeModel, Nest, ViewInfo, size_problem};
use sqlparser::dialect::{Dialect, GenericDialect, MsSqlDialect, PostgreSqlDialect};
use sqlparser::tokenizer::{Token, Tokenizer};

use crate::import::same;

/// Stored in one workspace.
pub const MAX_STORED_VIEWS: usize = 30;
pub const MAX_COLUMNS: usize = 40;
pub const MAX_NOTES: usize = 5;
/// The meaning of a view or a column, and one note. Lengths are UTF-16 units, as the SQL size check counts them.
pub const MAX_TEXT_LENGTH: usize = 200;
pub const MAX_SQL_LENGTH: usize = 4_000;
/// White space not counted.
pub const MAX_SQL_TOKENS: usize = 1_000;

/// Why this definition is refused: the name and clash rules and the limits on SQL and texts. `names` holds the tables
/// of the database and the stored views. The caller checks the number of views and, before this call, of columns.
pub fn definition_problem(names: &KnowledgeModel, view: &ViewInfo) -> Option<String> {
    let name = &view.name;
    if !name.strip_prefix("v_").is_some_and(|rest| (1..=40).contains(&rest.len()) && rest.bytes().all(plain)) {
        return Some("The name must be v_ and then 1 to 40 of the letters a-z, digits and _.".into());
    }
    if names.tables.iter().any(|t| same(name, &t.name) || t.columns.iter().any(|c| same(name, &c.name))) {
        return Some("A table or a column of the database already has this name.".into());
    }
    if let Some(problem) = sql_problem(&view.sql) {
        return Some(problem);
    }
    if too_long(&view.meaning) {
        return Some(format!("The meaning is longer than {MAX_TEXT_LENGTH} characters."));
    }
    if view.notes.len() > MAX_NOTES || view.notes.iter().any(|note| too_long(note)) {
        return Some(format!("At most {MAX_NOTES} notes of {MAX_TEXT_LENGTH} characters are allowed."));
    }
    let mut seen = HashSet::new();
    for column in &view.columns {
        let shown = shown(&column.name);
        let mut bytes = column.name.bytes();
        if !(column.name.len() <= 63 && bytes.next().is_some_and(|b| b.is_ascii_lowercase()) && bytes.all(plain)) {
            return Some(format!(
                "The column name \"{shown}\" must start with a letter a-z and hold only a-z, digits and _ (at most 63). \
                 Name every column."
            ));
        }
        if !seen.insert(column.name.as_str()) {
            return Some(format!("The column \"{shown}\" is named twice."));
        }
        if same(&column.name, name)
            || names.tables.iter().any(|t| same(&column.name, &t.name))
            || names.views.iter().any(|v| same(&column.name, &v.name))
        {
            return Some(format!("The column \"{shown}\" has the name of a table or a view."));
        }
        if too_long(&column.meaning) {
            return Some(format!("The meaning of column \"{shown}\" is longer than {MAX_TEXT_LENGTH} characters."));
        }
    }
    None
}

/// The statement that proves, with the view alone, that a view is one query.
pub fn wrap(name: &str, sql: &str) -> String {
    format!("WITH {name} AS ({sql}) SELECT * FROM {name}")
}

/// The views whose name is a word of `sql`, without regard to letter case; a written text or a comment is no word.
/// None when `sql` cannot be split into words: the guard refuses it.
pub fn named_in<'a>(kind: DbKind, sql: &str, views: &[&'a ViewInfo]) -> Vec<&'a ViewInfo> {
    let dialect: &dyn Dialect = match kind {
        DbKind::Postgres => &PostgreSqlDialect {},
        DbKind::SqlServer => &MsSqlDialect {},
    };
    let Ok(tokens) = Tokenizer::new(dialect, sql).tokenize() else { return Vec::new() };
    let words: HashSet<String> = tokens
        .into_iter()
        .filter_map(|token| if let Token::Word(word) = token { Some(word.value.to_lowercase()) } else { None })
        .collect();
    views.iter().copied().filter(|view| words.contains(&view.name.to_lowercase())).collect()
}

/// `sql` with `views` in front of it as `WITH` queries, so that nothing `sql` writes is in view inside one of them.
/// A `WITH` of `sql` goes on after them.
pub fn expand(sql: &str, views: &[&ViewInfo]) -> String {
    if views.is_empty() {
        return sql.to_string();
    }
    let list: Vec<String> = views.iter().map(|view| format!("{} AS ({})", view.name, view.sql)).collect();
    let list = list.join(", ");
    match after_word(sql, "with").filter(|rest| after_word(rest, "recursive").is_none()) {
        Some(rest) => format!("WITH {list}, {}", rest.trim_start_matches(|c: char| c.is_ascii_whitespace())),
        None => format!("WITH {list} {sql}"),
    }
}

/// What follows `word`, when `sql` starts with it as a whole word.
fn after_word<'a>(sql: &'a str, word: &str) -> Option<&'a str> {
    let sql = sql.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (first, rest) = sql.split_at_checked(word.len())?;
    let goes_on = rest.starts_with(|c: char| c.is_alphanumeric() || c == '_');
    (first.eq_ignore_ascii_case(word) && !goes_on).then_some(rest)
}

/// The stored views that may be sent and added: confirmed, within the rules against today's `catalog`, accepted by
/// `guard` alone and wrapped, and printed by it as when they were saved. The map holds, by name, why each other
/// confirmed view is not: a database, a schema or an exclusion changed, or it never passed a check.
pub fn usable<'a>(
    doc: &'a KnowledgeModel,
    catalog: &KnowledgeModel,
    guard: impl Fn(&str) -> GuardResult,
) -> (Vec<&'a ViewInfo>, BTreeMap<String, String>) {
    let (mut found, mut problems) = (Vec::new(), BTreeMap::new());
    if !doc.views.iter().any(|view| view.confirmed) {
        return (found, problems);
    }
    let names = KnowledgeModel { tables: catalog.tables.clone(), views: doc.views.clone(), ..Default::default() };
    // The view route and an upload keep no more than `MAX_STORED_VIEWS`; a document that holds more all the same
    // costs a question no more guard calls than that.
    for (number, view) in doc.views.iter().filter(|view| view.confirmed).enumerate() {
        let too_many =
            (number >= MAX_STORED_VIEWS).then(|| format!("Only the first {MAX_STORED_VIEWS} views are offered. Delete some."));
        match too_many.or_else(|| problem(&names, view, &guard)) {
            None => found.push(view),
            Some(reason) => {
                problems.insert(view.name.clone(), reason);
            }
        }
    }
    (found, problems)
}

fn problem(names: &KnowledgeModel, view: &ViewInfo, guard: &impl Fn(&str) -> GuardResult) -> Option<String> {
    if names.views.iter().filter(|other| same(&other.name, &view.name)).count() > 1 {
        return Some("Another view has this name.".into());
    }
    if !(1..=MAX_COLUMNS).contains(&view.columns.len()) {
        return Some(format!("A view needs 1 to {MAX_COLUMNS} columns. Save the view again."));
    }
    if let Some(reason) = definition_problem(names, view) {
        return Some(reason);
    }
    // Alone first: it proves the SQL is one query and cannot close the bracket of the wrapped text early.
    match guard(&view.sql).and_then(|_| guard(&wrap(&view.name, &view.sql))) {
        Err(rejection) => Some(rejection.reason),
        Ok(safe) if safe.as_str() != view.checked => Some("The tables or the exclusions changed. Save the view again.".into()),
        Ok(_) => None,
    }
}

/// A name from a file, cut for a message.
pub(crate) fn shown(name: &str) -> String {
    match name.char_indices().nth(60) {
        Some((at, _)) => format!("{}...", &name[..at]),
        None => name.into(),
    }
}

fn plain(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'
}

fn too_long(text: &str) -> bool {
    text.encode_utf16().count() > MAX_TEXT_LENGTH
}

/// The length is checked before the text is split. Text that cannot be split is refused: it cannot be counted.
fn sql_problem(sql: &str) -> Option<String> {
    let mut unread = false;
    let problem = size_problem(sql, MAX_SQL_LENGTH, MAX_SQL_TOKENS, 0, |text| {
        let tokens = Tokenizer::new(&GenericDialect {}, text).tokenize();
        unread = tokens.is_err();
        tokens.into_iter().flatten().filter(|t| !matches!(t, Token::Whitespace(_))).map(|_| Nest::Flat)
    });
    problem.or_else(|| unread.then(|| "The SQL could not be read.".into()))
}
