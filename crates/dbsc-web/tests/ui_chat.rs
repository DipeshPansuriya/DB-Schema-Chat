//! Rules of the chat screen's extra help (docs/DESIGN.md, "More help for the user"), over what the binary serves.

use dbsc_web::{APP_CSS, APP_JS};
use regex::Regex;

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).unwrap().is_match(text)
}

/// The text of one top-level function of the script, up to the next line that closes it.
fn function(name: &str) -> &'static str {
    let start = APP_JS.find(&format!("function {name}(")).unwrap_or_else(|| panic!("no function {name}"));
    let length = APP_JS[start..].find("\n}\n").unwrap_or_else(|| panic!("{name} does not end"));
    &APP_JS[start..start + length]
}

#[test]
fn starter_questions_are_saved_first_and_at_most_six() {
    let body = function("starters");
    assert!(body.contains("!q.problem"));
    assert!(body.contains(".slice(0, STARTER_SAVED)"));
    assert!(body.contains(".slice(0, STARTER_MOST - mine.length)"));
    assert!(APP_JS.contains("const STARTER_SAVED = 3;"));
    assert!(APP_JS.contains("const STARTER_MOST = 6;"));
    // Saved ones are marked in words, made ones have their own heading.
    assert!(body.contains("'Checked questions'"));
    assert!(body.contains("'Try these'"));
}

#[test]
fn a_made_question_needs_its_table_and_column_in_use() {
    assert!(APP_JS.contains("const STARTER_SHAPES = ["));
    let body = function("starterMade");
    assert!(body.contains("!t.excluded"));
    assert!(body.contains("!c.excluded"));
    // A shape that needs a column is left out of a table without one.
    assert!(body.contains("if (shape.column && !column) continue;"));
    // Newest needs a date, counting per value needs stored values.
    assert!(matches(r"column: c => STARTER_DATE\.test\(c\.type", APP_JS));
    assert!(matches(r"column: c => Object\.keys\(c\.values", APP_JS));
}

#[test]
fn a_starter_question_fills_the_box_and_does_not_send() {
    let body = function("starters");
    assert!(body.contains("pick(text)"));
    assert!(!body.contains("requestSubmit"));
    assert!(!body.contains("api("));
}
