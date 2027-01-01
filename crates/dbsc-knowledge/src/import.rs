//! Uploads. They only describe tables the live database has: unknown names are reported, never created, and what the
//! user typed on the Review screen wins (PLAN.md D9). An upload is untrusted: every size is checked before the work.

use std::collections::{HashMap, HashSet};

use dbsc_core::{ColumnInfo, GlossaryTerm, GuardLimits, JoinInfo, KnowledgeModel, TableInfo, ViewColumn, ViewInfo};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::views::{self, MAX_COLUMNS, MAX_STORED_VIEWS};
use crate::{ddl, diagram, docx};

const MAX_BYTES: usize = 10 * 1024 * 1024;
/// SQL is smaller: the tokenizer holds every token of the file, hundreds of bytes of memory for each byte read.
pub(crate) const MAX_SQL_BYTES: usize = 2 * 1024 * 1024;
const MAX_TEXT: usize = 50_000;
/// Per column: the values are searched one by one, and all of them go into the prompt.
const MAX_VALUES: usize = 10_000;
/// As the reference's JSON reader: objects and arrays inside each other.
const MAX_JSON_DEPTH: usize = 64;

/// Why an upload was refused; safe to show.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct ImportError(pub String);

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub added: usize,
    pub updated: usize,
    pub unknown: Vec<String>,
    pub skipped: Vec<String>,
    pub note: String,
    /// Where the first join of each pair is in the document, built at the first join of the file.
    #[serde(skip)]
    joins: Option<HashMap<(String, String), usize>>,
}

pub(crate) fn refuse(message: impl Into<String>) -> ImportError {
    ImportError(message.into())
}

pub(crate) fn unreadable() -> ImportError {
    refuse("The file could not be read. Check that it is not damaged and has the right format.")
}

pub(crate) fn too_long_description() -> ImportError {
    refuse(format!("The description would be longer than {MAX_TEXT} characters."))
}

/// Adds what an upload says to `doc`. It only describes tables `doc` already has, and what the user typed wins.
/// After an error `doc` may hold part of the file: do not save it.
pub fn import(
    doc: &mut KnowledgeModel,
    file_name: &str,
    content: &[u8],
    limits: &GuardLimits,
) -> Result<ImportReport, ImportError> {
    let base = file_name.rsplit('/').next().unwrap_or_default();
    let extension = base.rfind('.').map_or(String::new(), |at| base[at..].to_lowercase());
    if extension == ".sql" && content.len() > MAX_SQL_BYTES {
        return Err(refuse("The SQL file is larger than 2 MB."));
    }
    if content.len() > MAX_BYTES {
        return Err(refuse("The file is larger than 10 MB."));
    }
    let mut report = ImportReport::default();
    let before = doc.clone();
    match extension.as_str() {
        ".csv" => csv(doc, text(content)?, &mut report)?,
        ".json" => json(doc, text(content)?, &mut report)?,
        ".md" | ".txt" => describe(doc, text(content)?, &mut report)?,
        ".docx" => describe(doc, &docx::text(content)?, &mut report)?,
        ".mmd" | ".mermaid" => diagram::mermaid(doc, text(content)?, &mut report),
        ".dbml" => diagram::dbml(doc, text(content)?, &mut report),
        ".png" if content.starts_with(&[0x89, 0x50, 0x4E, 0x47]) => stored(&mut report),
        ".jpg" | ".jpeg" if content.starts_with(&[0xFF, 0xD8, 0xFF]) => stored(&mut report),
        ".pdf" if content.starts_with(b"%PDF") => stored(&mut report),
        ".sql" => ddl::import(doc, text(content)?, limits, &mut report)?,
        _ => {
            return Err(refuse("Use CSV, JSON, MD, TXT, DOCX, Mermaid (.mmd), DBML, PNG, JPG or PDF with matching content."));
        }
    }
    name_changes(&before, doc, base);
    Ok(report)
}

/// Characters kept of a file's name.
const MAX_FILE_NAME: usize = 200;

/// A character a one-line name must not hold: a control character, a line or paragraph separator, a character that
/// changes the direction of text, or one of no width. The joiners U+200C and U+200D are kept: Indic scripts, Persian
/// and joined emoji need them. The names of files and of chats follow this one rule.
pub fn hidden_in_name(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}'
        )
}

/// The name of a file as it is kept and shown: the last part of a path, written with `/` or `\`, without the
/// characters of [`hidden_in_name`], at most 200 characters. Empty when nothing is left.
pub fn clean_file_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    last.chars().filter(|&c| !hidden_in_name(c)).take(MAX_FILE_NAME).collect()
}

/// Names `file` on each text the upload wrote. An upload adds no table or column, so both documents list them in the
/// same order; glossary words are only added at the end.
fn name_changes(before: &KnowledgeModel, doc: &mut KnowledgeModel, file: &str) {
    let file = clean_file_name(file);
    let wrote = |origin: &str| origin == "dictionary";
    for (table, was) in doc.tables.iter_mut().zip(&before.tables) {
        let changed = table.meaning != was.meaning || table.meaning.is_empty() && table.usage != was.usage;
        if changed && wrote(&table.origin) {
            table.file = file.clone();
        }
        for (column, was) in table.columns.iter_mut().zip(&was.columns) {
            if column.meaning != was.meaning && wrote(&column.origin) {
                column.file = file.clone();
            }
        }
    }
    let known: HashSet<(&str, &str, &str)> =
        before.joins.iter().map(|j| (j.from.as_str(), j.to.as_str(), j.origin.as_str())).collect();
    for join in &mut doc.joins {
        if !known.contains(&(join.from.as_str(), join.to.as_str(), join.origin.as_str())) {
            join.file = file.clone();
        }
    }
    doc.glossary.iter_mut().skip(before.glossary.len()).for_each(|term| term.file = file.clone());
}

/// Names `file` on each comment and key of a model that was read from a schema file.
pub fn named_file(model: &mut KnowledgeModel, file: &str) {
    let file = clean_file_name(file);
    for table in &mut model.tables {
        if !table.meaning.is_empty() {
            table.file = file.clone();
        }
        for column in table.columns.iter_mut().filter(|c| !c.meaning.is_empty()) {
            column.file = file.clone();
        }
    }
    model.joins.iter_mut().for_each(|join| join.file = file.clone());
}

fn stored(report: &mut ImportReport) {
    report.note = "Stored as an attachment. Pictures and PDF are not read yet.".into();
}

/// Strict UTF-8, without a byte order mark.
fn text(content: &[u8]) -> Result<&str, ImportError> {
    std::str::from_utf8(content).map(|t| t.trim_start_matches('\u{feff}')).map_err(|_| unreadable())
}

fn describe(doc: &mut KnowledgeModel, text: &str, report: &mut ImportReport) -> Result<(), ImportError> {
    let text = text.replace("\r\n", "\n");
    let text = text.trim();
    if text.is_empty() || doc.description.contains(text) {
        return Ok(());
    }
    let joined = if doc.description.is_empty() { text.to_string() } else { format!("{}\n\n{text}", doc.description) };
    if joined.encode_utf16().count() > MAX_TEXT {
        return Err(too_long_description());
    }
    doc.description = joined;
    report.added += 1;
    Ok(())
}

/// Equal without regard to letter case, one character for one.
pub(crate) fn same(a: &str, b: &str) -> bool {
    a.chars().map(upper).eq(b.chars().map(upper))
}

fn upper(c: char) -> char {
    let mut upper = c.to_uppercase();
    if upper.len() == 1 { upper.next().unwrap_or(c) } else { c }
}

/// One text for all that are `same`.
fn folded(text: &str) -> String {
    text.chars().map(upper).collect()
}

/// One key for both directions of a join.
fn pair(join: &JoinInfo) -> (String, String) {
    let (from, to) = (folded(&join.from), folded(&join.to));
    if from <= to { (from, to) } else { (to, from) }
}

fn unquoted(name: &str) -> String {
    name.replace('"', "").trim().to_string()
}

/// The table of that name, with or without its schema. A name two tables share counts as unknown.
pub(crate) fn find_table(doc: &KnowledgeModel, name: &str) -> Option<usize> {
    let name = unquoted(name);
    let mut found =
        doc.tables.iter().enumerate().filter(|(_, t)| same(&name, &t.name) || same(&name, &format!("{}.{}", t.schema, t.name)));
    match (found.next(), found.next()) {
        (Some((index, _)), None) => Some(index),
        _ => None,
    }
}

pub(crate) fn find_column(table: &TableInfo, name: &str) -> Option<usize> {
    let name = unquoted(name);
    table.columns.iter().position(|c| same(&name, &c.name))
}

pub(crate) fn column_id(table: &TableInfo, column: &ColumnInfo) -> String {
    format!("{}.{}.{}", table.schema, table.name, column.name)
}

/// The new value of a text field; a user's own text is kept.
fn update(current: &mut String, value: &str, origin: &str, report: &mut ImportReport) -> bool {
    let value = value.trim();
    if value.is_empty() || value == current || (origin == "user" && !current.is_empty()) {
        return false;
    }
    if current.is_empty() {
        report.added += 1;
    } else {
        report.updated += 1;
    }
    *current = value.to_string();
    true
}

pub(crate) fn describe_table(table: &mut TableInfo, meaning: &str, usage: &str, report: &mut ImportReport) {
    let described = update(&mut table.meaning, meaning, &table.origin, report);
    let used = update(&mut table.usage, usage, &table.origin, report);
    // A file that only adds to a comment did not write it: the comment still follows the database.
    if (described || used && table.meaning.is_empty()) && table.origin != "user" {
        table.origin = "dictionary".into();
    }
}

pub(crate) fn describe_column(
    column: &mut ColumnInfo,
    meaning: &str,
    values: &[(String, String)],
    report: &mut ImportReport,
) -> Result<(), ImportError> {
    let too_many = || refuse(format!("A column would have more than {MAX_VALUES} values."));
    if values.len() > MAX_VALUES {
        return Err(too_many());
    }
    let described = update(&mut column.meaning, meaning, &column.origin, report);
    let mut changed = described;
    for (code, label) in values {
        match column.values.get(code) {
            Some(old) if old == label || column.origin == "user" => continue,
            Some(_) => report.updated += 1,
            None => report.added += 1,
        }
        column.values.insert(code.clone(), label.clone());
        changed = true;
    }
    if (described || changed && column.meaning.is_empty()) && column.origin != "user" {
        column.origin = "dictionary".into();
    }
    if column.values.len() > MAX_VALUES { Err(too_many()) } else { Ok(()) }
}

pub(crate) fn add_join(doc: &mut KnowledgeModel, join: JoinInfo, report: &mut ImportReport) {
    // Only this function changes the joins while a file is read, so the positions stay right.
    let known = report.joins.get_or_insert_with(|| {
        let mut first = HashMap::new();
        for (at, known) in doc.joins.iter().enumerate() {
            first.entry(pair(known)).or_insert(at);
        }
        first
    });
    let at = *known.entry(pair(&join)).or_insert(doc.joins.len());
    if at == doc.joins.len() {
        doc.joins.push(join);
        report.added += 1;
        return;
    }
    let known = &mut doc.joins[at];
    // A dictionary states the join outright, so it outranks a diagram's guess (PLAN.md D9).
    if join.origin == "dictionary"
        && !known.confirmed
        && !known.excluded
        && matches!(known.origin.as_str(), "diagram" | "inferred")
    {
        *known = join;
        report.updated += 1;
    }
}

/// The id of a "table", "column" reference, or a report that it does not exist.
fn resolve(doc: &KnowledgeModel, table: &str, column: &str, report: &mut ImportReport) -> Option<String> {
    if let Some(t) = find_table(doc, table)
        && let Some(c) = find_column(&doc.tables[t], column)
    {
        return Some(column_id(&doc.tables[t], &doc.tables[t].columns[c]));
    }
    report.unknown.push(format!("{table}.{column}"));
    None
}

/// Joins two "table", "column" references, or reports the one that does not exist.
pub(crate) fn join_named(
    doc: &mut KnowledgeModel,
    from: (&str, &str),
    to: (&str, &str),
    kind: &str,
    origin: &str,
    report: &mut ImportReport,
) {
    let Some(from) = resolve(doc, from.0, from.1, report) else { return };
    let Some(to) = resolve(doc, to.0, to.1, report) else { return };
    add_join(
        doc,
        JoinInfo { from, to, kind: kind.into(), origin: origin.into(), confirmed: true, ..JoinInfo::default() },
        report,
    );
}

pub(crate) fn split_last(reference: &str) -> (&str, &str) {
    reference.rsplit_once('.').unwrap_or((reference, ""))
}

/// Checks the quoting, and writes the text in the plain form the CSV reader takes: no space around a quoted field, no
/// line of spaces only. `None` for a quote that is not closed or has text after it.
fn tidy_csv(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let end_of_line = |c: &char| matches!(c, '\r' | '\n');
    while chars.peek().is_some() {
        // the start of a field
        let mut space = String::new();
        while let Some(c) = chars.next_if(|c| c.is_whitespace() && !end_of_line(c)) {
            space.push(c);
        }
        if chars.next_if_eq(&'"').is_some() {
            out.push('"');
            loop {
                let c = chars.next()?;
                out.push(c);
                if c == '"' {
                    match chars.next_if_eq(&'"') {
                        Some(quote) => out.push(quote),
                        None => break,
                    }
                }
            }
            while chars.next_if(|c| c.is_whitespace() && !end_of_line(c)).is_some() {}
            match chars.next() {
                None => {}
                Some(c) if c == ',' || end_of_line(&c) => out.push(c),
                Some(_) => return None,
            }
        } else {
            let blank = chars.peek().is_none_or(end_of_line) && (out.is_empty() || out.ends_with(['\r', '\n']));
            if !blank {
                out.push_str(&space);
            }
            for c in chars.by_ref() {
                out.push(c);
                if c == ',' || end_of_line(&c) {
                    break;
                }
            }
        }
    }
    Some(out)
}

fn csv(doc: &mut KnowledgeModel, text: &str, report: &mut ImportReport) -> Result<(), ImportError> {
    let tidy = tidy_csv(text).ok_or_else(unreadable)?;
    let mut records = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(tidy.as_bytes()).into_records();
    let header: Vec<String> = match records.next() {
        Some(record) => record.map_err(|_| unreadable())?.iter().map(|h| h.trim().to_lowercase()).collect(),
        None => Vec::new(),
    };
    if !header.iter().any(|h| h == "table") {
        return Err(refuse("The CSV needs the header: table,column,meaning,joins_to,values"));
    }
    let at = |name: &str| header.iter().position(|h| h == name);
    let columns = ["table", "column", "meaning", "joins_to", "values"].map(at);
    for record in records {
        let record = record.map_err(|_| unreadable())?;
        let [table, column, meaning, joins_to, values] =
            columns.map(|i| i.and_then(|i| record.get(i)).unwrap_or_default().trim());

        let Some(t) = find_table(doc, table) else {
            report.unknown.push(table.to_string());
            continue;
        };
        if column.is_empty() {
            describe_table(&mut doc.tables[t], meaning, "", report);
            continue;
        }
        let Some(c) = find_column(&doc.tables[t], column) else {
            report.unknown.push(format!("{table}.{column}"));
            continue;
        };
        let values: Vec<(String, String)> = values
            .split(';')
            .filter_map(|v| v.split_once('='))
            .map(|(code, label)| (code.trim().to_string(), label.trim().to_string()))
            .collect();
        describe_column(&mut doc.tables[t].columns[c], meaning, &values, report)?;
        if !joins_to.is_empty() {
            let (to_table, to_column) = split_last(joins_to);
            if let Some(to) = resolve(doc, to_table, to_column, report) {
                let from = column_id(&doc.tables[t], &doc.tables[t].columns[c]);
                let join = JoinInfo {
                    from,
                    to,
                    kind: "many-to-one".into(),
                    origin: "dictionary".into(),
                    confirmed: true,
                    ..JoinInfo::default()
                };
                add_join(doc, join, report);
            }
        }
    }
    Ok(())
}

fn too_deep(text: &str) -> bool {
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for byte in text.bytes() {
        if quoted {
            (quoted, escaped) = (escaped || byte != b'"', !escaped && byte == b'\\');
            continue;
        }
        match byte {
            b'"' => quoted = true,
            b'[' | b'{' => depth += 1,
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth > MAX_JSON_DEPTH {
            return true;
        }
    }
    false
}

/// A JSON object read as the reference read it: keys in any letter case, the last one winning, and a value of the
/// wrong type refusing the file.
struct Object<'a>(&'a Map<String, Value>);

impl<'a> Object<'a> {
    fn new(value: &'a Value) -> Result<Self, ImportError> {
        value.as_object().map(Self).ok_or_else(unreadable)
    }

    fn get(&self, key: &str) -> Option<&'a Value> {
        self.0.iter().filter(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v).next_back()
    }

    /// A text that must be there if the key is.
    fn text(&self, key: &str) -> Result<&'a str, ImportError> {
        self.get(key).map_or(Ok(""), |v| v.as_str().ok_or_else(unreadable))
    }

    /// A text that may be `null`.
    fn optional(&self, key: &str) -> Result<&'a str, ImportError> {
        match self.get(key) {
            None | Some(Value::Null) => Ok(""),
            Some(v) => v.as_str().ok_or_else(unreadable),
        }
    }

    fn flag(&self, key: &str) -> Result<(), ImportError> {
        self.get(key).map_or(Ok(()), |v| v.as_bool().map(drop).ok_or_else(unreadable))
    }

    fn list<T>(&self, key: &str, read: impl Fn(Object<'a>) -> Result<T, ImportError>) -> Result<Vec<T>, ImportError> {
        let Some(value) = self.get(key) else { return Ok(Vec::new()) };
        value.as_array().ok_or_else(unreadable)?.iter().map(|item| read(Object::new(item)?)).collect()
    }
}

/// An uploaded view. Its `confirmed`, `checked`, `origin` and column types are not read: only the view route may say
/// that a view was checked.
fn read_view(view: Object) -> Result<ViewInfo, ImportError> {
    let notes = match view.get("notes") {
        None => Vec::new(),
        Some(value) => value
            .as_array()
            .ok_or_else(unreadable)?
            .iter()
            .map(|note| note.as_str().map(String::from).ok_or_else(unreadable))
            .collect::<Result<_, _>>()?,
    };
    let columns = view.list("columns", |c| {
        Ok(ViewColumn { name: c.text("name")?.into(), meaning: c.optional("meaning")?.into(), ..Default::default() })
    })?;
    Ok(ViewInfo {
        name: view.text("name")?.into(),
        meaning: view.optional("meaning")?.into(),
        sql: view.text("sql")?.into(),
        columns,
        notes,
        origin: "dictionary".into(),
        ..Default::default()
    })
}

/// Stores an uploaded view, or says why not. A view a person wrote or confirmed stays as it is.
fn add_view(doc: &mut KnowledgeModel, view: ViewInfo, listed: &mut HashSet<String>, report: &mut ImportReport) {
    let at = doc.views.iter().position(|v| v.name == view.name);
    let problem = if !listed.insert(view.name.clone()) {
        Some("The file lists this view twice.".into())
    } else if at.is_some_and(|at| doc.views[at].confirmed || doc.views[at].origin == "user") {
        Some("The stored view was written or confirmed here and is kept.".into())
    } else if at.is_none() && doc.views.len() >= MAX_STORED_VIEWS {
        Some(format!("At most {MAX_STORED_VIEWS} views are stored."))
    } else if view.columns.len() > MAX_COLUMNS {
        Some(format!("A view has at most {MAX_COLUMNS} columns."))
    } else {
        views::definition_problem(doc, &view)
    };
    if let Some(problem) = problem {
        report.skipped.push(format!("view {}: {problem}", views::shown(&view.name)));
        return;
    }
    match at {
        None => {
            doc.views.push(view);
            report.added += 1;
        }
        Some(at) if doc.views[at] != view => {
            doc.views[at] = view;
            report.updated += 1;
        }
        Some(_) => {}
    }
}

struct ColumnEntry {
    name: String,
    meaning: String,
    values: Vec<(String, String)>,
}

fn read_column(column: Object) -> Result<ColumnEntry, ImportError> {
    column.optional("type")?;
    column.optional("origin")?;
    column.flag("pk")?;
    column.flag("excluded")?;
    let values = match column.get("values") {
        None => Vec::new(),
        Some(value) => value
            .as_object()
            .ok_or_else(unreadable)?
            .iter()
            .map(|(code, label)| match label {
                Value::Null => Ok((code.clone(), String::new())),
                label => Ok((code.clone(), label.as_str().ok_or_else(unreadable)?.to_string())),
            })
            .collect::<Result<_, ImportError>>()?,
    };
    Ok(ColumnEntry { name: column.text("name")?.into(), meaning: column.optional("meaning")?.into(), values })
}

fn json(doc: &mut KnowledgeModel, text: &str, report: &mut ImportReport) -> Result<(), ImportError> {
    if too_deep(text) {
        return Err(unreadable());
    }
    let value: Value = serde_json::from_str(text).map_err(|_| unreadable())?;
    let root = Object::new(&value)?;
    root.optional("dialect")?;
    // Everything is read before anything is applied.
    let description = root.text("description")?;
    let tables = root.list("tables", |t| {
        t.optional("origin")?;
        t.flag("excluded")?;
        let columns = t.list("columns", read_column)?;
        Ok((t.text("schema")?, t.text("name")?, t.optional("meaning")?, t.optional("usage")?, columns))
    })?;
    let joins = root.list("joins", |j| {
        j.optional("origin")?;
        j.flag("confirmed")?;
        let kind = j.optional("kind")?;
        Ok((j.text("from")?, j.text("to")?, if j.get("kind").is_none() { "many-to-one" } else { kind }))
    })?;
    let glossary = root.list("glossary", |g| {
        g.optional("origin")?;
        Ok((g.text("term")?, g.optional("meaning")?))
    })?;
    let views = root.list("views", read_view)?;

    if !description.is_empty() {
        describe(doc, description, report)?;
    }
    for (schema, table, meaning, usage, columns) in tables {
        let name = if schema.is_empty() { table.to_string() } else { format!("{schema}.{table}") };
        let Some(t) = find_table(doc, &name) else {
            report.unknown.push(name);
            continue;
        };
        describe_table(&mut doc.tables[t], meaning, usage, report);
        for ColumnEntry { name: column, meaning, values } in columns {
            match find_column(&doc.tables[t], &column) {
                Some(c) => describe_column(&mut doc.tables[t].columns[c], &meaning, &values, report)?,
                None => report.unknown.push(format!("{name}.{column}")),
            }
        }
    }
    for (from, to, kind) in joins {
        join_named(doc, split_last(from), split_last(to), kind, "dictionary", report);
    }
    let mut words: HashSet<String> = doc.glossary.iter().map(|g| folded(&g.term)).collect();
    for (term, meaning) in glossary {
        if term.is_empty() || !words.insert(folded(term)) {
            continue;
        }
        let origin = "dictionary".into();
        doc.glossary.push(GlossaryTerm { term: term.into(), meaning: meaning.into(), origin, ..GlossaryTerm::default() });
        report.added += 1;
    }
    let mut listed = HashSet::new();
    for view in views {
        add_view(doc, view, &mut listed, report);
    }
    Ok(())
}
