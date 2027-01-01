//! DDL uploads, statement by statement with the parser of the database's dialect. Columns and types come from the
//! live database, so DDL only adds foreign keys and comments. Nothing in the file is ever run. Unread statements are
//! listed.
//!
//! Without a database, [`read_schema`] builds the tables themselves from the file.

mod schema;

pub use schema::{Added, SchemaReport, add_schema, read_schema};

use std::panic::{AssertUnwindSafe, catch_unwind};

use dbsc_core::{DbKind, GuardLimits, JoinInfo, KnowledgeModel, Nest, on_deep_stack, size_problem};
use sqlparser::ast::{AlterTableOperation, ColumnOption, CommentObject, Ident, ObjectName, Statement, TableConstraint};
use sqlparser::dialect::{Dialect, MsSqlDialect, PostgreSqlDialect};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan, Tokenizer};

use crate::import::{add_join, column_id, describe_column, describe_table, find_column, find_table, refuse, split_last};
use crate::{ImportError, ImportReport};

/// A schema script has a few statements for each table. Far beyond that the report itself would be the burden.
const MAX_STATEMENTS: usize = 20_000;

struct ForeignKey {
    columns: Vec<String>,
    target: String,
    referred: Vec<String>,
}

/// What a statement says, taken out of the parsed tree so that the tree is dropped where it was built.
enum Found {
    /// `CREATE TABLE`
    Table(String, Vec<ForeignKey>),
    /// `ALTER TABLE ... ADD`
    Keys(String, Vec<ForeignKey>),
    TableComment(String, String),
    ColumnComment(String, String),
    Other,
}

/// The text and the tokens of one statement.
struct Chunk<'a> {
    text: &'a str,
    /// How many `GO` stand before it (SQL Server).
    batch: usize,
    tokens: Vec<TokenWithSpan>,
}

pub(crate) fn import(
    doc: &mut KnowledgeModel,
    text: &str,
    limits: &GuardLimits,
    report: &mut ImportReport,
) -> Result<(), ImportError> {
    let kind = DbKind::from_id(&doc.dialect)
        .ok_or_else(|| refuse("Connect the database first, so the SQL file is read the right way."))?;
    let dialect: &dyn Dialect = match kind {
        DbKind::Postgres => &PostgreSqlDialect {},
        DbKind::SqlServer => &MsSqlDialect {},
    };
    let text = text.replace("\r\n", "\n");
    let chunks = statements(&text, kind, dialect)?;
    if chunks.len() > MAX_STATEMENTS {
        return Err(refuse(format!("The SQL file has more than {MAX_STATEMENTS} statements.")));
    }
    // Every statement is parsed, read and dropped on one thread with a deep stack; a panic costs that statement only.
    on_deep_stack(|| {
        for chunk in chunks {
            sized(&chunk, limits)?;
            let (line, tokens) = (chunk.text, chunk.tokens);
            let Ok(Some(found)) = catch_unwind(AssertUnwindSafe(move || parse(tokens, kind))) else {
                skip(report, line);
                continue;
            };
            for statement in found {
                apply(doc, statement, line, report);
            }
        }
        Ok(())
    })
    .unwrap_or_else(|_| Err(refuse("The SQL file could not be read.")))
}

/// T-SQL needs no `;`, so there a statement also ends where one of these words, outside all brackets, starts the next.
fn starts_statement(before: &str, word: &str, after: &str) -> bool {
    match word {
        "CREATE" | "USE" | "PRINT" | "INSERT" | "EXEC" | "EXECUTE" | "DECLARE" | "GRANT" | "BEGIN" | "END" => true,
        "ALTER" => before != "OR" && after != "COLUMN",
        // not `ALTER TABLE ... DROP CONSTRAINT` or `DROP COLUMN`
        "DROP" => matches!(after, "TABLE" | "VIEW" | "INDEX" | "PROCEDURE" | "PROC" | "FUNCTION" | "TRIGGER"),
        // not `ON DELETE SET NULL`
        "SET" => !matches!(before, "DELETE" | "UPDATE"),
        "UPDATE" | "DELETE" => before != "ON",
        "IF" => !matches!(after, "EXISTS" | "NOT"),
        _ => false,
    }
}

fn bare_word(token: Option<&TokenWithSpan>) -> String {
    match token.map(|t| &t.token) {
        Some(Token::Word(w)) if w.quote_style.is_none() => w.value.to_ascii_uppercase(),
        _ => String::new(),
    }
}

/// Split at real semicolon tokens (and for SQL Server at `GO` and where the next statement starts), so that one bad
/// statement does not lose the rest.
fn statements<'a>(text: &'a str, kind: DbKind, dialect: &dyn Dialect) -> Result<Vec<Chunk<'a>>, ImportError> {
    let tokens = Tokenizer::new(dialect, text).tokenize_with_location().map_err(|_| refuse("The SQL file could not be read."))?;
    // The tokenizer counts lines and characters; this walks the text along with it to find byte positions.
    let mut chars = text.char_indices().peekable();
    let (mut line, mut column) = (1u64, 1u64);
    let mut offset = |to_line: u64, to_column: u64| {
        while (line, column) < (to_line, to_column) {
            match chars.next() {
                Some((_, '\n')) => (line, column) = (line + 1, 1),
                Some(_) => column += 1,
                None => break,
            }
        }
        chars.peek().map_or(text.len(), |(at, _)| *at)
    };

    let mut chunks = Vec::new();
    let mut current: Vec<TokenWithSpan> = Vec::new();
    let mut start = 0;
    let mut depth = 0i32;
    let mut batch = 0;
    let mut end_chunk = |from: usize, to: usize, batch: usize, tokens: Vec<TokenWithSpan>| {
        let text = &text[from..to];
        let meaningful = tokens.iter().any(|t| !matches!(t.token, Token::Whitespace(_)));
        let wanted = match kind {
            DbKind::Postgres => !text.trim().is_empty(),
            DbKind::SqlServer => meaningful,
        };
        if wanted {
            chunks.push(Chunk { text, batch, tokens });
        }
    };
    let mut tokens = tokens.into_iter();
    while let Some(token) = tokens.next() {
        let separator = match &token.token {
            Token::SemiColon => true,
            Token::Word(word) => kind == DbKind::SqlServer && word.quote_style.is_none() && word.value.eq_ignore_ascii_case("go"),
            _ => false,
        };
        if !separator {
            let word = bare_word(Some(&token));
            if kind == DbKind::SqlServer && depth == 0 && !word.is_empty() {
                let solid = |t: &&TokenWithSpan| !matches!(t.token, Token::Whitespace(_));
                let before = bare_word(current.iter().rev().find(solid));
                let after = bare_word(tokens.as_slice().iter().find(solid));
                if starts_statement(&before, &word, &after) {
                    let at = offset(token.span.start.line, token.span.start.column);
                    end_chunk(start, at, batch, std::mem::take(&mut current));
                    start = at;
                }
            }
            depth += i32::from(token.token == Token::LParen) - i32::from(token.token == Token::RParen);
            current.push(token);
            continue;
        }
        let from = offset(token.span.start.line, token.span.start.column);
        let to = offset(token.span.end.line, token.span.end.column);
        end_chunk(start, from, batch, std::mem::take(&mut current));
        batch += usize::from(token.token != Token::SemiColon);
        start = to;
        depth = 0;
    }
    end_chunk(start, text.len(), batch, current);
    Ok(chunks)
}

/// Before a statement is parsed. A table definition may be larger than a question's query, so length and words get
/// five times the room; the depth is the same.
fn sized(chunk: &Chunk, limits: &GuardLimits) -> Result<(), ImportError> {
    let nests = |_| {
        chunk.tokens.iter().filter_map(|t| match &t.token {
            Token::Whitespace(_) => None,
            Token::LParen => Some(Nest::Open),
            Token::RParen => Some(Nest::Close),
            Token::Word(word) if word.quote_style.is_none() => Some(Nest::of(&word.value)),
            _ => Some(Nest::Flat),
        })
    };
    let (length, tokens) = (limits.max_sql_length * 5, limits.max_sql_tokens * 5);
    match size_problem(chunk.text, length, tokens, limits.max_sql_depth, nests) {
        None => Ok(()),
        Some(problem) => {
            Err(refuse(format!("The SQL file was refused: one statement is too big. {}", problem.replace("The SQL", "It"))))
        }
    }
}

fn skip(report: &mut ImportReport, statement: &str) {
    let line = statement.split_whitespace().collect::<Vec<_>>().join(" ");
    report.skipped.push(match line.char_indices().nth(60) {
        Some((at, _)) => format!("{}...", &line[..at]),
        None => line,
    });
}

/// `None` when the statement cannot be read.
fn parse(tokens: Vec<TokenWithSpan>, kind: DbKind) -> Option<Vec<Found>> {
    let statements = match kind {
        DbKind::Postgres => Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens).parse_statements(),
        DbKind::SqlServer => {
            Parser::new(&MsSqlDialect {}).with_tokens_with_locations(without_storage_clauses(tokens)).parse_statements()
        }
    };
    Some(statements.ok()?.into_iter().map(read).collect())
}

/// Says where and how SQL Server stores a table, not what is in it. The management tool writes these into every
/// script and the parser does not know them, so they are taken out of a `CREATE TABLE` or `ALTER TABLE` first.
fn without_storage_clauses(tokens: Vec<TokenWithSpan>) -> Vec<TokenWithSpan> {
    let tokens: Vec<TokenWithSpan> = tokens.into_iter().filter(|t| !matches!(t.token, Token::Whitespace(_))).collect();
    let word = |at: usize| match tokens.get(at).map(|t| &t.token) {
        Some(Token::Word(w)) if w.quote_style.is_none() => w.value.to_ascii_uppercase(),
        _ => String::new(),
    };
    if !matches!(word(0).as_str(), "CREATE" | "ALTER") || word(1) != "TABLE" {
        return tokens;
    }
    let is = |at: usize, token: &Token| tokens.get(at).is_some_and(|t| t.token == *token);
    // The position after the bracket that closes the one at `open`.
    let past = |open: usize| {
        let mut depth = 0;
        for (at, token) in tokens.iter().enumerate().skip(open) {
            depth += i32::from(token.token == Token::LParen) - i32::from(token.token == Token::RParen);
            if depth == 0 {
                return at + 1;
            }
        }
        tokens.len()
    };

    let mut kept = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        let after_list = kept.last().is_some_and(|t: &TokenWithSpan| t.token == Token::RParen);
        let next = match word(at).as_str() {
            "CLUSTERED" | "NONCLUSTERED" => at + 1,
            "WITH" if matches!(word(at + 1).as_str(), "CHECK" | "NOCHECK") => at + 2,
            "WITH" if is(at + 1, &Token::LParen) => past(at + 1),
            "NOT" if word(at + 1) == "FOR" && word(at + 2) == "REPLICATION" => at + 3,
            // the filegroup: `ON [PRIMARY]`, but not `ON DELETE` or `ON UPDATE`
            "ON" if after_list && !matches!(word(at + 1).as_str(), "DELETE" | "UPDATE") => at + 2,
            "TEXTIMAGE_ON" | "FILESTREAM_ON" => at + 2,
            // a column's `FOREIGN KEY REFERENCES`; the parser knows only `REFERENCES` there
            "FOREIGN" if word(at + 1) == "KEY" && word(at + 2) == "REFERENCES" => at + 2,
            _ => {
                kept.push(tokens[at].clone());
                at + 1
            }
        };
        at = next;
    }
    kept
}

fn dotted(name: &ObjectName) -> String {
    let parts: Vec<&str> = name.0.iter().filter_map(|p| p.as_ident()).map(|i| i.value.as_str()).collect();
    parts.join(".")
}

fn values(idents: &[Ident]) -> Vec<String> {
    idents.iter().map(|i| i.value.clone()).collect()
}

fn table_key(constraint: &TableConstraint) -> Option<ForeignKey> {
    let TableConstraint::ForeignKey(key) = constraint else { return None };
    let columns = values(&key.columns);
    Some(ForeignKey { columns, target: dotted(&key.foreign_table), referred: values(&key.referred_columns) })
}

fn read(statement: Statement) -> Found {
    match statement {
        Statement::CreateTable(create) => {
            let mut keys = Vec::new();
            for column in &create.columns {
                for option in &column.options {
                    if let ColumnOption::ForeignKey(key) = &option.option {
                        keys.push(ForeignKey {
                            columns: vec![column.name.value.clone()],
                            target: dotted(&key.foreign_table),
                            referred: values(&key.referred_columns),
                        });
                    }
                }
            }
            keys.extend(create.constraints.iter().filter_map(table_key));
            Found::Table(dotted(&create.name), keys)
        }
        Statement::AlterTable(alter) => {
            let keys = alter
                .operations
                .iter()
                .filter_map(|operation| match operation {
                    AlterTableOperation::AddConstraint { constraint, .. } => table_key(constraint),
                    _ => None,
                })
                .collect();
            Found::Keys(dotted(&alter.name), keys)
        }
        Statement::Comment { object_type, object_name, comment: Some(comment), .. } => match object_type {
            CommentObject::Table => Found::TableComment(dotted(&object_name), comment),
            CommentObject::Column => Found::ColumnComment(dotted(&object_name), comment),
            _ => Found::Other,
        },
        _ => Found::Other,
    }
}

fn apply(doc: &mut KnowledgeModel, statement: Found, line: &str, report: &mut ImportReport) {
    match statement {
        Found::Table(table, keys) => {
            if find_table(doc, &table).is_none() {
                report.unknown.push(table.clone());
            }
            keys.into_iter().for_each(|key| foreign_key(doc, &table, key, report));
        }
        Found::Keys(table, keys) => keys.into_iter().for_each(|key| foreign_key(doc, &table, key, report)),
        Found::TableComment(name, comment) => match find_table(doc, &name) {
            Some(t) => describe_table(&mut doc.tables[t], &comment, "", report),
            None => report.unknown.push(name),
        },
        Found::ColumnComment(name, comment) => {
            let (owner, field) = split_last(&name);
            let found = find_table(doc, owner).and_then(|t| Some((t, find_column(&doc.tables[t], field)?)));
            match found {
                // no values, so there is no limit to pass
                Some((t, c)) => drop(describe_column(&mut doc.tables[t].columns[c], &comment, &[], report)),
                None => report.unknown.push(name),
            }
        }
        Found::Other => skip(report, line),
    }
}

fn foreign_key(doc: &mut KnowledgeModel, table: &str, key: ForeignKey, report: &mut ImportReport) {
    let Some(from) = find_table(doc, table) else { return }; // already reported as unknown
    let mut referred = key.referred;
    if referred.is_empty()
        && let Some(to) = find_table(doc, &key.target)
    {
        referred = doc.tables[to].columns.iter().filter(|c| c.pk).map(|c| c.name.clone()).collect();
    }
    for (column, to_column) in key.columns.iter().zip(&referred) {
        // Both ends must exist; the first one missing is reported.
        let Some(c) = find_column(&doc.tables[from], column) else {
            report.unknown.push(format!("{table}.{column}"));
            continue;
        };
        let target = find_table(doc, &key.target).and_then(|t| Some((t, find_column(&doc.tables[t], to_column)?)));
        let Some((t, k)) = target else {
            report.unknown.push(format!("{}.{to_column}", key.target));
            continue;
        };
        let join = JoinInfo {
            from: column_id(&doc.tables[from], &doc.tables[from].columns[c]),
            to: column_id(&doc.tables[t], &doc.tables[t].columns[k]),
            kind: "many-to-one".into(),
            origin: "dictionary".into(),
            confirmed: true,
            ..JoinInfo::default()
        };
        add_join(doc, join, report);
    }
}
