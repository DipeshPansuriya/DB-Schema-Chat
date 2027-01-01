//! The SQL guard (ADR 0003 section 3). Every statement, written by a model or typed by a user, is hostile until
//! proven otherwise: size limits, character rules, parse, lower to our own small tree (refusing anything not fully
//! understood), apply the rules to that tree, and print it anew. Only the printed text can ever be executed.

mod lower;
mod names;
mod print;
mod rules;
mod text;
mod tree;
mod weight;

use dbsc_core::{AllowedObjects, DbKind, GuardLimits, GuardResult, Nest, ReadTable, Rejection, SafeSql};
use sqlparser::ast::Statement;
use sqlparser::dialect::{Dialect, MsSqlDialect, PostgreSqlDialect};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, Tokenizer};

const UNPARSED: &str = "The SQL could not be read, so it is not allowed.";

/// The allow-list of a dialect with the size class of each function, for the test that shows additions in review.
#[doc(hidden)]
pub fn function_classes(kind: DbKind) -> Vec<(&'static str, String)> {
    names::functions(kind).map(|(name, class)| (name, format!("{class:?}"))).collect()
}

/// Parses `sql` in the dialect of `kind`, accepts only what is understood and allowed, and returns it printed anew.
/// The size check (`dbsc_core::size_problem`, fed by the parser's lexer) comes before any parse, and parse, walk,
/// print and drop run inside `dbsc_core::on_deep_stack`; a panic refuses.
pub fn check(kind: DbKind, sql: &str, allowed: &AllowedObjects, limits: &GuardLimits) -> GuardResult {
    if sql.trim().is_empty() {
        return Err(Rejection::new(UNPARSED));
    }
    let mut tokens = None;
    let too_big = dbsc_core::size_problem(sql, limits.max_sql_length, limits.max_sql_tokens, limits.max_sql_depth, |text| {
        tokens = Some(Tokenizer::new(dialect(kind), text).tokenize());
        tokens.iter().flatten().flatten().filter_map(nest)
    });
    // A write or an unsafe name means no other attempt, however the statement was refused.
    let finished = |mut rejection: Rejection, unsafe_words: bool| {
        rejection.fixable &= !unsafe_words;
        Err(rejection)
    };
    let raw = || names::reads_unsafe(text::raw_words(sql));
    if let Some(reason) = too_big {
        return finished(Rejection::fixable(reason), raw());
    }
    let Some(Ok(tokens)) = tokens else { return finished(Rejection::fixable(UNPARSED), raw()) };
    let unsafe_words = names::reads_unsafe(text::words(&tokens));

    let printed = dbsc_core::on_deep_stack(|| {
        if let Some(reason) = text::character_problem(sql, &tokens) {
            return Err(Rejection::fixable(reason));
        }
        if kind == DbKind::Postgres && sql.contains('$') {
            return Err(Rejection::fixable("Backslashes and $ are not allowed."));
        }
        let (tree, tables) = analyze(kind, sql, allowed, limits, Reading::Input)?;
        if kind == DbKind::Postgres && !text::built_in_operators_only(sql) {
            return Err(Rejection::fixable("Only the ordinary built-in operators are allowed; put a space between two signs."));
        }
        Ok((print::print(kind, &tree), tables))
    });
    match printed {
        Ok(Ok((printed, tables))) => Ok(SafeSql::from_guard(printed, tables)),
        Ok(Err(rejection)) => finished(rejection, unsafe_words),
        // A panic refuses.
        Err(_) => finished(Rejection::fixable(UNPARSED), unsafe_words),
    }
}

/// What a PostgreSQL server does to one result column before it sends it (ADR 0004, M4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    /// Sent as it is: a value of bounded size.
    No,
    /// Sent as text, cut after 2,001 characters: one more than the app shows, so that it can say it was cut.
    Text,
    /// A `bytea`, cut after 65 bytes: one more than the app shows.
    Bytes,
}

/// PostgreSQL only. The statement inside a wrapper that cuts the marked columns in the server, so that a large value
/// does not travel to the app. `columns` are the statement's result columns as the server described them, in order:
/// the name, written here as a quoted name and nothing else, and what to do with the value. The statement itself is
/// not changed, and the result carries its tables for the check before a run.
pub fn cut_large_cells(sql: &SafeSql, columns: &[(&str, Cut)]) -> SafeSql {
    if columns.iter().all(|(_, cut)| *cut == Cut::No) {
        return sql.clone();
    }
    SafeSql::from_guard(print::wrap(sql.as_str(), columns), sql.tables().to_vec())
}

fn dialect(kind: DbKind) -> &'static dyn Dialect {
    match kind {
        DbKind::Postgres => &PostgreSqlDialect {},
        DbKind::SqlServer => &MsSqlDialect {},
    }
}

/// What a token does to the nesting depth; `None` for white space and comments, which are not counted.
fn nest(token: &Token) -> Option<Nest> {
    Some(match token {
        Token::Whitespace(_) | Token::EOF => return None,
        Token::LParen | Token::LBracket | Token::LBrace => Nest::Open,
        Token::RParen | Token::RBracket | Token::RBrace => Nest::Close,
        Token::Word(word) if word.quote_style.is_none() => Nest::of(&word.value),
        _ => Nest::Flat,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Reading {
    /// The model's or user's text.
    Input,
    /// The printer's own text, read again by the tests.
    #[cfg_attr(not(test), allow(dead_code))]
    Printed,
}

/// Parse, walk, rules and weight: the tree the printer may write, and the tables it reads. Call it on a deep stack only.
fn analyze(
    kind: DbKind,
    sql: &str,
    allowed: &AllowedObjects,
    limits: &GuardLimits,
    reading: Reading,
) -> Result<(tree::Query, Vec<ReadTable>), Rejection> {
    // Printed text has a bracket around every operation, so it nests deeper than what was written.
    let recursion = if reading == Reading::Printed { 4_000 } else { limits.max_sql_depth * 4 + 40 };
    let statements = Parser::new(dialect(kind))
        .with_recursion_limit(recursion)
        .try_with_sql(sql)
        .and_then(|mut parser| parser.parse_statements())
        .map_err(|_| Rejection::fixable(UNPARSED))?;
    let [statement] = statements.as_slice() else { return Err(Rejection::new(lower::NOT_ONE_SELECT)) };
    let Statement::Query(query) = statement else { return Err(Rejection::new(lower::NOT_ONE_SELECT)) };
    let mut tree = lower::Lowering::new(kind, reading == Reading::Printed).query(query)?;
    let (tables, widest_star) = rules::apply(&mut tree, kind, allowed, limits)?;
    // Over what is printed: the casts and fences the rules wrote are in the tree.
    weight::check(kind, &tree, widest_star)?;
    Ok((tree, tables))
}

#[cfg(test)]
mod reparse;
