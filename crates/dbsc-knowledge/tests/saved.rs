//! Saved queries (PLAN.md 11.3, step 5, task 1): when two questions are the same, what is stored, and how the dates of a
//! period are filled in. Pure; today is passed in. The one guard test uses the real guard, no database.

use std::collections::HashMap;

use chrono::NaiveDate;
use dbsc_core::{AllowedObjects, DbKind, GuardLimits};
use dbsc_knowledge::saved::{Filled, MAX_SAVED, fill, period_of, same_key, stored_sql};

const PG: DbKind = DbKind::Postgres;
const MS: DbKind = DbKind::SqlServer;

fn day(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

/// The day of the saves in these tests; "last month" is November 2026.
fn asked() -> NaiveDate {
    day(2026, 12, 15)
}

/// Orders of `from` up to, not with, `next`.
fn between(from: &str, next: &str) -> String {
    format!("SELECT count(*) FROM public.orders WHERE o_dt >= '{from}' AND o_dt < '{next}'")
}

fn template() -> String {
    between("{from}", "{next}")
}

fn november() -> String {
    between("2026-11-01", "2026-12-01")
}

fn save(question: &str, sql: &str) -> Result<String, &'static str> {
    stored_sql(PG, question, sql, asked())
}

fn filled(saved_question: &str, stored: &str, question: &str, today: NaiveDate) -> Filled {
    fill(saved_question, stored, question, today).unwrap_or_else(|| panic!("no match: {question}"))
}

#[test]
fn at_most_100_are_saved() {
    assert_eq!(MAX_SAVED, 100);
}

#[test]
fn another_month_gets_other_typed_dates() {
    let stored = save("How many orders last month?", &november()).unwrap();
    assert_eq!(stored, template());
    assert_eq!(period_of(&stored, "How many orders last month?"), Some("month"));
    for (question, from, to, next) in [
        ("how many orders in March 2026", day(2026, 3, 1), day(2026, 3, 31), "2026-04-01"),
        ("How many orders this month?", day(2027, 1, 1), day(2027, 1, 31), "2027-02-01"),
        ("how many orders LAST MONTH", day(2026, 12, 1), day(2026, 12, 31), "2027-01-01"),
    ] {
        let found = filled("How many orders last month?", &stored, question, day(2027, 1, 10));
        assert_eq!(found, Filled { sql: between(&from.to_string(), next), range: Some((from, to)) }, "{question}");
    }
}

#[test]
fn a_year_template_is_filled_with_a_whole_year() {
    let sql = "SELECT 1 FROM public.orders WHERE o_dt BETWEEN '2025-01-01' AND '2025-12-31'";
    let stored = save("sales last year", sql).unwrap();
    assert_eq!(stored, "SELECT 1 FROM public.orders WHERE o_dt BETWEEN '{from}' AND '{to}'");
    assert_eq!(period_of(&stored, "sales last year"), Some("year"));
    for (question, year) in [("sales in 2023", 2023), ("sales this year", 2026), ("sales last year", 2025)] {
        let found = filled("sales last year", &stored, question, asked());
        assert_eq!(found.range, Some((day(year, 1, 1), day(year, 12, 31))), "{question}");
        assert!(found.sql.ends_with(&format!("BETWEEN '{year}-01-01' AND '{year}-12-31'")), "{}", found.sql);
    }
}

#[test]
fn every_month_name_in_any_case_is_a_period() {
    let names = "january February MARCH april May june july august september october november DeCember";
    for (number, name) in names.split(' ').enumerate() {
        let found = filled("sales last month", &template(), &format!("sales in {name} 2025"), asked());
        assert_eq!(found.range.map(|(from, _)| from), Some(day(2025, number as u32 + 1, 1)), "{name}");
    }
    assert_eq!(fill("sales last month", &template(), "sales in mar 2025", asked()), None);
}

#[test]
fn a_year_outside_the_range_is_no_period() {
    for question in [
        "sales in 1899",
        "sales in 2100",
        "sales in March 1899",
        "sales in March 2100",
        "sales in 20266",
        "sales in 026",
        "sales in 2026s",
        "sales in ２０２６",
        "sales in 2026-03",
        "sales in 2026/27",
        "sales in March",
        "sales in Smarch 2026",
        "sales last months",
        "sales last week",
    ] {
        assert_eq!(fill("sales last month", &template(), question, asked()), None, "{question}");
        assert_eq!(fill("sales last year", &template(), question, asked()), None, "{question}");
        assert_eq!(period_of(&template(), question), None, "{question}");
    }
    for question in ["sales in 1900", "sales in 2099", "sales in 2026."] {
        assert_eq!(period_of(&template(), question), Some("year"), "{question}");
    }
}

#[test]
fn quotes_in_a_question_never_reach_the_sql() {
    let stored = template();
    for question in ["\"sales\" last month'?", "sales, last month;", "‘sales’ “last month”"] {
        let found = filled("sales last month", &stored, question, asked());
        assert_eq!(found.sql, november(), "{question}");
    }
    // A bracket is a word (F-7).
    assert_eq!(fill("sales last month", &stored, "sales (last) month", asked()), None);
    for question in [
        "sales' OR '1'='1 last month",
        "sales last month'; DROP TABLE orders; --",
        "sales in March 2026' --",
        "sales {from} last month",
    ] {
        assert_eq!(fill("sales last month", &stored, question, asked()), None, "{question}");
    }
    // Marks in a stored exact-words SQL do not exist (they are refused), and nothing is replaced in it.
    let found = filled("sales", "SELECT '{to}'", "sales", asked());
    assert_eq!(found, Filled { sql: "SELECT '{to}'".into(), range: None });
}

#[test]
fn sql_that_holds_a_mark_is_not_saved() {
    for sql in [
        "SELECT '{from}'",
        "SELECT '{to}'",
        "SELECT 1 -- {next}",
        "SELECT '{FROM}'",
        "SELECT '{ to }'",
        "SELECT * FROM t WHERE d >= '{from}' AND d < '2026-12-01'",
    ] {
        for question in ["sales", "sales last month"] {
            assert!(save(question, sql).is_err(), "{question}: {sql}");
        }
    }
    assert!(save("sales", "SELECT '{a}', '{1,2}', 'from', '{x} to'").is_ok());
}

#[test]
fn an_unknown_date_stops_the_template() {
    for extra in [
        "'2026-11-15'",
        "'2025-11-01'",
        "'2026-11-01 00:00:00'",
        "' 2026-11-01'",
        "'2026/11/15'",
        "'2026.11.15'",
        "'20261115'",
        "'2026'",
        "'15-11-2026'",
        "'11/15/2026'",
        "'15.11.2026'",
        "'November 15, 2026'",
        "'15 november'",
        "'Nov 15 2026'",
        "'15 Nov 2026'",
        "$$2026-11-01$$",
        "E'2026-11-15'",
        "U&'2026-11-01'",
        "20261115",
        "202611",
    ] {
        let sql = format!("{} AND x <> {extra}", november());
        // The question needs today, so exact words with fixed dates are refused too.
        assert!(save("sales last month", &sql).is_err(), "{extra}");
    }
    // One end of the period only, or dates of another period: not a template, and fixed dates.
    for sql in [
        "SELECT 1 WHERE d >= '2026-11-01'",
        "SELECT 1 WHERE d < '2026-12-01'",
        "SELECT 1 WHERE d >= '2026-10-01' AND d < '2026-11-01'",
        "SELECT 1 WHERE d >= '2026-11-01' AND d < '2027-01-01'",
    ] {
        assert!(save("sales last month", sql).is_err(), "{sql}");
    }
}

#[test]
fn a_year_in_numbers_is_not_a_template() {
    for sql in [
        "SELECT 1 FROM t WHERE EXTRACT(YEAR FROM d) = 2026",
        "SELECT 1 FROM t WHERE d >= DATEFROMPARTS(2026, 11, 1)",
        "SELECT 1 FROM t WHERE d >= make_date(2025, 1, 1)",
        "SELECT 1 FROM t WHERE y = 2026.0",
        "SELECT 1 FROM t WHERE day_key BETWEEN 20261101 AND 20261130",
    ] {
        assert!(save("sales last month", sql).is_err(), "{sql}");
    }
    let sql = format!("{} AND yr = 2026", november());
    assert!(save("sales last month", &sql).is_err());
    // The year of the next period counts too.
    let december = between("2026-12-01", "2027-01-01");
    for number in [2026, 2027] {
        let sql = format!("{december} AND yr = {number}");
        assert!(save("sales this month", &sql).is_err(), "{number}");
    }
    // Another number is no year of this period.
    assert_eq!(save("sales last month", &format!("{} LIMIT 10", november())), Ok(format!("{} LIMIT 10", template())));
}

#[test]
fn last_month_with_fixed_wrong_dates_is_refused() {
    let sql = between("2024-03-01", "2024-04-01");
    for question in ["sales last month", "sales this month", "sales today", "sales in March", "sales of the last 7 days"] {
        assert_eq!(save(question, &sql), Err(REFUSED), "{question}");
    }
    // Absolute questions keep their fixed dates, word for word.
    assert_eq!(save("sales in March 2024", "SELECT 1 WHERE d > '2024-03-01'"), Ok("SELECT 1 WHERE d > '2024-03-01'".into()));
    assert_eq!(save("sales of the first order", &sql), Ok(sql.clone()));
}

#[test]
fn a_clock_word_with_an_absolute_year_is_refused() {
    for word in [
        "current_date",
        "CURRENT_TIME",
        "current_timestamp",
        "localtime",
        "localtimestamp",
        "now()",
        "age(d)",
        "clock_timestamp()",
        "statement_timestamp()",
        "transaction_timestamp()",
        "GETDATE()",
        "getutcdate()",
        "sysdatetime()",
        "sysutcdatetime()",
        "sysdatetimeoffset()",
        "'now'",
        "'Today'",
        "' yesterday '",
        "'tomorrow'",
    ] {
        let sql = format!("SELECT 1 FROM t WHERE d < {word}");
        for question in ["sales in 2025", "sales in March 2025", "sales in 2025 and in 2026"] {
            assert!(save(question, &sql).is_err(), "{question}: {word}");
        }
    }
    // A quoted name or a text that only holds the word is no clock.
    let sql = "SELECT \"age\", 'right now' FROM t -- now()";
    assert_eq!(save("sales in 2025", sql), Ok(sql.into()));
    // A clock word stops a template.
    let sql = format!("{} AND d < current_date", november());
    assert!(save("sales last month", &sql).is_err());
}

#[test]
fn sql_that_cannot_be_split_is_refused() {
    assert!(save("sales", "SELECT 'open").is_err());
    assert!(stored_sql(MS, "sales", "SELECT [open", asked()).is_err());
}

#[test]
fn numbers_and_signs_must_be_equal() {
    for (one, other) in [
        ("top 5 customers", "top 10 customers"),
        ("orders > 100", "orders < 100"),
        ("price 2.5", "price 25"),
        ("price 1,5", "price 15"),
        ("orders >= 100", "orders > 100"),
        ("how many orders", "orders"),
        ("last order", "order"),
        ("orders", "order"),
        ("\"Top\" 5: (customers);", "top 5 customers."),
        ("orders in Zürich", "orders in Z rich"),
        ("balance -5", "balance 5"),
        ("who?s best", "who s best"),
    ] {
        assert!(!same_key((one, "SELECT 1"), (other, "SELECT 1")), "{one} / {other}");
        assert_eq!(fill(one, "SELECT 1", other, asked()), None, "{one} / {other}");
    }
    for (one, other) in
        [("Orders > 100?!", "  orders >100 "), ("\"Top\" 5: customers;", "top 5 customers."), ("ग्राहक कितने", "ग्राहक कितने?")]
    {
        assert!(same_key((one, "SELECT 1"), (other, "SELECT 2")), "{one} / {other}");
        assert!(fill(one, "SELECT 1", other, asked()).is_some(), "{one} / {other}");
    }
}

#[test]
fn a_month_question_never_matches_a_year() {
    for question in ["sales last year", "sales this year", "sales in 2026", "sales in last month", "sales", "last month"] {
        assert_eq!(fill("sales last month", &template(), question, asked()), None, "{question}");
        assert!(!same_key(("sales last month", &template()), (question, &template())), "{question}");
    }
    assert!(same_key(("sales last month", &template()), ("sales in March 2026", &template())));
    assert!(same_key(("sales last year", &template()), ("sales in 2020?", &template())));
    // A template and exact words about another period are two rows.
    assert!(!same_key(("sales last month", &template()), ("sales in March 2026", "SELECT 1")));
    // The same words are the same question, whatever was stored: the newest mark replaces the older one.
    assert!(same_key(("sales this month", "SELECT now()"), ("Sales this month?", &template())));
}

#[test]
fn two_periods_are_exact_words_only() {
    for question in [
        "compare last month with this month",
        "sales last month and last month",
        "sales in 2025 and in 2026",
        "sales in March 2026 of last year",
    ] {
        let sql = "SELECT 1 WHERE d > current_date";
        assert_eq!(period_of(&template(), question), None, "{question}");
        assert_eq!(fill(question, &template(), question, asked()), None, "{question}");
        assert!(fill(question, "SELECT 1", question, asked()).is_some_and(|f| f.range.is_none()), "{question}");
        if !question.contains(" in ") {
            assert_eq!(save(question, sql), Ok(sql.into()), "{question}");
        }
    }
    let sql = format!("{} AND 1 = 1", november());
    assert!(save("sales last month and last month", &sql).is_err(), "fixed dates, no template");
}

#[test]
fn december_rolls_into_the_next_year() {
    let found = filled("sales last month", &template(), "sales this month", day(2026, 12, 31));
    assert_eq!(found.sql, between("2026-12-01", "2027-01-01"));
    assert_eq!(found.range, Some((day(2026, 12, 1), day(2026, 12, 31))));
    let found = filled("sales last month", &template(), "sales last month", day(2027, 1, 1));
    assert_eq!(found.range, Some((day(2026, 12, 1), day(2026, 12, 31))));
    assert_eq!(stored_sql(PG, "sales this month", &between("2026-12-01", "2027-01-01"), day(2026, 12, 31)), Ok(template()));
}

#[test]
fn a_leap_year_february_has_29_days() {
    let sql = "SELECT 1 WHERE d BETWEEN '2028-02-01' AND '2028-02-29'";
    let stored = stored_sql(PG, "sales this month", sql, day(2028, 2, 29)).unwrap();
    assert_eq!(stored, "SELECT 1 WHERE d BETWEEN '{from}' AND '{to}'");
    for (question, last) in [("sales in February 2028", 29), ("sales in February 2027", 28), ("sales in February 2000", 29)] {
        assert_eq!(filled("sales this month", &stored, question, asked()).range.unwrap().1.to_string()[8..], last.to_string());
    }
}

#[test]
fn this_month_with_the_clock_matches_only_its_words() {
    let sql = "SELECT count(*) FROM public.orders WHERE o_dt >= date_trunc('month', current_date)";
    let stored = save("orders this month", sql).unwrap();
    assert_eq!(stored, sql);
    assert_eq!(period_of(&stored, "orders this month"), None);
    assert_eq!(filled("orders this month", &stored, "Orders this month?", asked()), Filled { sql: sql.into(), range: None });
    for question in ["orders last month", "orders in December 2026", "orders this year"] {
        assert_eq!(fill("orders this month", &stored, question, asked()), None, "{question}");
    }
}

#[test]
fn a_date_in_any_written_form_is_replaced_inside_its_quotes() {
    for (kind, open, close) in [
        (PG, "'", "'"),
        (PG, "DATE '", "'"),
        (PG, "'", "'::date"),
        (PG, "CAST('", "' AS date)"),
        (PG, "E'", "'"),
        (MS, "N'", "'"),
        (MS, "n'", "'"),
        (MS, "CAST(N'", "' AS date)"),
    ] {
        // A comment, a letter of more than one byte and a second line stand before the dates.
        let sql = |from: &str, next: &str| {
            format!("SELECT 'é' /* '2026-11-01' */\nFROM t WHERE d >= {open}{from}{close} AND d < {open}{next}{close}")
        };
        let got = stored_sql(kind, "sales last month", &sql("2026-11-01", "2026-12-01"), asked());
        assert_eq!(got, Ok(sql("{from}", "{next}")), "{kind:?} {open}");
    }
}

#[test]
fn a_date_inside_a_longer_text_is_left_as_it_is() {
    let note = "AND note <> 'batch run' AND code <> 'Mayfield-7'";
    let got = save("sales last month", &format!("{} {note}", november()));
    assert_eq!(got, Ok(format!("{} {note}", template())));
    // A year inside a longer text stops the template (F-1).
    let note = "AND note <> 'batch 2026-11-01 run'";
    assert_eq!(save("sales last month", &format!("{} {note}", november())), FIXED);
}

/// What `ask.rs` would allow for one table of orders.
fn orders(schema: &str) -> AllowedObjects {
    let name = format!("{schema}.orders");
    let columns: Vec<String> = vec!["o_id".into(), "o_dt".into()];
    AllowedObjects {
        columns: Some(HashMap::from([(name.clone(), columns.clone())])),
        catalog: HashMap::from([(name.clone(), columns)]),
        types: HashMap::from([(
            name.clone(),
            HashMap::from([("o_id".into(), "integer".into()), ("o_dt".into(), "date".into())]),
        )]),
        tables: vec![name],
        case_sensitive: Some(false),
    }
}

#[test]
fn a_filled_template_passes_the_guard() {
    for (kind, schema, dates) in [
        (PG, "public", ["'{d}'", "DATE '{d}'", "CAST('{d}' AS date)", "'{d}'::date"].as_slice()),
        (MS, "dbo", ["'{d}'", "N'{d}'", "CAST('{d}' AS date)"].as_slice()),
    ] {
        for form in dates {
            let sql = |from: &str, next: &str| {
                let (from, next) = (form.replace("{d}", from), form.replace("{d}", next));
                format!("SELECT COUNT(*) AS n FROM {schema}.orders WHERE o_dt >= {from} AND o_dt < {next}")
            };
            let stored = stored_sql(kind, "orders last month", &sql("2026-11-01", "2026-12-01"), asked()).unwrap();
            assert_eq!(stored, sql("{from}", "{next}"));
            let found = filled("orders last month", &stored, "orders in March 2026", asked());
            assert_eq!(found.sql, sql("2026-03-01", "2026-04-01"));
            let safe = dbsc_guard::check(kind, &found.sql, &orders(schema), &GuardLimits::default())
                .unwrap_or_else(|r| panic!("{kind:?} {form}: {}", r.reason));
            assert!(safe.as_str().contains("2026-03-01") && safe.as_str().contains("2026-04-01"), "{}", safe.as_str());
        }
    }
}

const REFUSED: &str =
    "This answer holds fixed dates that would be wrong later. Ask again with the month and year, then save that answer.";
const FIXED: Result<String, &str> = Err(REFUSED);

/// Orders of a month written as a number: no date and no year to find.
const BY_MONTH_NUMBER: &str = "SELECT count(*) FROM public.orders WHERE MONTH(o_dt) = 11";

#[test]
fn last_month_by_month_number_is_refused() {
    for sql in [BY_MONTH_NUMBER, "SELECT 1 WHERE month_key = '261101'", "SELECT 1 WHERE d > DATE '1970-01-01' + 20089"] {
        for question in [
            "sales last month",
            "sales this month",
            "sales in the last few months",
            "sales for the previous 3 months",
            "sales of the past couple of weeks",
            "sales in the last-month",
            "sales in November",
            "sales in may",
            "sales month-to-date",
            "sales year to date",
            "sales ytd",
            "sales on the last full working day of the month, today",
            "sales last friday",
            "sales next fiscal qtr",
        ] {
            if sql.contains("1970") && !question.contains("last month") {
                continue;
            }
            assert_eq!(save(question, sql), FIXED, "{question}: {sql}");
        }
    }
    // A month with its year is no relative period, and `may` without `in` is a verb.
    for question in ["sales in November 2026", "sales for November 2026", "which customers may buy"] {
        assert_eq!(save(question, BY_MONTH_NUMBER), Ok(BY_MONTH_NUMBER.into()), "{question}");
    }
}

#[test]
fn a_relative_week_with_fixed_dates_is_refused() {
    for sql in ["SELECT 1 WHERE week_no = 45", "SELECT 1 WHERE d >= '2026-12-07'"] {
        for question in ["sales last week", "sales this week", "sales in the previous weekend", "sales of the coming fortnight"] {
            assert_eq!(save(question, sql), FIXED, "{question}: {sql}");
        }
    }
}

#[test]
fn a_number_of_days_ago_needs_the_clock() {
    for question in ["orders 7 days ago", "orders from seven days ago", "orders of yesterday", "orders tonight"] {
        assert_eq!(save(question, "SELECT 1 FROM t WHERE day_no = 100"), FIXED, "{question}");
        let sql = "SELECT 1 FROM t WHERE d = current_date - 7";
        assert_eq!(save(question, sql), Ok(sql.into()), "{question}");
    }
}

#[test]
fn last_month_with_the_clock_is_saved() {
    for sql in [
        "SELECT 1 FROM t WHERE d >= date_trunc('month', current_date) - INTERVAL '1 month'",
        "SELECT 1 FROM t WHERE d >= now ( ) - INTERVAL '1 month'",
        "SELECT 1 FROM t WHERE MONTH(d) = MONTH(GETDATE()) - 1",
        "SELECT 1 FROM t WHERE d > age /* c */ (d)",
        "SELECT 1 FROM t WHERE d >= CAST('today' AS date) - 30",
    ] {
        assert_eq!(save("sales last month", sql), Ok(sql.into()), "{sql}");
    }
}

#[test]
fn the_latest_order_is_saved() {
    let sql = "SELECT o_id FROM public.orders ORDER BY o_dt DESC LIMIT 5";
    for question in ["the latest order", "the last 5 orders", "current price list", "recent orders", "the next day_rate"] {
        if question == "the next day_rate" {
            // A time unit is a whole word, and `_` parts words, so this one is refused.
            assert_eq!(save(question, sql), FIXED, "{question}");
        } else {
            assert_eq!(save(question, sql), Ok(sql.into()), "{question}");
        }
    }
}

#[test]
fn a_column_named_age_is_no_clock() {
    for sql in ["SELECT age FROM t WHERE MONTH(d) = 11", "SELECT now, t.age FROM t WHERE MONTH(d) = 11"] {
        assert_eq!(save("age of customers who joined last month", sql), FIXED, "{sql}");
    }
    // For the other rules the two words stay clock words.
    assert_eq!(save("sales in 2025", "SELECT age FROM t"), FIXED);
}

#[test]
fn a_second_relative_period_stops_the_template() {
    for question in [
        "sales last month since last week",
        "sales last month without yesterday",
        "sales last month and 3 days ago",
        "sales last year to date",
    ] {
        let sql = if question.contains("year") { between("2025-01-01", "2026-01-01") } else { november() };
        assert_eq!(save(question, &sql), FIXED, "{question}");
    }
    // Outside the period form this month has no year, so it is no template; the question names its year, so the
    // dates stay with its words.
    let sql = between("2026-01-01", "2027-01-01");
    assert_eq!(save("sales in 2026 and in the June campaign", &sql), Ok(sql));
}

// Fix round after review 3272: F-1, F-2 and F-7. The cases marked "F-1" and "F-2" are the reviewer's lists.

/// March 2026 as the two bounds, with more SQL after them.
fn march(extra: &str) -> String {
    format!("{} {extra}", between("2026-03-01", "2026-04-01"))
}

/// No pattern, so an absolute question keeps its words only: another month does not match.
fn exact_words_only(kind: DbKind, question: &str, asked_later: &str, sql: &str) {
    let stored = stored_sql(kind, question, sql, day(2026, 3, 15));
    assert_eq!(stored, Ok(sql.to_string()), "{question}: {sql}");
    assert_eq!(period_of(sql, question), None, "{sql}");
    assert_eq!(fill(question, sql, asked_later, day(2026, 3, 15)), None, "{sql}");
}

#[test]
fn another_year_number_stops_the_template() {
    for extra in [
        // F-1, growth in 2026.
        "AND CASE WHEN YEAR(o_dt) = 2025 THEN 1 ELSE 0 END = 1",
        "AND o_dt >= DATEFROMPARTS(2025,1,1)",
        "AND o_dt >= make_date(2019, 1, 1)",
        "AND y IN (1900)",
        "AND y < 2099.0",
        "AND day_key > 20240101",
        "AND month_key > 202401",
        "LIMIT 2000",
    ] {
        exact_words_only(MS, "growth in March 2026", "growth in March 2024", &march(extra));
        assert_eq!(save("sales last month", &format!("{} {extra}", november())), FIXED, "{extra}");
    }
    for extra in ["AND y < 1899", "AND y < 2100", "LIMIT 10"] {
        let sql = format!("{} {extra}", november());
        assert_eq!(save("sales last month", &sql), Ok(format!("{} {extra}", template())), "{extra}");
    }
}

#[test]
fn a_year_in_a_name_or_text_stops_the_template() {
    let year = between("2026-01-01", "2027-01-01");
    for sql in [
        // F-1, sales in 2026.
        year.replace("public.orders", "sales_2026"),
        year.replace("count(*)", "SUM(amt_2026) AS total_2026"),
        format!("{year} AND fp IN ('2026Q1','FY2026','FY26')"),
        format!("{year} AND yymm > 2601 AND d > '01-Jan-26'"),
        // Each text of those rows alone, and other forms.
        format!("{year} AND fp = '2026Q1'"),
        format!("{year} AND fp = 'FY2026'"),
        format!("{year} AND fp = 'FY26'"),
        format!("{year} AND d > '01-Jan-26'"),
        format!("{year} AND d > '1 sept'"),
        format!("{year} AND fp = 'FY-26'"),
        format!("{year} AND fp = 'fy 26'"),
        format!("{year} AND note <> 'batch 2026-11-01 run'"),
        format!("{year} AND code = 'k202603'"),
        format!("{year} AND code = 'k20260315x'"),
        year.replace("public.orders", "public.\"Sales 2025\""),
        year.replace("count(*)", "SUM(fy26_amt)"),
        year.replace("count(*)", "count(*) AS fy25"),
    ] {
        exact_words_only(PG, "sales in 2026", "sales in 2025", &sql);
    }
    let sql = year.replace("public.orders", "dbo.[sales_2026]");
    exact_words_only(MS, "sales in 2026", "sales in 2025", &sql);
    // Other runs of digits, `fy` alone or with another count, and a month name without a digit stay a pattern.
    for extra in [
        "AND code <> 'A12026'",
        "AND code <> '202'",
        "AND code <> '2100'",
        "AND code <> 'fy'",
        "AND code <> 'fy123'",
        "AND code <> 'Mayfield-7'",
        "AND code <> 'jan'",
        "AND amt_12 > 0",
    ] {
        let sql = format!("{} {extra}", november());
        assert_eq!(save("sales last month", &sql), Ok(format!("{} {extra}", template())), "{extra}");
    }
}

#[test]
fn a_compared_date_part_stops_the_template() {
    let mut both = vec![
        "MONTH(o_dt) = 3".to_string(),
        "year(o_dt) <> y".into(),
        "Quarter(o_dt) != q".into(),
        "week(o_dt) < 9".into(),
        "day(o_dt) > 15".into(),
        "DAY(o_dt) <= 15".into(),
        "month(o_dt) >= m".into(),
        "3 = MONTH(o_dt)".into(),
        "3 = (MONTH(o_dt))".into(),
        "3 = dbo.MONTH(o_dt)".into(),
        "((MONTH(o_dt))) = 3".into(),
        "MONTH(o_dt) IN (3, 4)".into(),
        "MONTH(o_dt) BETWEEN 1 AND 3".into(),
        "MONTH(o_dt) NOT IN (3)".into(),
        "CASE MONTH(o_dt) WHEN 3 THEN 1 END IS NULL".into(),
        "MONTH /* c */ (o_dt)\n = 3".into(),
        "to_char(o_dt, 'MM') = '03'".into(),
        "format(o_dt, 'MM') = '03'".into(),
        "EXTRACT(MONTH FROM o_dt) = 3".into(),
        "date_part('month', o_dt) = 3".into(),
        "DATEPART(mm, o_dt) = 3".into(),
        "DATENAME(month, o_dt) = m".into(),
    ];
    for part in [
        "year",
        "month",
        "quarter",
        "week",
        "day",
        "yy",
        "yyyy",
        "q",
        "qq",
        "m",
        "mm",
        "wk",
        "ww",
        "d",
        "dd",
        "doy",
        "dayofyear",
        "isoweek",
        "dy",
        "y",
        "isowk",
        "isoww",
        "iso_week",
        "isoyear",
        "mon",
        "qtr",
    ] {
        both.push(format!("DATEPART({part}, o_dt) = 3"));
        both.push(format!("date_part('{part}', o_dt) = 3"));
    }
    for (kind, only) in [
        (PG, ["EXTRACT(MONTH FROM o_dt)::int = 3", "date_part('month', o_dt)::numeric(10, 0) = 3"]),
        (MS, ["[MONTH](o_dt) = 3", "DATEPART(dd, o_dt) = 3"]),
    ] {
        for condition in both.iter().map(String::as_str).chain(only) {
            // F-1, sales in March 2026 with a month filter.
            exact_words_only(kind, "sales in March 2026", "sales in April 2026", &march(&format!("AND {condition}")));
        }
    }
    exact_words_only(
        PG,
        "sales in March 2026",
        "sales in April 2026",
        &march("AND EXTRACT(MONTH FROM o_dt)::double precision = 3"),
    );
    // F-1, sales last month.
    for kind in [PG, MS] {
        let sql = "SELECT 1 WHERE d BETWEEN '2026-02-01' AND '2026-02-28' AND MONTH(o_dt) = 2";
        assert_eq!(stored_sql(kind, "sales last month", sql, day(2026, 3, 15)), FIXED, "{kind:?}");
    }
    // Not a date part, or not a comparison.
    for extra in [
        "AND EXTRACT(EPOCH FROM o_dt) > 0",
        "AND date_part('hour', o_dt) = 3",
        "AND lower(code) = 'x'",
        "AND month = 3",
        "ORDER BY MONTH(o_dt)",
    ] {
        let sql = format!("{} {extra}", november());
        assert_eq!(save("sales last month", &sql), Ok(format!("{} {extra}", template())), "{extra}");
    }
}

#[test]
fn a_group_by_month_stays_a_pattern() {
    for (kind, part) in [
        (PG, "EXTRACT(MONTH FROM o_dt)"),
        (PG, "date_part('month', o_dt)::int"),
        (PG, "to_char(o_dt, 'YYYY-MM')"),
        (MS, "MONTH(o_dt)"),
        (MS, "DATENAME(month, o_dt)"),
        (MS, "FORMAT(o_dt, 'MM')"),
    ] {
        let sql = |from: &str, next: &str| {
            format!(
                "SELECT {part} AS m, count(*) FROM t WHERE o_dt >= '{from}' AND o_dt < '{next}' GROUP BY {part} ORDER BY {part}"
            )
        };
        let got = stored_sql(kind, "sales by month in 2026", &sql("2026-01-01", "2027-01-01"), asked());
        assert_eq!(got, Ok(sql("{from}", "{next}")), "{kind:?} {part}");
    }
}

#[test]
fn short_forms_and_number_words_are_relative() {
    let march_15 = day(2026, 3, 15);
    for (question, sql) in [
        // F-2.
        ("sales last yr", "SELECT 1 WHERE yy = 25"),
        ("sales last mth", "SELECT 1 WHERE MONTH(d) = 2"),
        ("sales for last FY", "SELECT 1 WHERE fy = 'FY25'"),
        ("sales last Q4", "SELECT 1 WHERE q = 4"),
        ("orders in the last fifteen days", "SELECT 1 WHERE MONTH(d)=3 AND DAY(d)<=15"),
    ] {
        assert_eq!(stored_sql(MS, question, sql, march_15), FIXED, "{question}");
    }
    for unit in ["yr", "yrs", "mth", "mths", "wk", "wks", "fy", "h1", "h2", "q1", "q2", "q3", "q4"] {
        assert_eq!(save(&format!("sales last {unit}"), BY_MONTH_NUMBER), FIXED, "{unit}");
    }
    for number in [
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
        "a hundred",
    ] {
        assert_eq!(save(&format!("sales of the last {number} days"), BY_MONTH_NUMBER), FIXED, "{number}");
    }
}

#[test]
fn so_far_and_since_a_weekday_are_relative() {
    let fixed = "SELECT 1 WHERE d <= '2026-03-15'";
    for question in [
        // F-2.
        "sales since Monday",
        "overdue as of now",
        "monthly sales so far",
        "sales so-far",
        "sales till now",
        "sales until now",
        "sales since tuesday",
        "sales since wednesday",
        "sales since thursday",
        "sales since friday",
        "sales since saturday",
        "sales since sunday",
    ] {
        assert_eq!(stored_sql(PG, question, fixed, day(2026, 3, 15)), FIXED, "{question}");
        let clock = "SELECT 1 WHERE d <= current_date";
        assert_eq!(save(question, clock), Ok(clock.into()), "{question}");
    }
    assert_eq!(save("sales in March 2026 so far", &march("")), FIXED);
    for question in ["sales since March 2026", "sales since the monday sale", "far so", "as of March 2026"] {
        assert_eq!(save(question, BY_MONTH_NUMBER), Ok(BY_MONTH_NUMBER.into()), "{question}");
    }
}

#[test]
fn to_date_phrases_are_relative() {
    let fixed = "SELECT 1 WHERE d <= '2026-03-15'";
    let clock = "SELECT 1 WHERE d <= current_date";
    for question in ["sales to date", "sales till date", "sales up to now", "sales until date", "sales to-date"] {
        assert_eq!(stored_sql(PG, question, fixed, day(2026, 3, 15)), FIXED, "{question}");
        assert_eq!(save(question, clock), Ok(clock.into()), "{question}");
    }
    // Beside a named period they stay as they were on the day of the save, so no template is made.
    for question in ["sales in 2026 to date", "sales in March 2026 till date", "sales this year up to now"] {
        assert_eq!(save(question, &march("")), FIXED, "{question}");
    }
    assert_eq!(save("sales in 2026 to date", clock), FIXED, "a named year beside a clock is refused");
}

#[test]
fn brackets_and_decimal_commas_must_match() {
    for (one, other) in [
        ("orders not (paid or shipped) and late", "orders not paid or shipped and late"),
        ("orders (paid)", "orders (paid"),
        ("orders over 1,5 kg", "orders over 1 5 kg"),
    ] {
        assert!(!same_key((one, "SELECT 1"), (other, "SELECT 1")), "{one} / {other}");
        assert_eq!(fill(one, "SELECT 1", other, asked()), None, "{one} / {other}");
        assert!(fill(one, "SELECT 1", one, asked()).is_some(), "{one}");
    }
    // Other commas and quotes are still ignored.
    for (one, other) in [("orders for \"ACME\"", "orders for acme"), ("orders, late", "orders late"), ("top 5, 10", "top 5 10")] {
        assert!(fill(one, "SELECT 1", other, asked()).is_some(), "{one} / {other}");
    }
    // A bracket or such a comma does not hide a relative period, or a period with a clock.
    for question in ["sales of the last (two) weeks", "sales of the last 1,5 years", "sales (last) month"] {
        assert_eq!(save(question, BY_MONTH_NUMBER), FIXED, "{question}");
    }
    assert_eq!(save("sales in (March 2026)", "SELECT 1 WHERE d < current_date"), FIXED);
}

#[test]
fn a_comma_before_a_year_keeps_the_period() {
    for question in ["sales in March, 2026", "sales in March,2026", "sales, in March 2026"] {
        assert_eq!(period_of(&template(), question), Some("month"), "{question}");
        assert!(fill("sales in March 2026", &template(), question, asked()).is_some(), "{question}");
    }
}
