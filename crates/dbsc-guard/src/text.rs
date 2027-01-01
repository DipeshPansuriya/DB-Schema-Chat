//! What is checked on the text and its tokens, before and besides the tree.

use std::sync::LazyLock;

use regex::Regex;
use sqlparser::tokenizer::{Token, Whitespace};

/// The words of a statement that are not inside a literal. Used only to decide that a refusal is final.
pub(crate) fn words(tokens: &[Token]) -> Vec<&str> {
    tokens
        .iter()
        .filter_map(|token| match token {
            Token::Word(word) => Some(word.value.as_str()),
            _ => None,
        })
        .collect()
}

/// For text the lexer could not read.
pub(crate) fn raw_words(sql: &str) -> impl Iterator<Item = &str> {
    sql.split(|c: char| " \t\r\n(),;.\"'[]=+-*/<>".contains(c)).filter(|word| !word.is_empty())
}

fn odd(c: char) -> bool {
    !(c.is_ascii_graphic() || matches!(c, ' ' | '\t' | '\r' | '\n'))
}

/// Character rules (ADR 0003 section 3, rule 5) and refused comments. `None` when the text passes.
pub(crate) fn character_problem(sql: &str, tokens: &[Token]) -> Option<&'static str> {
    // Characters that are allowed to be odd: those inside a literal or a quoted name.
    let mut inside = 0;
    for token in tokens {
        let content = match token {
            Token::Whitespace(Whitespace::SingleLineComment { .. } | Whitespace::MultiLineComment(_)) => {
                return Some("Comments are not allowed in the SQL.");
            }
            Token::SingleQuotedString(text) | Token::NationalStringLiteral(text) => text,
            Token::Word(word) if word.quote_style.is_some() => &word.value,
            _ => continue,
        };
        if content.chars().any(char::is_control) {
            return Some("Control characters are not allowed in a text or a name.");
        }
        inside += content.chars().filter(|c| odd(*c)).count();
    }
    if sql.contains('\\') {
        return Some("Backslashes are not allowed.");
    }
    // Every odd character of the text must be one that a literal or a quoted name holds.
    if sql.chars().filter(|c| odd(*c)).count() != inside {
        return Some("Outside quotes only plain ASCII characters are allowed.");
    }
    None
}

static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"'(?:[^']|'')*'|"(?:[^"]|"")*""#).expect("fixed"));
static OPERATOR_RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[+\-*/<>=~!@#%^&|`?]+").expect("fixed"));
static OPERATOR_CALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\boperator\s*\(").expect("fixed"));

/// The operators a PostgreSQL query may use, as the server reads them: one run of operator characters.
const OPERATORS: &[&str] =
    &["+", "-", "*", "/", "%", "^", "=", "<", ">", "<=", ">=", "<>", "!=", "||", "~", "~*", "!~", "!~*", "=>"];

/// The server may read a run of signs as one operator where the parser reads two, so the text is checked too.
/// Like PostgreSQL, a trailing + or - is a separate sign unless the run holds one of ~!@#^&|`?%.
pub(crate) fn built_in_operators_only(sql: &str) -> bool {
    let bare = QUOTED.replace_all(sql, " ");
    !OPERATOR_CALL.is_match(&bare)
        && OPERATOR_RUN.find_iter(&bare).all(|found| {
            let mut run = found.as_str();
            while run.len() > 1 && run.ends_with(['+', '-']) && !run.contains(|c| "~!@#^&|`?%".contains(c)) {
                run = &run[..run.len() - 1];
            }
            OPERATORS.contains(&run)
        })
}
