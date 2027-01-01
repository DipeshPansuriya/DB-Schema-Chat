//! Saved queries (PLAN.md 11.3, step 5): when two questions are the same, what is stored for one that was marked
//! correct, and how the dates of its period are filled in. Pure: today's date is passed in. Saved SQL is hostile text,
//! like model SQL: nothing here makes it safe, and only what the guard prints is run.

use std::ops::Range;

use chrono::{Datelike, Days, Months, NaiveDate};
use dbsc_core::DbKind;
use sqlparser::dialect::{Dialect, MsSqlDialect, PostgreSqlDialect};
use sqlparser::tokenizer::{Location, Token, TokenWithSpan, Tokenizer};

use crate::choices::needs_today;

/// Stored in one workspace.
pub const MAX_SAVED: usize = 100;

const FIXED_DATES: &str =
    "This answer holds fixed dates that would be wrong later. Ask again with the month and year, then save that answer.";
const MONTH_NAMES: [&str; 12] =
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
const CLOCK_WORDS: [&str; 15] = [
    "current_date",
    "current_time",
    "current_timestamp",
    "localtime",
    "localtimestamp",
    "now",
    "age",
    "clock_timestamp",
    "statement_timestamp",
    "transaction_timestamp",
    "getdate",
    "getutcdate",
    "sysdatetime",
    "sysutcdatetime",
    "sysdatetimeoffset",
];
const CLOCK_TEXTS: [&str; 4] = ["now", "today", "yesterday", "tomorrow"];

// The words of a period that is relative to today.
const RELATIVE_WORDS: [&str; 9] = ["today", "tonight", "yesterday", "tomorrow", "ago", "ytd", "mtd", "qtd", "wtd"];
const RELATIVE_TO: [&str; 11] =
    ["last", "this", "next", "previous", "prior", "past", "current", "coming", "upcoming", "latest", "recent"];
/// May stand between one of those and its time unit, as digits may.
const BETWEEN_WORDS: [&str; 41] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "twenty",
    "thirty",
    "sixty",
    "ninety",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "forty",
    "fifty",
    "seventy",
    "eighty",
    "hundred",
    "a",
    "an",
    "the",
    "of",
    "few",
    "couple",
    "several",
    "full",
    "whole",
    "complete",
    "calendar",
    "fiscal",
    "financial",
];
/// And the month names; all also with `s`.
const TIME_UNITS: [&str; 33] = [
    "minute",
    "hour",
    "day",
    "week",
    "weekend",
    "fortnight",
    "month",
    "quarter",
    "qtr",
    "year",
    "decade",
    "morning",
    "afternoon",
    "evening",
    "night",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "yr",
    "yrs",
    "mth",
    "mths",
    "wk",
    "wks",
    "fy",
    "h1",
    "h2",
    "q1",
    "q2",
    "q3",
    "q4",
];
const WEEKEND_DAYS: [&str; 2] = ["saturday", "sunday"];
/// Phrases that count up to today. "to date" also covers "year to date".
const UP_TO_NOW: [&[&str]; 8] = [
    &["so", "far"],
    &["as", "of", "now"],
    &["till", "now"],
    &["until", "now"],
    &["to", "date"],
    &["till", "date"],
    &["until", "date"],
    &["up", "to", "now"],
];
const WEEKDAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

// A date part that is compared keeps a period of its own (F-1).
/// Calls that are a date part by their name.
const PART_CALLS: [&str; 7] = ["year", "month", "quarter", "week", "day", "to_char", "format"];
/// Calls whose first word is the part.
const PART_OF_CALLS: [&str; 4] = ["extract", "date_part", "datepart", "datename"];
/// Year, month, quarter, week, day and day of year, with the short names of either database.
const DATE_PARTS: [&str; 30] = [
    "year",
    "years",
    "yr",
    "yrs",
    "yy",
    "yyyy",
    "isoyear",
    "month",
    "months",
    "mon",
    "mons",
    "m",
    "mm",
    "quarter",
    "qtr",
    "q",
    "qq",
    "week",
    "weeks",
    "wk",
    "ww",
    "isoweek",
    "iso_week",
    "isowk",
    "isoww",
    "day",
    "days",
    "d",
    "dd",
    "dayofyear",
];
const DAY_OF_YEAR: [&str; 3] = ["doy", "dy", "y"];
const YEARS: std::ops::RangeInclusive<i32> = 1900..=2099;

/// A saved query that answers a question: the SQL to guard and run, and for a template the first and last day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filled {
    pub sql: String,
    pub range: Option<(NaiveDate, NaiveDate)>,
}

/// The SQL to store for `question`, asked on `asked_on`: `sql` with `{from}`, `{to}` and `{next}` in place of the
/// dates of the question's period, or `sql` as it is. `Err` is why it cannot be saved.
pub fn stored_sql(kind: DbKind, question: &str, sql: &str, asked_on: NaiveDate) -> Result<String, &'static str> {
    if holds_mark(sql) {
        return Err("The SQL holds {from}, {to} or {next}, which saved queries use for dates.");
    }
    let dialect: &dyn Dialect = match kind {
        DbKind::Postgres => &PostgreSqlDialect {},
        DbKind::SqlServer => &MsSqlDialect {},
    };
    let tokens = Tokenizer::new(dialect, sql).tokenize_with_location().map_err(|_| "The SQL could not be read.")?;
    let words = words(question);
    // Another relative period beside the one of the dates would stay as it was on the day of the save.
    let alone = period(&words).filter(|p| {
        let mut outside = words.clone();
        outside.drain(p.at.clone());
        !names_relative_period(&outside)
    });
    if let Some(template) = alone.and_then(|p| template(sql, &tokens, p.form.dates(asked_on)?)) {
        return Ok(template);
    }
    let fixed = || tokens.iter().any(|t| text(&t.token).is_some_and(date_like) || year_of(&t.token).is_some());
    // A bracket or a comma of a number does not hide a period here.
    let bare: Vec<String> = words.iter().filter(|w| !matches!(w.as_str(), "(" | ")" | ",")).cloned().collect();
    let absolute = periods(&bare).iter().any(|p| matches!(p.form, Form::In(..)));
    if needs_today(question) && fixed()
        || absolute && tokens.iter().any(|t| clock(&t.token))
        || names_relative_period(&words) && !reads_clock(&tokens)
    {
        return Err(FIXED_DATES);
    }
    Ok(sql.to_string())
}

/// `month` or `year`, when the stored SQL is a template and the question has one period.
pub fn period_of(stored_sql: &str, question: &str) -> Option<&'static str> {
    if !is_template(stored_sql) {
        return None;
    }
    period(&words(question)).map(|p| p.form.unit())
}

/// Whether two saved rows, each `(question, stored_sql)`, are the same question, so that one replaces the other: the
/// same words, or the same words once a template's period is one mark.
pub fn same_key(a: (&str, &str), b: (&str, &str)) -> bool {
    words(a.0) == words(b.0) || key(words(a.0), is_template(a.1)) == key(words(b.0), is_template(b.1))
}

/// The saved query as an answer to `asked`; `None` when it is another question.
pub fn fill(saved_question: &str, stored_sql: &str, asked: &str, today: NaiveDate) -> Option<Filled> {
    let (saved, asked) = (words(saved_question), words(asked));
    if asked.is_empty() {
        return None;
    }
    if !is_template(stored_sql) {
        return (saved == asked).then(|| Filled { sql: stored_sql.to_string(), range: None });
    }
    let (of_saved, of_asked) = (period(&saved)?, period(&asked)?);
    if of_saved.form.unit() != of_asked.form.unit() || key(saved, true) != key(asked, true) {
        return None;
    }
    let dates = of_asked.form.dates(today)?;
    let sql = stored_sql
        .replace("{from}", &dates.from.to_string())
        .replace("{to}", &dates.to.to_string())
        .replace("{next}", &dates.next.to_string());
    Some(Filled { sql, range: Some((dates.from, dates.to)) })
}

fn is_template(stored_sql: &str) -> bool {
    stored_sql.contains("{from}")
}

/// `{`, then `from`, `to` or `next` in any case, then `}`, also with blanks inside.
fn holds_mark(sql: &str) -> bool {
    sql.split('{').skip(1).any(|rest| {
        rest.split_once('}')
            .is_some_and(|(name, _)| ["from", "to", "next"].iter().any(|mark| name.trim().eq_ignore_ascii_case(mark)))
    })
}

/// Lower case runs of letters and digits; every other sign that is not a blank is a word of its own, so a bracket is
/// one, and so is a comma between two digits. Other commas, quotes and the like only part words, and `. ? !` are
/// dropped at the end of the question.
fn words(question: &str) -> Vec<String> {
    let dropped = |c: char| c.is_whitespace() || ",;:\"'‘’“”".contains(c);
    let question = question.to_lowercase();
    let question = question.trim_end_matches(|c: char| dropped(c) || ".?!".contains(c));
    let mut words = Vec::new();
    let mut word = String::new();
    let mut before = ' ';
    let mut rest = question.chars().peekable();
    while let Some(c) = rest.next() {
        let decimal = c == ',' && before.is_numeric() && rest.peek().is_some_and(|next| next.is_numeric());
        before = c;
        if c.is_alphanumeric() {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if decimal || !dropped(c) {
            words.push(c.to_string());
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// Without hyphens, brackets and commas: none of them parts the words of a relative period.
fn joined(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).filter(|word| !matches!(*word, "-" | "(" | ")" | ",")).collect()
}

fn time_unit(word: &str) -> bool {
    let unit = |word: &str| TIME_UNITS.contains(&word) || WEEKEND_DAYS.contains(&word) || MONTH_NAMES.contains(&word);
    unit(word) || word.strip_suffix('s').is_some_and(unit)
}

/// Whether the words name a period that is counted from today: it can be fixed in SQL without a date or a year
/// (a month or week number, a day count), so it cannot be found there.
fn names_relative_period(words: &[String]) -> bool {
    let words = joined(words);
    let between = |word: &str| BETWEEN_WORDS.contains(&word) || word.bytes().all(|b| b.is_ascii_digit());
    let has_year = words.iter().any(|word| word.len() == 4 && is_year(word.as_bytes()));
    let month = |i: usize| {
        // "may" is mostly the verb.
        !has_year && MONTH_NAMES.contains(&words[i]) && (words[i] != "may" || i > 0 && words[i - 1] == "in")
    };
    UP_TO_NOW.iter().any(|phrase| words.windows(phrase.len()).any(|w| w == *phrase))
        || words.windows(2).any(|w| w[0] == "since" && WEEKDAYS.contains(&w[1]))
        || (0..words.len()).any(|i| {
            RELATIVE_WORDS.contains(&words[i])
                || month(i)
                || RELATIVE_TO.contains(&words[i])
                    && words[i + 1..].iter().find(|word| !between(word)).is_some_and(|word| time_unit(word))
        })
}

/// A clock word, where `now` and `age` count only as calls: a column of that name is no clock.
fn reads_clock(tokens: &[TokenWithSpan]) -> bool {
    let mut tokens = tokens.iter().map(|t| &t.token).filter(|t| !matches!(t, Token::Whitespace(_))).peekable();
    while let Some(token) = tokens.next() {
        let only_a_call =
            matches!(token, Token::Word(w) if w.value.eq_ignore_ascii_case("now") || w.value.eq_ignore_ascii_case("age"));
        if clock(token) && (!only_a_call || tokens.peek() == Some(&&Token::LParen)) {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy)]
enum Form {
    ThisMonth,
    LastMonth,
    ThisYear,
    LastYear,
    /// `in YYYY`, or with a month 1 to 12 `in {Month} YYYY`.
    In(i32, Option<u32>),
}

struct Dates {
    from: NaiveDate,
    to: NaiveDate,
    next: NaiveDate,
}

impl Form {
    fn unit(self) -> &'static str {
        match self {
            Form::ThisMonth | Form::LastMonth | Form::In(_, Some(_)) => "month",
            Form::ThisYear | Form::LastYear | Form::In(_, None) => "year",
        }
    }

    fn dates(self, today: NaiveDate) -> Option<Dates> {
        let this_month = today.with_day(1)?;
        let this_year = today.with_ordinal(1)?;
        let (from, length) = match self {
            Form::ThisMonth => (this_month, 1),
            Form::LastMonth => (this_month.checked_sub_months(Months::new(1))?, 1),
            Form::ThisYear => (this_year, 12),
            Form::LastYear => (this_year.checked_sub_months(Months::new(12))?, 12),
            Form::In(year, Some(month)) => (NaiveDate::from_ymd_opt(year, month, 1)?, 1),
            Form::In(year, None) => (NaiveDate::from_ymd_opt(year, 1, 1)?, 12),
        };
        let next = from.checked_add_months(Months::new(length))?;
        Some(Dates { from, to: next.checked_sub_days(Days::new(1))?, next })
    }
}

/// Where a period form stands in a question's words.
struct Period {
    at: Range<usize>,
    form: Form,
}

fn periods(words: &[String]) -> Vec<Period> {
    let word = |i: usize| words.get(i).map_or("", String::as_str);
    let year = |i: usize| {
        let digits = word(i);
        // "2026-03" or "2026/27" is not a year alone.
        let goes_on = matches!(word(i + 1), "-" | "/" | ".") && word(i + 2).starts_with(|c: char| c.is_ascii_digit());
        let four = digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()) && !goes_on;
        four.then(|| digits.parse().ok()).flatten().filter(|y| YEARS.contains(y))
    };
    let month = |i: usize| MONTH_NAMES.iter().position(|name| *name == word(i)).map(|n| n as u32 + 1);
    (0..words.len())
        .filter_map(|i| {
            let (length, form) = match (word(i), word(i + 1)) {
                ("this", "month") => (2, Form::ThisMonth),
                ("last", "month") => (2, Form::LastMonth),
                ("this", "year") => (2, Form::ThisYear),
                ("last", "year") => (2, Form::LastYear),
                ("in", _) => match (year(i + 1), month(i + 1), year(i + 2)) {
                    (Some(y), _, _) => (2, Form::In(y, None)),
                    (None, Some(m), Some(y)) => (3, Form::In(y, Some(m))),
                    _ => return None,
                },
                _ => return None,
            };
            Some(Period { at: i..i + length, form })
        })
        .collect()
}

/// The period of a question that holds exactly one.
fn period(words: &[String]) -> Option<Period> {
    let mut found = periods(words);
    if found.len() == 1 { found.pop() } else { None }
}

/// The words to compare. In a template the period words are one mark; no question's words can spell it.
fn key(mut words: Vec<String>, template: bool) -> Vec<String> {
    if let Some(p) = period(&words).filter(|_| template) {
        words.splice(p.at, [format!("{{{}}}", p.form.unit())]);
    }
    words
}

/// `sql` with the written texts equal to the three dates replaced by marks, when no other date or clock is left, no
/// year in a number, a name or a text, and no date part that is compared.
fn template(sql: &str, tokens: &[TokenWithSpan], dates: Dates) -> Option<String> {
    let marks = [(dates.from.to_string(), "{from}"), (dates.to.to_string(), "{to}"), (dates.next.to_string(), "{next}")];
    let mut replaced: Vec<(Range<usize>, &str)> = Vec::new();
    for t in tokens {
        if clock(&t.token) || year_of(&t.token).is_some() {
            return None;
        }
        if matches!(&t.token, Token::Word(name) if holds_period(&name.value)) {
            return None;
        }
        let Some(value) = text(&t.token) else { continue };
        let span = offset(sql, t.span.start)?..offset(sql, t.span.end)?;
        // Only the inside of the quotes is replaced. A text written with escapes stays, and counts as a date.
        let mark = marks.iter().find(|(date, _)| date == value).and_then(|(date, mark)| {
            let before = sql.get(span.clone())?.strip_suffix('\'')?.strip_suffix(date.as_str())?;
            matches!(before, "'" | "N'" | "n'" | "E'" | "e'").then(|| (span.start + before.len()..span.end - 1, *mark))
        });
        match mark {
            Some(found) => replaced.push(found),
            None if date_like(value) || holds_period(value) || short_month_and_digit(value) => return None,
            None => {}
        }
    }
    if compares_date_part(tokens) {
        return None;
    }
    let has = |wanted: &str| replaced.iter().any(|(_, mark)| *mark == wanted);
    if !has("{from}") || !(has("{to}") || has("{next}")) {
        return None;
    }
    let mut out = sql.to_string();
    for (range, mark) in replaced.into_iter().rev() {
        out.replace_range(range, mark);
    }
    Some(out)
}

/// The byte at a line and column of the tokenizer, which counts characters from 1.
fn offset(sql: &str, at: Location) -> Option<usize> {
    let line = usize::try_from(at.line).ok()?.checked_sub(1)?;
    let column = usize::try_from(at.column).ok()?.checked_sub(1)?;
    let start: usize = sql.split_inclusive('\n').take(line).map(str::len).sum();
    let rest = sql.get(start..)?;
    rest.char_indices().map(|(i, _)| i).chain([rest.len()]).nth(column).map(|i| start + i)
}

/// The value of a written text.
fn text(token: &Token) -> Option<&str> {
    match token {
        Token::SingleQuotedString(value)
        | Token::DoubleQuotedString(value)
        | Token::NationalStringLiteral(value)
        | Token::EscapedStringLiteral(value)
        | Token::UnicodeStringLiteral(value) => Some(value),
        Token::DollarQuotedString(quoted) => Some(&quoted.value),
        _ => None,
    }
}

/// A year of 1900 to 2099, written with 4 digits.
fn is_year(part: &[u8]) -> bool {
    part.len() == 4 && std::str::from_utf8(part).is_ok_and(|p| p.parse().is_ok_and(|year: i32| YEARS.contains(&year)))
}

/// A written text that a database could read as a date: it starts with a year, ends with one, or names a month.
fn date_like(value: &str) -> bool {
    let value = value.trim();
    let bytes = value.as_bytes();
    let separator = |b: &u8| matches!(b, b'-' | b'/' | b'.');
    let starts = bytes.split_at_checked(4).is_some_and(|(year, rest)| {
        is_year(year) && (rest.first().is_none_or(separator) || rest.len() >= 4 && rest[..4].iter().all(u8::is_ascii_digit))
    });
    let ends = bytes.len().checked_sub(4).is_some_and(|at| is_year(&bytes[at..]) && bytes[..at].last().is_some_and(separator));
    let lower = value.to_lowercase();
    let named = lower.split(|c: char| !c.is_alphabetic()).any(|word| MONTH_NAMES.contains(&word));
    starts || ends || named
}

/// `Nov 15 2026`, `01-Jan-26`.
fn short_month_and_digit(value: &str) -> bool {
    let lower = value.to_lowercase();
    lower.bytes().any(|b| b.is_ascii_digit())
        && lower
            .split(|c: char| !c.is_alphabetic())
            .any(|word| word == "sept" || MONTH_NAMES.iter().any(|name| word == &name[..3]))
}

/// A name or a text that names a period: a run of 4, 6 or 8 digits that starts with a year (`sales_2026`, `2026Q1`),
/// or `fy` and 2 digits, also with a sign between (`FY26`, `FY-26`).
fn holds_period(value: &str) -> bool {
    let year = |run: &str| matches!(run.len(), 4 | 6 | 8) && is_year(&run.as_bytes()[..4]);
    let lower = value.to_lowercase();
    lower.split(|c: char| !c.is_ascii_digit()).any(year)
        || lower.match_indices("fy").any(|(at, fy)| {
            let rest = lower[at + fy.len()..].trim_start_matches(|c: char| !c.is_alphanumeric());
            rest.bytes().take_while(u8::is_ascii_digit).count() == 2
        })
}

/// Whether a call of a date part is compared: `MONTH(d) = 3`, `3 < EXTRACT(MONTH FROM d)::int`, `day(d) IN (1, 2)`.
/// One that is only selected, grouped or ordered is not.
fn compares_date_part(tokens: &[TokenWithSpan]) -> bool {
    let tokens: Vec<&Token> = tokens.iter().map(|t| &t.token).filter(|t| !matches!(t, Token::Whitespace(_))).collect();
    let named = |token: Option<&&Token>, names: &[&str]| {
        let value = match token {
            Some(Token::Word(word)) => Some(word.value.as_str()),
            Some(token) => text(token),
            None => None,
        };
        value.is_some_and(|value| names.iter().any(|name| value.eq_ignore_ascii_case(name)))
    };
    (0..tokens.len()).any(|at| {
        let call = matches!(tokens[at], Token::Word(_)) && tokens.get(at + 1) == Some(&&Token::LParen);
        let part = || {
            named(tokens.get(at), &PART_CALLS)
                || named(tokens.get(at), &PART_OF_CALLS)
                    && (named(tokens.get(at + 2), &DATE_PARTS) || named(tokens.get(at + 2), &DAY_OF_YEAR))
        };
        call && part() && (compared_before(&tokens[..at]) || compared_after(&tokens[at + 1..]))
    })
}

fn comparison(token: &Token) -> bool {
    matches!(token, Token::Eq | Token::Neq | Token::Lt | Token::Gt | Token::LtEq | Token::GtEq)
}

/// Whether a comparison stands before a call, past its schema and any opening brackets.
fn compared_before(mut before: &[&Token]) -> bool {
    while let [rest @ .., Token::Word(_), Token::Period] = before {
        before = rest;
    }
    while let [rest @ .., Token::LParen] = before {
        before = rest;
    }
    before.last().is_some_and(|token| comparison(token))
}

/// Whether a comparison, `in`, `between`, `not` or `when` follows a call, which starts at its opening bracket, past
/// more closing brackets and a `::type`.
fn compared_after(call: &[&Token]) -> bool {
    let next_word = |token: &Token| {
        matches!(token, Token::Word(w) if w.quote_style.is_none()
            && ["in", "between", "not", "when"].iter().any(|word| w.value.eq_ignore_ascii_case(word)))
    };
    let mut at = closing(call);
    loop {
        match call.get(at) {
            Some(Token::RParen) => at += 1,
            Some(Token::DoubleColon) => {
                at += 1;
                // The type: its words and any bracketed length.
                while let Some(&token) = call.get(at) {
                    match token {
                        Token::Word(_) if !next_word(token) => at += 1,
                        Token::LParen => at += closing(&call[at..]),
                        _ => break,
                    }
                }
            }
            Some(&token) => return comparison(token) || next_word(token),
            None => return false,
        }
    }
}

/// How many tokens reach past the bracket that closes the first one.
fn closing(tokens: &[&Token]) -> usize {
    let mut depth = 0;
    for (at, token) in tokens.iter().enumerate() {
        match token {
            Token::LParen => depth += 1,
            Token::RParen if depth == 1 => return at + 1,
            Token::RParen => depth -= 1,
            _ => {}
        }
    }
    tokens.len()
}

/// The year a number stands for: 1900 to 2099, also in a day or month written as `yyyymmdd` or `yyyymm`.
fn year_of(token: &Token) -> Option<i32> {
    let Token::Number(digits, _) = token else { return None };
    let value: f64 = digits.parse().ok()?;
    if value.fract() != 0.0 {
        return None;
    }
    let value = value as i64;
    let month = |m: i64| (1..=12).contains(&m);
    let year = match value {
        190_001..=209_912 if month(value % 100) => value / 100,
        19_000_101..=20_991_231 if month(value / 100 % 100) && (1..=31).contains(&(value % 100)) => value / 10_000,
        _ => value,
    };
    i32::try_from(year).ok().filter(|y| YEARS.contains(y))
}

fn clock(token: &Token) -> bool {
    match token {
        Token::Word(word) => word.quote_style.is_none() && CLOCK_WORDS.iter().any(|c| word.value.eq_ignore_ascii_case(c)),
        _ => text(token).is_some_and(|value| CLOCK_TEXTS.iter().any(|c| value.trim().eq_ignore_ascii_case(c))),
    }
}
