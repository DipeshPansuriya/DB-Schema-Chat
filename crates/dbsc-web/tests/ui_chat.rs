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

#[test]
fn the_table_list_is_searchable_and_takes_one_to_four() {
    let body = function("tableChoice");
    assert!(APP_JS.contains("const CHOICE_MOST = 4;"));
    for words in [
        "'Or choose the tables'",
        "'Choose tables and ask again'",
        "'Find a table'",
        "'Ask with these tables'",
        "'No table matches.'",
        "'Choose up to 4 tables.'",
    ] {
        assert!(body.contains(words), "{words}");
    }
    assert!(body.contains("`Chosen: ${chosen.size} of ${CHOICE_MOST}`"));
    // Names as the server knows them, from the stored knowledge, excluded ones left out.
    assert!(body.contains("!t.excluded"));
    assert!(body.contains("`${t.schema}.${t.name}`"));
    assert!(body.contains("askWith("));
    // Nothing ticked: nothing to ask.
    assert!(body.contains("ask.disabled = !chosen.size"));
    // Only under asking back and under a draft.
    assert!(body.contains("answer.status === 'clarify'"));
}

#[test]
fn the_table_list_scrolls_in_its_box_and_not_sideways() {
    assert!(matches(r"\.choice-list \{[^}]*max-height: 50dvh[^}]*overflow-y: auto", APP_CSS));
    assert!(matches(r"\.choice-list \.check > span \{[^}]*min-width: 0[^}]*overflow-wrap: anywhere", APP_CSS));
}

#[test]
fn thumbs_send_the_rating_and_keep_its_state() {
    let body = function("thumbs");
    assert!(body.contains("/workspaces/${id}/conversations/${conversationId}/messages/${answer.messageId}/rating"));
    assert!(body.contains("'PUT'"));
    // A second press takes it back.
    assert!(body.contains("rating === value ? null : value"));
    // What came back with the chat is shown as pressed, and a screen reader hears the state and the words.
    assert!(body.contains("answer.rating"));
    assert!(body.contains("ariaPressed"));
    assert!(body.contains("role: 'status'"));
    for words in [
        "'Was this useful?'",
        "'Good'",
        "'Not good'",
        "'Marked good.'",
        "'Marked not good.'",
        "'Rating removed.'",
        "To get this answer again without the AI, press This is correct.",
        "Edit the SQL, or ask in other words.",
        "'Not saved. Try again.'",
    ] {
        assert!(body.contains(words), "{words}");
    }
    assert!(matches(r"\.rate button\[aria-pressed=true\] \{", APP_CSS));
}

#[test]
fn the_open_chat_can_be_renamed_in_place() {
    let body = function("chatTools");
    assert!(body.contains("api('PUT', `/workspaces/${id}/conversations/${cid}`, { title })"));
    assert!(body.contains("maxLength: 80"));
    assert!(body.contains("'Type a name.'"));
    assert!(body.contains("event.key === 'Escape'"));
    assert!(body.contains("rename.focus()"));
    for words in ["'Rename'", "'Save'", "'Cancel'", "'Chat name'"] {
        assert!(body.contains(words), "{words}");
    }
}

#[test]
fn a_pinned_chat_is_listed_first_and_the_list_stays_in_step() {
    let body = function("chatTools");
    assert!(body.contains("api('PUT', `/workspaces/${id}/conversations/${cid}`, { pinned: !"));
    assert!(body.contains("label: 'Pinned'"));
    assert!(body.contains("'Unpin'"));
    // Off without an open chat.
    assert!(body.contains("rename.disabled = pin.disabled = !cid"));
    // The list is read again after a change and after an answer, and shows the open chat.
    assert!(body.contains("api('GET', `/workspaces/${id}/conversations`)"));
    assert!(body.contains("pick.value = "));
    // What the server refuses (an 11th pin) is shown in its words.
    assert!(body.contains("error.message"));
    assert!(body.contains("return changed;"));
    assert!(matches(r"\.chat-head \{ flex-wrap: wrap", APP_CSS));
}

#[test]
fn asking_again_while_a_question_runs_says_to_wait() {
    let from = APP_JS.find("async function askAgain(").expect("askAgain");
    let body = &APP_JS[from..from + APP_JS[from..].find("send.requestSubmit();").expect("it sends")];
    assert!(matches(
        r"if \(action\.disabled\) \{\s*status\.replaceChildren\([^;]*'Wait for the running question to finish\.'",
        body
    ));
    // The line goes when the running question is answered.
    assert!(matches(r"done\(\);\s*status\.replaceChildren\(\);\s*show\(text, answer\)", APP_JS));
}
