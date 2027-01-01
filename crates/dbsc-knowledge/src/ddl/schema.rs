//! A schema file with no database behind it, read into the shape a live schema read gives (ADR 0006, section 2).
//! Only the words of `CREATE TABLE`, `ALTER TABLE` and `COMMENT ON` are read, one after another: no statement is
//! parsed into a tree or run, so the time grows with the size of the file and no faster.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use dbsc_core::{ColumnInfo, DbKind, JoinInfo, KnowledgeModel, TableInfo};
use serde::Serialize;
use sqlparser::dialect::{Dialect, MsSqlDialect, PostgreSqlDialect};
use sqlparser::tokenizer::{Token, TokenWithSpan};

use super::{Chunk, MAX_STATEMENTS, statements};
use crate::ImportError;
use crate::import::{MAX_SQL_BYTES, named_file, refuse};
use crate::schema_prompt::breaks_line;

const MAX_TABLES: usize = 2_000;
/// Over all tables; also the most joins.
const MAX_COLUMNS: usize = 40_000;
/// PostgreSQL allows 32 and SQL Server 16.
const MAX_KEY_COLUMNS: usize = 32;
/// Longer than any database allows. A name is repeated in the model and the report.
const MAX_NAME: usize = 128;
/// Lines of one list in the report.
const MAX_REPORTED: usize = 1_000;

/// What was read from a schema file and what was not.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaReport {
    pub tables: usize,
    pub columns: usize,
    pub joins: usize,
    /// Tables and columns that are not in the model, each as "schema.table: why" or "schema.table.column: why".
    pub left_out: Vec<String>,
    /// The start of each statement that could not be read.
    pub skipped: Vec<String>,
    /// Keys and comments for a table or column the file does not give.
    pub unknown: Vec<String>,
    /// How many statements say nothing about tables, columns or keys (data, rights, settings, indexes, views).
    pub ignored: usize,
}

/// Builds the tables, columns, keys and comments of a schema file written for `kind`, in UTF-8 or (as SQL Server
/// tools save it) UTF-16 with its byte order mark. Nothing is run. A file without one readable table is an error.
pub fn read_schema(content: &[u8], kind: DbKind) -> Result<(KnowledgeModel, SchemaReport), ImportError> {
    read(content, kind, &[])
}

/// The tables of the stored schema with those of one more file on top.
#[derive(Debug, Clone)]
pub struct Added {
    /// Every table: those of the file, new or in place of the stored one of that name, and all other stored ones.
    pub model: KnowledgeModel,
    /// What the file gave.
    pub report: SchemaReport,
    /// Tables of the file that were stored already.
    pub updated: usize,
    /// Stored tables the file says nothing about.
    pub kept: usize,
}

/// Reads a file as `read_schema` does and adds its tables to `stored`, a schema of the same database type. A key of
/// the file may point to a stored table. The limits of the reader hold for the sum. `file_name` is named on the
/// comments and keys of the file alone.
pub fn add_schema(content: &[u8], kind: DbKind, stored: &KnowledgeModel, file_name: &str) -> Result<Added, ImportError> {
    let (mut file, report) = read(content, kind, &stored.tables)?;
    named_file(&mut file, file_name);
    let same = |name: &str| if kind == DbKind::Postgres { name.to_string() } else { name.to_lowercase() };
    let id = |t: &TableInfo| (same(&t.schema), same(&t.name));
    let mut before: HashMap<Id, &TableInfo> = stored.tables.iter().map(|t| (id(t), t)).collect();

    // A name the database takes as the same stays as stored, so that what is written about it is found again.
    let mut renamed = HashMap::new();
    let mut updated = 0;
    for table in &mut file.tables {
        let Some(was) = before.remove(&id(table)) else { continue };
        updated += 1;
        let written = format!("{}.{}", table.schema, table.name);
        (table.schema, table.name) = (was.schema.clone(), was.name.clone());
        for column in &mut table.columns {
            let from = format!("{written}.{}", column.name);
            if let Some(known) = was.columns.iter().find(|c| same(&c.name) == same(&column.name)) {
                column.name = known.name.clone();
            }
            renamed.insert(from, format!("{}.{}.{}", table.schema, table.name, column.name));
        }
    }
    for join in &mut file.joins {
        for end in [&mut join.from, &mut join.to] {
            if let Some(name) = renamed.get(end.as_str()) {
                end.clone_from(name);
            }
        }
    }

    let kept = before.len();
    let in_file: HashSet<String> = file.tables.iter().map(|t| format!("{}.{}.", t.schema, t.name)).collect();
    // The keys of a table in the file are those of the file.
    let replaced = |column: &str| column.rfind('.').is_some_and(|at| in_file.contains(&column[..=at]));
    let old_joins = stored.joins.iter().filter(|j| !replaced(&j.from)).cloned();
    let mut joins: Vec<JoinInfo> = old_joins.chain(file.joins).collect();
    let mut tables: Vec<TableInfo> =
        stored.tables.iter().filter(|t| before.contains_key(&id(t))).cloned().chain(file.tables).collect();
    tables.sort_by_cached_key(|t| id(t));

    let columns: HashSet<String> =
        tables.iter().flat_map(|t| t.columns.iter().map(move |c| format!("{}.{}.{}", t.schema, t.name, c.name))).collect();
    joins.retain(|j| columns.contains(&j.from) && columns.contains(&j.to));
    joins.sort_by(|a, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));
    for (count, most, what) in
        [(tables.len(), MAX_TABLES, "tables"), (columns.len(), MAX_COLUMNS, "columns"), (joins.len(), MAX_COLUMNS, "joins")]
    {
        if count > most {
            return Err(refuse(format!("With this file there would be more than {most} {what}.")));
        }
    }
    let model = KnowledgeModel { dialect: kind.id().into(), tables, joins, ..KnowledgeModel::default() };
    Ok(Added { model, report, updated, kept })
}

fn read(content: &[u8], kind: DbKind, stored: &[TableInfo]) -> Result<(KnowledgeModel, SchemaReport), ImportError> {
    if content.len() > MAX_SQL_BYTES {
        return Err(refuse("The SQL file is larger than 2 MB."));
    }
    let text = decoded(content)?.replace("\r\n", "\n");
    let (text, dialect): (String, &dyn Dialect) = match kind {
        DbKind::Postgres => (without_psql_lines(&text), &PostgreSqlDialect {}),
        DbKind::SqlServer => (text, &MsSqlDialect {}),
    };
    let chunks = statements(&text, kind, dialect)?;
    if chunks.len() > MAX_STATEMENTS {
        return Err(refuse(format!("The SQL file has more than {MAX_STATEMENTS} statements.")));
    }
    let mut reader = Reader::new(kind);
    reader.stored = stored.iter().map(|t| ((reader.same(&t.schema), reader.same(&t.name)), t)).collect();
    let (tables, alters, comments) = reader.sort_out(chunks);
    for statement in tables {
        reader.create_table(statement)?;
    }
    for statement in alters {
        reader.alter_table(statement)?;
    }
    reader.apply_keys()?;
    for statement in comments {
        reader.comment(statement);
    }
    reader.finish()
}

fn decoded(content: &[u8]) -> Result<Cow<'_, str>, ImportError> {
    let unreadable = || refuse("The file is not text. Save it as UTF-8 and upload it again.");
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let (pairs, odd) = rest.as_chunks::<2>();
        let text = String::from_utf16(&pairs.iter().map(|pair| unit(*pair)).collect::<Vec<_>>());
        match text {
            Ok(text) if odd.is_empty() => Ok(Cow::Owned(text)),
            _ => Err(unreadable()),
        }
    };
    match content {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => {
            std::str::from_utf8(content).map(|text| Cow::Borrowed(text.trim_start_matches('\u{feff}'))).map_err(|_| unreadable())
        }
    }
}

/// Lines that start with `\` are commands of `psql`, and the lines after `COPY ... FROM stdin` are rows.
fn without_psql_lines(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rows = false;
    for line in text.split_inclusive('\n') {
        if rows {
            rows = line.trim_end() != "\\.";
        } else if !line.trim_start().starts_with('\\') {
            let end = line.trim_end().to_ascii_uppercase();
            rows = end.starts_with("COPY ") && end.ends_with("FROM STDIN;");
            // The tokenizer reads past the `;` of such a statement, so only the word stays, to be counted.
            kept.push_str(if rows { "COPY;\n" } else { line });
            continue;
        }
        // The line stays empty, so that the lines keep their numbers.
        kept.push('\n');
    }
    kept
}

/// One statement without spaces and comments, and how it began.
struct Statement {
    label: String,
    tokens: Vec<Token>,
}

fn label(tokens: &[TokenWithSpan]) -> String {
    let mut line = String::new();
    for token in tokens {
        match token.token {
            Token::Whitespace(_) if line.is_empty() || line.ends_with(' ') => {}
            Token::Whitespace(_) => line.push(' '),
            ref other => drop(write!(line, "{other}")),
        }
        if line.len() > 240 {
            break;
        }
    }
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(60) {
        Some((at, _)) => format!("{}...", &line[..at]),
        None => line,
    }
}

/// A name as written, and whether it was quoted.
struct Name {
    value: String,
    quoted: bool,
}

/// A place in the words of one statement.
#[derive(Clone, Copy)]
struct Words<'a> {
    tokens: &'a [Token],
    at: usize,
}

impl<'a> Words<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, at: 0 }
    }

    fn done(&self) -> bool {
        self.at >= self.tokens.len()
    }

    fn token(&self) -> Option<&'a Token> {
        self.tokens.get(self.at)
    }

    /// The word `ahead` places from here in capitals; empty for a quoted word or a sign.
    fn word(&self, ahead: usize) -> String {
        match self.tokens.get(self.at + ahead) {
            Some(Token::Word(w)) if w.quote_style.is_none() && w.value.len() <= MAX_NAME => w.value.to_ascii_uppercase(),
            _ => String::new(),
        }
    }

    /// Moves past `words` when they stand here.
    fn eat(&mut self, words: &[&str]) -> bool {
        let here = words.iter().enumerate().all(|(ahead, word)| self.word(ahead) == *word);
        if here {
            self.at += words.len();
        }
        here
    }

    fn one_of(&mut self, words: &[&str]) -> bool {
        words.iter().any(|word| self.eat(&[word]))
    }

    /// Moves to just after the next `word`.
    fn past(&mut self, word: &str) {
        while !self.done() && !self.eat(&[word]) {
            self.at += 1;
        }
    }

    fn sign(&mut self, sign: &Token) -> bool {
        let here = self.token() == Some(sign);
        self.at += usize::from(here);
        here
    }

    fn part(&mut self) -> Option<Name> {
        match self.token() {
            Some(Token::Word(w)) if w.value.chars().count() <= MAX_NAME => {
                self.at += 1;
                Some(Name { value: w.value.clone(), quoted: w.quote_style.is_some() })
            }
            _ => None,
        }
    }

    /// `a`, `a.b`, `a.b.c`. SQL Server also writes `database..table`.
    fn name(&mut self) -> Option<Vec<Name>> {
        let mut parts = vec![self.part()?];
        while self.sign(&Token::Period) {
            if parts.len() == 4 {
                return None;
            }
            if self.token() == Some(&Token::Period) {
                parts.push(Name { value: String::new(), quoted: false });
            } else {
                parts.push(self.part()?);
            }
        }
        Some(parts)
    }

    /// What stands inside the round brackets that open here; moves past them. `None` when they do not close.
    fn brackets(&mut self) -> Option<&'a [Token]> {
        if self.token() != Some(&Token::LParen) {
            return None;
        }
        let from = self.at + 1;
        let mut depth = 0usize;
        while let Some(token) = self.token() {
            self.at += 1;
            match token {
                Token::LParen => depth += 1,
                Token::RParen => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return Some(&self.tokens[from..self.at - 1]);
            }
        }
        None
    }

    /// One step: a bracketed group counts as one.
    fn skip(&mut self) {
        if self.brackets().is_none() && !self.done() {
            self.at += 1;
        }
    }
}

/// The parts of a list, cut at the commas outside all brackets.
fn items(tokens: &[Token]) -> Vec<&[Token]> {
    let mut items = Vec::new();
    let (mut from, mut depth) = (0, 0i64);
    for (at, token) in tokens.iter().enumerate() {
        match token {
            Token::LParen | Token::LBracket => depth += 1,
            Token::RParen | Token::RBracket => depth -= 1,
            Token::Comma if depth == 0 => {
                items.push(&tokens[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }
    items.push(&tokens[from..]);
    items.retain(|item| !item.is_empty());
    items
}

struct Table {
    schema: String,
    name: String,
    meaning: String,
    columns: Vec<ColumnInfo>,
    /// Where each column is, by its name as the database compares it.
    at: HashMap<String, usize>,
    /// The key columns in the order of the key, which a reference without a column list follows.
    key: Vec<usize>,
}

/// A table's place: its schema and name as the database compares them.
type Id = (String, String);

struct ForeignKey {
    columns: Vec<String>,
    target: Vec<Name>,
    referred: Vec<String>,
}

enum Key {
    Primary(Vec<String>),
    Foreign(ForeignKey),
    /// More columns than any database allows.
    TooWide,
}

/// What one item of a column list says.
#[derive(Default)]
struct Item {
    column: Option<(String, String)>,
    keys: Vec<Key>,
}

const BAD_NAME: &str = "its name holds a line break or a control character";

/// Why a column list was not taken.
const NOT_WHOLE: &str = "its column list could not be read in full";

struct Reader<'s> {
    kind: DbKind,
    /// Tables the workspace has already, which a key of the file may point to.
    stored: HashMap<Id, &'s TableInfo>,
    /// Keys to a stored table that is not in the file: table and column of the file, then the stored column.
    outside: HashSet<(usize, usize, String)>,
    tables: Vec<Option<Table>>,
    at: HashMap<Id, usize>,
    /// Tables of the file that are not in the model on purpose, so nothing more is said about their keys.
    gone: HashSet<Id>,
    /// The schema of each type the file declares (PostgreSQL).
    types: HashMap<String, String>,
    columns: usize,
    keys: Vec<(Id, Key)>,
    joins: HashSet<(usize, usize, usize, usize)>,
    report: SchemaReport,
}

impl<'s> Reader<'s> {
    fn new(kind: DbKind) -> Self {
        Self {
            kind,
            stored: HashMap::new(),
            outside: HashSet::new(),
            tables: Vec::new(),
            at: HashMap::new(),
            gone: HashSet::new(),
            types: HashMap::new(),
            columns: 0,
            keys: Vec::new(),
            joins: HashSet::new(),
            report: SchemaReport::default(),
        }
    }

    fn postgres(&self) -> bool {
        self.kind == DbKind::Postgres
    }

    /// The name as the database stores it: PostgreSQL folds an unquoted name to lower case.
    fn stored(&self, name: &Name) -> String {
        if self.postgres() && !name.quoted { name.value.to_ascii_lowercase() } else { name.value.clone() }
    }

    /// The stored name as the database compares it; SQL Server does not look at case.
    fn same(&self, stored: &str) -> String {
        if self.postgres() { stored.to_string() } else { stored.to_lowercase() }
    }

    /// Schema and table of a written name, with the default schema of the guard. Of three parts the last two count.
    fn table_name(&self, parts: &[Name]) -> (String, String) {
        let default = if self.postgres() { "public" } else { "dbo" };
        let (table, before) = parts.split_last().expect("a name has a part");
        let schema = before.last().map(|s| self.stored(s)).filter(|s| !s.is_empty());
        (schema.unwrap_or_else(|| default.to_string()), self.stored(table))
    }

    fn id(&self, parts: &[Name]) -> Id {
        let (schema, table) = self.table_name(parts);
        (self.same(&schema), self.same(&table))
    }

    fn shown(&self, parts: &[Name]) -> String {
        let (schema, table) = self.table_name(parts);
        format!("{schema}.{table}")
    }

    /// Sorts the statements into tables, changes and comments, and counts those that say nothing about them.
    fn sort_out(&mut self, chunks: Vec<Chunk>) -> (Vec<Statement>, Vec<Statement>, Vec<Statement>) {
        let (mut tables, mut alters, mut comments) = (Vec::new(), Vec::new(), Vec::new());
        // The batch of a SQL Server procedure: a `CREATE TABLE` in it is code, not schema.
        let mut body = None;
        for chunk in chunks {
            let label = label(&chunk.tokens);
            let tokens: Vec<Token> =
                chunk.tokens.into_iter().map(|t| t.token).filter(|t| !matches!(t, Token::Whitespace(_))).collect();
            if tokens.is_empty() {
                continue;
            }
            if body == Some(chunk.batch) {
                self.report.ignored += 1;
                continue;
            }
            let mut words = Words::new(&tokens);
            let mut code = || {
                if self.kind == DbKind::SqlServer {
                    body = Some(chunk.batch);
                }
            };
            let list = match words.word(0).as_str() {
                "CREATE" => {
                    words.at += 1;
                    words.eat(&["OR", "REPLACE"]);
                    words.eat(&["OR", "ALTER"]);
                    words.one_of(&["GLOBAL", "LOCAL"]);
                    let temporary = words.one_of(&["TEMP", "TEMPORARY"]);
                    words.one_of(&["UNLOGGED", "FOREIGN"]);
                    if words.eat(&["TABLE"]) {
                        (!temporary).then_some(&mut tables)
                    } else {
                        if matches!(words.word(0).as_str(), "PROCEDURE" | "PROC" | "FUNCTION" | "TRIGGER") {
                            code();
                        }
                        if words.one_of(&["TYPE", "DOMAIN"]) {
                            self.declare(words);
                        } else if !other_object(words) {
                            self.report.skipped.push(label);
                            continue;
                        }
                        None
                    }
                }
                "ALTER" => {
                    if matches!(words.word(1).as_str(), "PROCEDURE" | "PROC" | "FUNCTION" | "TRIGGER") {
                        code();
                    }
                    (words.word(1) == "TABLE" || (words.word(1) == "FOREIGN" && words.word(2) == "TABLE")).then_some(&mut alters)
                }
                "COMMENT" => {
                    let table = matches!(words.word(2).as_str(), "TABLE" | "COLUMN")
                        || (words.word(2) == "FOREIGN" && words.word(3) == "TABLE");
                    table.then_some(&mut comments)
                }
                first if IGNORED.contains(&first) => None,
                _ => {
                    self.report.skipped.push(label);
                    continue;
                }
            };
            match list {
                Some(list) => list.push(Statement { label, tokens }),
                None => self.report.ignored += 1,
            }
        }
        (tables, alters, comments)
    }

    /// `CREATE TYPE name` or `CREATE DOMAIN name`, after those words.
    fn declare(&mut self, mut words: Words) {
        if let Some(parts) = words.name() {
            let (schema, name) = self.table_name(&parts);
            self.types.insert(name, schema);
        }
    }

    fn create_table(&mut self, statement: Statement) -> Result<(), ImportError> {
        let mut words = Words::new(&statement.tokens);
        words.past("TABLE");
        words.eat(&["IF", "NOT", "EXISTS"]);
        let Some(parts) = words.name() else {
            self.report.skipped.push(statement.label);
            return Ok(());
        };
        let (schema, name) = self.table_name(&parts);
        // `#name` is a temporary table of SQL Server; a live read does not list the system schemas.
        let lower = schema.to_ascii_lowercase();
        if name.starts_with(['#', '@']) || lower.starts_with("pg_") || lower == "information_schema" || lower == "sys" {
            self.report.ignored += 1;
            return Ok(());
        }
        let why = match words.word(0).as_str() {
            "PARTITION" => Some("a partition of another table"),
            "OF" => Some("its columns are those of a type"),
            "AS" => Some("its columns come from a query"),
            _ => None,
        };
        let why = why.or_else(|| (schema.contains(breaks_line) || name.contains(breaks_line)).then_some(BAD_NAME));
        if let Some(why) = why {
            self.leave_out(&parts, why);
            return Ok(());
        }
        let Some(list) = words.brackets() else {
            self.report.skipped.push(statement.label);
            return Ok(());
        };
        while !words.done() {
            if words.word(0) == "INHERITS" {
                self.leave_out(&parts, "it takes columns from another table");
                return Ok(());
            }
            words.skip();
        }

        let id = self.id(&parts);
        if self.at.contains_key(&id) {
            self.report.left_out.push(format!("{schema}.{name}: written twice; the first one is used"));
            return Ok(());
        }
        let mut table = Table { schema, name, meaning: String::new(), columns: Vec::new(), at: HashMap::new(), key: Vec::new() };
        let mut keys = Vec::new();
        let mut why = None;
        for item in items(list) {
            match self.item(item) {
                Ok(item) => {
                    if let Some((name, type_name)) = item.column
                        && !self.add_column(&mut table, name, type_name)?
                    {
                        why = Some("a column is written twice");
                    }
                    keys.extend(item.keys);
                }
                Err(problem) => why = Some(problem),
            }
            if why.is_some() {
                break;
            }
        }
        if why.is_none() && table.columns.is_empty() {
            why = Some("it has no columns");
        }
        if let Some(why) = why {
            self.columns -= table.columns.len();
            self.leave_out(&parts, why);
            return Ok(());
        }
        if self.tables.len() >= MAX_TABLES {
            return Err(refuse(format!("The SQL file has more than {MAX_TABLES} tables.")));
        }
        self.keys.extend(keys.into_iter().map(|key| (id.clone(), key)));
        self.at.insert(id, self.tables.len());
        self.tables.push(Some(table));
        Ok(())
    }

    fn leave_out(&mut self, parts: &[Name], why: &str) {
        self.gone.insert(self.id(parts));
        self.report.left_out.push(format!("{}: {why}", self.shown(parts)));
    }

    /// `false` when the table already has the name.
    fn add_column(&mut self, table: &mut Table, name: String, type_name: String) -> Result<bool, ImportError> {
        // The guard refuses such a name, and it could start a line of a prompt.
        if name.contains(breaks_line) {
            self.report.left_out.push(format!("{}.{}.{name}: {BAD_NAME}", table.schema, table.name));
            return Ok(true);
        }
        let same = self.same(&name);
        if table.at.contains_key(&same) {
            return Ok(false);
        }
        self.columns += 1;
        if self.columns > MAX_COLUMNS {
            return Err(refuse(format!("The SQL file has more than {MAX_COLUMNS} columns.")));
        }
        table.at.insert(same, table.columns.len());
        table.columns.push(ColumnInfo { name, type_name, ..ColumnInfo::default() });
        Ok(true)
    }

    /// One item of a column list, or of what `ALTER TABLE ... ADD` adds.
    fn item(&self, tokens: &[Token]) -> Result<Item, &'static str> {
        let mut words = Words::new(tokens);
        let mut item = Item::default();
        let named = words.eat(&["CONSTRAINT"]);
        if named {
            words.part().ok_or(NOT_WHOLE)?;
        }
        if words.eat(&["PRIMARY", "KEY"]) {
            words.one_of(&["CLUSTERED", "NONCLUSTERED"]);
            let columns = self.names(&mut words).ok_or(NOT_WHOLE)?;
            item.keys.push(if columns.len() > MAX_KEY_COLUMNS { Key::TooWide } else { Key::Primary(columns) });
            return Ok(item);
        }
        if words.eat(&["FOREIGN", "KEY"]) {
            if words.token() != Some(&Token::LParen) {
                words.part();
            }
            let columns = self.names(&mut words).ok_or(NOT_WHOLE)?;
            if !words.eat(&["REFERENCES"]) {
                return Err(NOT_WHOLE);
            }
            item.keys.push(self.reference(&mut words, columns).ok_or(NOT_WHOLE)?);
            return Ok(item);
        }
        let other = matches!(words.word(0).as_str(), "UNIQUE" | "CHECK" | "EXCLUDE" | "DEFAULT")
            || (words.word(0) == "PERIOD" && words.word(1) == "FOR")
            || (!self.postgres() && words.word(0) == "INDEX");
        if other || named {
            return Ok(item);
        }
        if words.word(0) == "LIKE" {
            return Err("it copies the columns of another table");
        }

        let name = words.part().ok_or(NOT_WHOLE)?;
        let name = self.stored(&name);
        if words.word(0) == "AS" {
            return Err("a computed column has no written type");
        }
        let type_name = self.type_name(&mut words).ok_or("a column has no type that can be read")?;
        // Of what follows the type only the keys count.
        while !words.done() {
            if words.eat(&["PRIMARY", "KEY"]) {
                item.keys.push(Key::Primary(vec![name.clone()]));
            } else if words.eat(&["REFERENCES"]) {
                item.keys.push(self.reference(&mut words, vec![name.clone()]).ok_or(NOT_WHOLE)?);
            } else {
                words.skip();
            }
        }
        item.column = Some((name, type_name));
        Ok(item)
    }

    /// The column names of `(a, b ASC)`.
    fn names(&self, words: &mut Words) -> Option<Vec<String>> {
        items(words.brackets()?).into_iter().map(|item| Words::new(item).part().map(|n| self.stored(&n))).collect()
    }

    /// `target [(columns)]`, after `REFERENCES`.
    fn reference(&self, words: &mut Words, columns: Vec<String>) -> Option<Key> {
        let target = words.name()?;
        let referred = if words.token() == Some(&Token::LParen) { self.names(words)? } else { Vec::new() };
        if columns.len() > MAX_KEY_COLUMNS || referred.len() > MAX_KEY_COLUMNS {
            return Some(Key::TooWide);
        }
        Some(Key::Foreign(ForeignKey { columns, target, referred }))
    }

    /// The type that stands here, written as the live read writes it.
    fn type_name(&self, words: &mut Words) -> Option<String> {
        let parts = words.name()?;
        if self.postgres() { self.postgres_type(words, &parts) } else { sqlserver_type(words, &parts) }
    }

    /// As `format_type` writes it when only `pg_catalog` is on the search path.
    fn postgres_type(&self, words: &mut Words, parts: &[Name]) -> Option<String> {
        let (last, before) = parts.split_last()?;
        let mut base = self.stored(last);
        let qualifier = before.last().map(|s| self.stored(s)).filter(|s| s != "pg_catalog");
        // A name of the language, which may be several words; a quoted or qualified name is a single word.
        let plain = before.is_empty() && !last.quoted;
        if plain {
            if base == "national" && words.one_of(&["CHARACTER", "CHAR"]) {
                base = "character".into();
            }
            if base == "double" && words.eat(&["PRECISION"]) {
                base = "double precision".into();
            }
            if matches!(base.as_str(), "character" | "char" | "nchar" | "bit") && words.eat(&["VARYING"]) {
                base = if base == "bit" { "varbit".into() } else { "varchar".into() };
            }
        }
        let mut fields = String::new();
        if base == "interval" {
            while matches!(words.word(0).as_str(), "YEAR" | "MONTH" | "DAY" | "HOUR" | "MINUTE" | "SECOND" | "TO") {
                fields.push(' ');
                fields.push_str(&words.word(0).to_ascii_lowercase());
                words.at += 1;
            }
        }
        let size = size(words)?;
        let mut zone = matches!(base.as_str(), "timestamptz" | "timetz");
        if plain && matches!(base.as_str(), "timestamp" | "time") {
            if words.eat(&["WITH", "TIME", "ZONE"]) {
                zone = true;
            } else {
                words.eat(&["WITHOUT", "TIME", "ZONE"]);
            }
        }
        // One `[]` for any number of dimensions.
        let mut array = words.eat(&["ARRAY"]);
        while words.sign(&Token::LBracket) {
            array = true;
            while !words.done() && !words.sign(&Token::RBracket) {
                words.at += 1;
            }
        }

        let sized = |name: &str, size: Option<String>| match size {
            Some(size) => format!("{name}({size})"),
            None => name.to_string(),
        };
        let mut written = match (qualifier.is_none(), base.as_str()) {
            (true, "int" | "integer" | "int4" | "serial" | "serial4") => "integer".into(),
            (true, "bigint" | "int8" | "bigserial" | "serial8") => "bigint".into(),
            (true, "smallint" | "int2" | "smallserial" | "serial2") => "smallint".into(),
            (true, "decimal" | "dec" | "numeric") => {
                sized("numeric", size.map(|s| if s.contains(',') { s } else { format!("{s},0") }))
            }
            (true, "real" | "float4") => "real".into(),
            (true, "float8" | "double precision") => "double precision".into(),
            (true, "float") => if narrow_float(size) { "real" } else { "double precision" }.into(),
            (true, "bool" | "boolean") => "boolean".into(),
            (true, "varchar") => sized("character varying", size),
            // The one-byte type of the catalog, which only the quotes tell from `char`.
            (true, "char") if last.quoted => "\"char\"".into(),
            (true, "char" | "character" | "nchar") => sized("character", size.or_else(|| Some("1".into()))),
            (true, "bpchar") if size.is_some() => sized("character", size),
            (true, "timestamp" | "timestamptz" | "time" | "timetz") => {
                let with = if zone { "with" } else { "without" };
                format!("{} {with} time zone", sized(base.trim_end_matches("tz"), size))
            }
            (true, "interval") => sized(&format!("interval{fields}"), size),
            (true, "bit") => sized("bit", size.or_else(|| Some("1".into()))),
            (true, "varbit") => sized("bit varying", size),
            _ => {
                // A type the file declares has its schema in a live read.
                let schema = qualifier.or_else(|| self.types.get(&base).cloned());
                let name = match schema {
                    Some(schema) => format!("{}.{}", quoted_if_needed(&schema), quoted_if_needed(&base)),
                    None => quoted_if_needed(&base),
                };
                sized(&name, size)
            }
        };
        if array {
            written.push_str("[]");
        }
        Some(written)
    }

    fn alter_table(&mut self, statement: Statement) -> Result<(), ImportError> {
        let mut words = Words::new(&statement.tokens);
        words.past("TABLE");
        words.eat(&["IF", "EXISTS"]);
        words.eat(&["ONLY"]);
        let Some(parts) = words.name() else {
            self.report.skipped.push(statement.label);
            return Ok(());
        };
        words.sign(&Token::Mul);
        let _ = words.eat(&["WITH", "CHECK"]) || words.eat(&["WITH", "NOCHECK"]);
        if self.gone.contains(&self.id(&parts)) {
            self.report.ignored += 1;
            return Ok(());
        }
        if words.eat(&["ATTACH", "PARTITION"]) {
            match words.name() {
                Some(part) => self.now_a_partition(&part),
                None => self.report.skipped.push(statement.label),
            }
            return Ok(());
        }
        if words.eat(&["ADD"]) {
            return self.add(&parts, &statement.tokens[words.at..], statement.label);
        }
        // Changes that would make the stored columns wrong are named; the others say nothing about the shape.
        let changes = match words.word(0).as_str() {
            "ALTER" => {
                words.at += 1;
                let column = words.eat(&["COLUMN"]);
                words.part();
                // PostgreSQL: `TYPE x` or `SET DATA TYPE x`. SQL Server writes the new type at once.
                words.word(0) == "TYPE"
                    || (words.word(0) == "SET" && words.word(1) == "DATA")
                    || (!self.postgres() && column && !matches!(words.word(0).as_str(), "ADD" | "DROP"))
            }
            first => !UNCHANGED.contains(&first),
        };
        if changes {
            self.report.skipped.push(statement.label);
        } else {
            self.report.ignored += 1;
        }
        Ok(())
    }

    /// A dump creates a partition as a table of its own and attaches it after. A live read does not list it.
    fn now_a_partition(&mut self, part: &[Name]) {
        match self.at.remove(&self.id(part)).and_then(|at| self.tables[at].take()) {
            Some(table) => {
                self.columns -= table.columns.len();
                self.leave_out(part, "a partition of another table");
            }
            None => self.report.ignored += 1,
        }
    }

    /// `ALTER TABLE t ADD ...`: keys, and columns.
    fn add(&mut self, parts: &[Name], added: &[Token], label: String) -> Result<(), ImportError> {
        let id = self.id(parts);
        let mut columns = Vec::new();
        let mut keys = Vec::new();
        for tokens in items(added) {
            let mut words = Words::new(tokens);
            words.eat(&["ADD"]);
            words.eat(&["COLUMN"]);
            words.eat(&["IF", "NOT", "EXISTS"]);
            let Ok(item) = self.item(&tokens[words.at..]) else {
                self.report.skipped.push(label);
                return Ok(());
            };
            columns.extend(item.column);
            keys.extend(item.keys);
        }
        if columns.is_empty() && keys.is_empty() {
            self.report.ignored += 1;
            return Ok(());
        }
        let Some(&at) = self.at.get(&id) else {
            self.report.unknown.push(self.shown(parts));
            return Ok(());
        };
        if let Some(mut table) = self.tables[at].take() {
            for (name, type_name) in columns {
                // A column the table already has is left as it is.
                self.add_column(&mut table, name, type_name)?;
            }
            self.tables[at] = Some(table);
        }
        self.keys.extend(keys.into_iter().map(|key| (id.clone(), key)));
        Ok(())
    }

    /// The keys, once all tables and columns are known: first the primary ones, which references may lean on.
    fn apply_keys(&mut self) -> Result<(), ImportError> {
        let (primary, other): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.keys).into_iter().partition(|(_, key)| matches!(key, Key::Primary(_)));
        for (id, key) in primary.into_iter().chain(other) {
            let Some(&from) = self.at.get(&id) else { continue };
            match key {
                Key::Primary(columns) => self.primary(from, &columns),
                Key::Foreign(key) => self.foreign(from, key)?,
                Key::TooWide => {
                    let table = self.full_name(from);
                    self.report.unknown.push(format!("{table}: a key over more than {MAX_KEY_COLUMNS} columns"));
                }
            }
        }
        Ok(())
    }

    fn full_name(&self, at: usize) -> String {
        self.tables[at].as_ref().map_or_else(String::new, |t| format!("{}.{}", t.schema, t.name))
    }

    fn column(&self, table: usize, name: &str) -> Option<usize> {
        self.tables[table].as_ref()?.at.get(&self.same(name)).copied()
    }

    fn primary(&mut self, table: usize, columns: &[String]) {
        for name in columns {
            let Some(column) = self.column(table, name) else {
                let table = self.full_name(table);
                self.report.unknown.push(format!("{table}.{name}"));
                return;
            };
            if let Some(table) = &mut self.tables[table]
                && !table.columns[column].pk
            {
                table.columns[column].pk = true;
                table.key.push(column);
            }
        }
    }

    fn foreign(&mut self, from: usize, key: ForeignKey) -> Result<(), ImportError> {
        let id = self.id(&key.target);
        let Some(&to) = self.at.get(&id) else {
            if let Some(&table) = self.stored.get(&id) {
                return self.key_to_stored(from, &key, table);
            }
            if !self.gone.contains(&id) {
                let column = key.referred.first().map_or_else(String::new, |c| format!(".{c}"));
                self.report.unknown.push(format!("{}{column}", self.shown(&key.target)));
            }
            return Ok(());
        };
        // Without a column list the reference means the key of the target. Its length is looked at first: it may be
        // as long as the table is wide, and many references may point at it.
        let fits = |length: usize| length == key.columns.len();
        let primary = self.tables[to].as_ref().map_or(&[][..], |table| &table.key);
        let referred: Vec<Option<usize>> = if key.referred.is_empty() && fits(primary.len()) {
            primary.iter().copied().map(Some).collect()
        } else if fits(key.referred.len()) {
            key.referred.iter().map(|name| self.column(to, name)).collect()
        } else {
            let (from, to) = (self.full_name(from), self.full_name(to));
            self.report.unknown.push(format!("{from}: a key that does not fit {to}"));
            return Ok(());
        };
        for (at, (name, target)) in key.columns.iter().zip(referred).enumerate() {
            let Some(column) = self.column(from, name) else {
                let table = self.full_name(from);
                self.report.unknown.push(format!("{table}.{name}"));
                break;
            };
            let Some(target) = target else {
                let table = self.full_name(to);
                let name = key.referred.get(at).map_or("", String::as_str);
                self.report.unknown.push(format!("{table}.{name}"));
                break;
            };
            self.joins.insert((from, column, to, target));
            if self.joins.len() > MAX_COLUMNS {
                return Err(refuse(format!("The SQL file has more than {MAX_COLUMNS} joins.")));
            }
        }
        Ok(())
    }

    /// A key to a stored table. Which column comes first in a key of several is not stored, so without a column list
    /// only a key of one column is followed.
    fn key_to_stored(&mut self, from: usize, key: &ForeignKey, table: &TableInfo) -> Result<(), ImportError> {
        let referred: Vec<&str> = if key.referred.is_empty() {
            let primary: Vec<&str> = table.columns.iter().filter(|c| c.pk).map(|c| c.name.as_str()).collect();
            if primary.len() == 1 { primary } else { Vec::new() }
        } else {
            key.referred.iter().map(String::as_str).collect()
        };
        if referred.len() != key.columns.len() {
            let from = self.full_name(from);
            self.report.unknown.push(format!("{from}: a key that does not fit {}.{}", table.schema, table.name));
            return Ok(());
        }
        for (name, target) in key.columns.iter().zip(referred) {
            let Some(column) = self.column(from, name) else {
                let table = self.full_name(from);
                self.report.unknown.push(format!("{table}.{name}"));
                break;
            };
            let Some(target) = table.columns.iter().find(|c| self.same(&c.name) == self.same(target)) else {
                self.report.unknown.push(format!("{}.{}.{target}", table.schema, table.name));
                break;
            };
            self.outside.insert((from, column, format!("{}.{}.{}", table.schema, table.name, target.name)));
            if self.joins.len() + self.outside.len() > MAX_COLUMNS {
                return Err(refuse(format!("The SQL file has more than {MAX_COLUMNS} joins.")));
            }
        }
        Ok(())
    }

    /// `COMMENT ON TABLE name IS 'text'` and the same for a column.
    fn comment(&mut self, statement: Statement) {
        let mut words = Words::new(&statement.tokens);
        words.eat(&["COMMENT", "ON"]);
        words.eat(&["FOREIGN"]);
        let column = words.eat(&["COLUMN"]);
        if !column {
            words.eat(&["TABLE"]);
        }
        let parts = words.name().filter(|parts| parts.len() > usize::from(column));
        let (Some(mut parts), true) = (parts, words.eat(&["IS"])) else {
            self.report.skipped.push(statement.label);
            return;
        };
        let text = match words.token() {
            Some(Token::SingleQuotedString(text) | Token::EscapedStringLiteral(text)) => text,
            Some(Token::NationalStringLiteral(text) | Token::UnicodeStringLiteral(text)) => text,
            Some(Token::DollarQuotedString(text)) => &text.value,
            _ => {
                self.report.ignored += 1; // `IS NULL`
                return;
            }
        };
        let field = if column { parts.pop().map(|name| self.stored(&name)) } else { None };
        let id = self.id(&parts);
        if self.gone.contains(&id) {
            return;
        }
        let found = self.at.get(&id).copied().and_then(|at| match &field {
            Some(field) => self.column(at, field).map(|column| (at, Some(column))),
            None => Some((at, None)),
        });
        let Some((at, column)) = found else {
            let field = field.map_or_else(String::new, |f| format!(".{f}"));
            self.report.unknown.push(format!("{}{field}", self.shown(&parts)));
            return;
        };
        if let Some(table) = &mut self.tables[at] {
            match column {
                Some(column) => table.columns[column].meaning = text.clone(),
                None => table.meaning = text.clone(),
            }
        }
    }

    /// Tables by schema and name, and joins by their two ends: the order of the live read.
    fn finish(self) -> Result<(KnowledgeModel, SchemaReport), ImportError> {
        let mut joins: Vec<JoinInfo> = self
            .joins
            .iter()
            .filter_map(|&(from, column, to, target)| {
                let end = |table: usize, column: usize| {
                    let table = self.tables[table].as_ref()?;
                    Some(format!("{}.{}.{}", table.schema, table.name, table.columns[column].name))
                };
                let (from, to) = (end(from, column)?, end(to, target)?);
                Some(JoinInfo { from, to, origin: "fk".into(), confirmed: true, ..JoinInfo::default() })
            })
            .collect();
        joins.extend(self.outside.iter().filter_map(|(from, column, to)| {
            let table = self.tables[*from].as_ref()?;
            let from = format!("{}.{}.{}", table.schema, table.name, table.columns[*column].name);
            Some(JoinInfo { from, to: to.clone(), origin: "fk".into(), confirmed: true, ..JoinInfo::default() })
        }));
        joins.sort_by(|a, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));

        let mut tables: Vec<TableInfo> = self
            .tables
            .into_iter()
            .flatten()
            .map(|Table { schema, name, meaning, columns, .. }| TableInfo {
                schema,
                name,
                meaning,
                columns,
                ..TableInfo::default()
            })
            .collect();
        let mut report = self.report;
        // A reported name stays on its line.
        for line in report.left_out.iter_mut().chain(&mut report.unknown) {
            *line = line.replace(breaks_line, " ");
        }
        if tables.is_empty() {
            let unread = report.skipped.len() + report.left_out.len();
            let more = if unread == 0 { String::new() } else { format!(" {unread} statements could not be read.") };
            return Err(refuse(format!("No table could be read from the file.{more}")));
        }
        // SQL Server orders names without regard to case.
        let order = |name: &str| if self.kind == DbKind::Postgres { name.to_string() } else { name.to_lowercase() };
        tables.sort_by_cached_key(|t| (order(&t.schema), order(&t.name)));

        for list in [&mut report.left_out, &mut report.skipped, &mut report.unknown] {
            if list.len() > MAX_REPORTED {
                let more = list.len() - MAX_REPORTED;
                list.truncate(MAX_REPORTED);
                list.push(format!("and {more} more"));
            }
        }
        report.tables = tables.len();
        report.columns = self.columns;
        report.joins = joins.len();
        let model = KnowledgeModel { dialect: self.kind.id().into(), tables, joins, ..KnowledgeModel::default() };
        Ok((model, report))
    }
}

/// Characters a type size has at most.
const MAX_SIZE: usize = 32;

/// The size in round brackets, without spaces; `Some(None)` when there is none or it is not a size (numbers and plain
/// words, such as `max` or `Point`, with commas between), `None` when it is too long to be read at all.
fn size(words: &mut Words) -> Option<Option<String>> {
    if words.token() != Some(&Token::LParen) {
        return Some(None);
    }
    let inside = words.brackets()?;
    let part = |token: &Token| match token {
        Token::Number(digits, false) => digits.bytes().all(|b| b.is_ascii_digit()),
        Token::Word(word) => word.quote_style.is_none() && word.value.bytes().all(|b| b.is_ascii_alphanumeric()),
        _ => false,
    };
    (inside.len() <= 8).then(|| {
        let written: String = inside.iter().map(Token::to_string).collect();
        let listed = inside.iter().enumerate().all(|(i, token)| if i % 2 == 0 { part(token) } else { *token == Token::Comma });
        (listed && written.len() <= MAX_SIZE).then_some(written)
    })
}

/// `float(p)` up to 24 is `real`, in both databases.
fn narrow_float(size: Option<String>) -> bool {
    size.and_then(|s| s.parse::<u32>().ok()).is_some_and(|precision| precision <= 24)
}

/// The forms of the live read of SQL Server: a size for the text, binary and exact number types, else the bare name.
fn sqlserver_type(words: &mut Words, parts: &[Name]) -> Option<String> {
    let (last, before) = parts.split_last()?;
    let mut base = last.value.to_ascii_lowercase();
    let of_the_server = before.last().is_none_or(|s| s.value.eq_ignore_ascii_case("sys"));
    if of_the_server {
        if base == "national" {
            base = if words.one_of(&["CHARACTER", "CHAR"]) {
                "nchar".into()
            } else if words.eat(&["TEXT"]) {
                "ntext".into()
            } else {
                return None;
            };
        }
        if matches!(base.as_str(), "char" | "character" | "nchar") && words.eat(&["VARYING"]) {
            base = if base == "nchar" { "nvarchar".into() } else { "varchar".into() };
        }
        if base == "double" && words.eat(&["PRECISION"]) {
            base = "float".into();
        }
        base = match base.as_str() {
            "integer" => "int".into(),
            "character" => "char".into(),
            "dec" => "decimal".into(),
            "rowversion" => "timestamp".into(),
            _ => base,
        };
    }
    let size = size(words)?.map(|s| s.to_ascii_lowercase());
    // A type of the database's own keeps its name as written, as the catalog lists it.
    if !of_the_server || !SQLSERVER_TYPES.contains(&base.as_str()) {
        return Some(last.value.clone());
    }
    Some(match base.as_str() {
        "char" | "varchar" | "nchar" | "nvarchar" | "binary" | "varbinary" => {
            format!("{base}({})", size.as_deref().unwrap_or("1"))
        }
        "decimal" | "numeric" => match size {
            Some(size) if size.contains(',') => format!("{base}({size})"),
            size => format!("{base}({},0)", size.as_deref().unwrap_or("18")),
        },
        "float" if narrow_float(size.clone()) => "real".into(),
        _ => base,
    })
}

/// `format_type` quotes a name that is not a plain lower case word.
fn quoted_if_needed(name: &str) -> String {
    let plain = name.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '$');
    if plain { name.to_string() } else { format!("\"{}\"", name.replace('"', "\"\"")) }
}

/// Whether `CREATE` makes something that is not a table: an index, a view, a sequence, a role and so on.
fn other_object(mut words: Words) -> bool {
    const BEFORE: [&str; 10] = [
        "UNIQUE",
        "CLUSTERED",
        "NONCLUSTERED",
        "MATERIALIZED",
        "RECURSIVE",
        "DEFAULT",
        "TRUSTED",
        "CONSTRAINT",
        "PRIMARY",
        "DATABASE",
    ];
    // `CREATE DATABASE x` is itself one of them.
    let database = words.word(0) == "DATABASE";
    while words.one_of(&BEFORE) {}
    database || OTHER_OBJECTS.contains(&words.word(0).as_str())
}

const OTHER_OBJECTS: &[&str] = &[
    "ACCESS",
    "AGGREGATE",
    "APPLICATION",
    "ASSEMBLY",
    "CAST",
    "COLLATION",
    "COLUMNSTORE",
    "CONVERSION",
    "CREDENTIAL",
    "EVENT",
    "EXTENSION",
    "FULLTEXT",
    "FUNCTION",
    "GROUP",
    "INDEX",
    "LANGUAGE",
    "LOGIN",
    "OPERATOR",
    "PARTITION",
    "POLICY",
    "PROC",
    "PROCEDURE",
    "PUBLICATION",
    "ROLE",
    "RULE",
    "SCHEMA",
    "SCOPED",
    "SELECTIVE",
    "SEQUENCE",
    "SERVER",
    "SPATIAL",
    "STATISTICS",
    "SUBSCRIPTION",
    "SYNONYM",
    "TABLESPACE",
    "TEXT",
    "TRANSFORM",
    "TRIGGER",
    "TYPE",
    "USER",
    "VIEW",
    "XML",
];

/// First words of statements that hold data, rights, settings or code.
const IGNORED: &[&str] = &[
    "ANALYZE",
    "BEGIN",
    "CALL",
    "CHECKPOINT",
    "CLOSE",
    "CLUSTER",
    "COMMIT",
    "COPY",
    "DBCC",
    "DEALLOCATE",
    "DECLARE",
    "DELETE",
    "DENY",
    "DISABLE",
    "DISCARD",
    "DO",
    "DROP",
    "ELSE",
    "ENABLE",
    "END",
    "EXEC",
    "EXECUTE",
    "EXPLAIN",
    "FETCH",
    "GRANT",
    "IF",
    "INSERT",
    "LOCK",
    "MERGE",
    "OPEN",
    "PRINT",
    "RAISERROR",
    "REASSIGN",
    "REFRESH",
    "REINDEX",
    "RELEASE",
    "RESET",
    "RETURN",
    "REVOKE",
    "ROLLBACK",
    "SAVE",
    "SAVEPOINT",
    "SECURITY",
    "SELECT",
    "SET",
    "SHOW",
    "START",
    "THROW",
    "TRUNCATE",
    "UPDATE",
    "USE",
    "VACUUM",
    "WAITFOR",
    "WHILE",
    "WITH",
];

/// What follows the table's name in an `ALTER TABLE` that leaves the columns and keys as they are.
const UNCHANGED: &[&str] = &[
    "CHECK", "CLUSTER", "DETACH", "DISABLE", "ENABLE", "FORCE", "INHERIT", "NO", "NOCHECK", "OWNER", "REBUILD", "REPLICA",
    "RESET", "SET", "SWITCH", "VALIDATE",
];

const SQLSERVER_TYPES: &[&str] = &[
    "bigint",
    "binary",
    "bit",
    "char",
    "date",
    "datetime",
    "datetime2",
    "datetimeoffset",
    "decimal",
    "float",
    "geography",
    "geometry",
    "hierarchyid",
    "image",
    "int",
    "json",
    "money",
    "nchar",
    "ntext",
    "numeric",
    "nvarchar",
    "real",
    "smalldatetime",
    "smallint",
    "smallmoney",
    "sql_variant",
    "sysname",
    "text",
    "time",
    "timestamp",
    "tinyint",
    "uniqueidentifier",
    "varbinary",
    "varchar",
    "vector",
    "xml",
];
