//! The answer card and what belongs to it (docs/NEW-LOOK.md, lane C).

#[path = "common/screen.rs"]
mod screen;

use dbsc_web::{APP_CSS, APP_JS};
use screen::{has, matches, part};

/// One function of the served script, up to its closing brace.
fn function(name: &str) -> &'static str {
    let start = APP_JS.find(&format!("function {name}(")).unwrap_or_else(|| panic!("no function {name}"));
    let length = APP_JS[start..].find("\n}\n").unwrap_or_else(|| panic!("{name} does not end"));
    &APP_JS[start..start + length]
}

#[test]
fn the_waiting_screen_names_each_stage() {
    has(&[
        "el('span', {}, 'Starting...')",
        "`Waiting: the AI is answering another question... ${p.seconds} s`",
        "`Reading your question... ${p.seconds} s`",
        "`Writing the query... ${p.seconds} s, ${p.chars} characters so far`",
        "`Trying another way... ${p.seconds} s`",
        "`Running the query... ${p.seconds} s`",
        "`Usually about ${p.typicalSeconds} s on this computer.`",
        "`Usually about ${p.typicalSeconds} s.`",
    ]);
    assert!(matches(r"usual\.hidden = !\(p\.typicalSeconds > 0\)", APP_JS));
    assert!(!APP_JS.contains("Writing and checking the query..."));
}

/// The narrowed promise, PLAN.md "After 11.7", option 1.
#[test]
fn a_free_answer_is_a_draft() {
    has(&[
        // A saved answer is not free: it gets none of the draft texts.
        "const free = answer.model !== 'saved';",
        "free && answer.status === 'answered' ? ['Draft', 'warn']",
        "if (free) reply.append(el('p', { className: 'muted' },",
        "'Draft from a small AI on this computer. It is often wrong. Have the SQL checked before you use the numbers.'",
        "'Draft from a small AI on another computer. It is often wrong. Have the SQL checked before you use the numbers.'",
        "if (free && hard.test(asked)) reply.append(callout('warn',",
        "'Questions like this are usually answered wrongly here. Ask someone who knows the data.'",
        // Whole words of the question, with the question a reply answers.
        r"const hard = /\b(compare|growth|running|rank|never|without)\b/i;",
        "const asked = replyTo ? `${before} ${userText}` : userText;",
        "`Written by ${from.model} at ${from.to}. Check the SQL and the numbers before using them.`",
    ]);
    assert!(!APP_JS.contains("Written by a small AI"));
}

/// Saved queries, PLAN.md step 5 task 3: the button, its two texts, no button on a saved answer.
#[test]
fn this_is_correct_is_on_a_result_that_ran() {
    has(&[
        "form('This is correct'",
        "'Saved. The same question is now answered without the AI.'",
        "'To save a question, ask it in a new chat.'",
        "if (answer.model === 'saved' || !answer.columns?.length) return null;",
        "correct(id, result, first, sql)",
        "badge('Saved answer'",
    ]);
}

#[test]
fn after_a_save_the_button_stays_off_and_the_link_has_the_focus() {
    has(&[
        "action.textContent = 'Saved';",
        "action.disabled = spent;",
        "replaced ? 'Saved. It replaced an older saved question.'",
    ]);
    assert!(matches(r"'See saved questions'\);[\s\S]{0,300}link\.focus\(\);", APP_JS));
}

#[test]
fn notes3292_run_this_sql_has_a_cancel() {
    // The same button, signal and outcome as the Cancel of a question: a dropped call, then "Cancelled.".
    let run = &APP_JS[APP_JS.find("button('Run this SQL'").unwrap()
        ..APP_JS.find("return el('details', { className: 'sql' }, el('summary', {}, 'Show SQL')").unwrap()];
    for text in [
        "const cancel = new AbortController();",
        "button('Cancel', 'small', null, () => cancel.abort())",
        "api('POST', `/workspaces/${id}/run`, { messageId: answer.messageId, sql }, cancel.signal)",
        "cancel.signal.aborted ? el('p', { className: 'muted' }, 'Cancelled.') : formError(error)",
    ] {
        assert!(run.contains(text), "{text}");
    }
    // Cancel stays above the fixed question box.
    assert!(run.contains("after.scrollIntoView({ block: 'nearest' });"));
}

#[test]
fn notes3292_the_usual_line_hides_once_the_time_is_passed() {
    assert!(APP_JS.contains("usual.hidden = !(p.typicalSeconds > 0) || p.seconds > p.typicalSeconds;"));
}

#[test]
fn e2e3387_a_saved_answer_has_one_badge_and_no_assumed_heading() {
    for text in [
        "const checked = !free && answer.status === 'answered';",
        "!checked && badge(label, tone)",
        "!free && badge('Saved answer', checked ? 'good' : 'accent')",
        // The line about the saved query is not something the AI assumed.
        "free && el('strong', {}, 'Assumed')",
    ] {
        assert!(APP_JS.contains(text), "{text}");
    }
}

#[test]
fn a_narrow_window_wraps_a_wide_value() {
    assert!(matches(r"@media \(max-width: 48rem\)[\s\S]*\.result td \{[^}]*overflow-wrap: anywhere", APP_CSS));
}

#[test]
fn nc_sql_that_is_not_run_has_no_run_no_result_and_no_save() {
    has(&[
        "not_run: ['Draft, not run', 'warn']",
        "'Not run: this workspace has no database connection.'",
        // No Run button without a connection; the SQL is open and can be copied.
        "const noRun = !workspace.hasConnection;",
        "!noRun && run, toggle, copyButton(() => editor.value)",
        "block.open = answer.status === 'not_run';",
    ]);
    // The result table needs columns, and a not run answer has none; so has the save.
    assert!(part("function resultTable(", "function outcome(").contains("if (!answer.columns?.length) return null;"));
}

#[test]
fn v3_an_answer_names_the_tables_and_columns_of_its_sql() {
    has(&[
        "function namedInSql(sql, doc)",
        "'Used in this answer'",
        "'Columns named in this SQL'",
        "'All columns'",
        "'Not in the stored tables any more.'",
        "usedInAnswer(id, () => editor.value, workspace, known, () =>",
    ]);
}

#[test]
fn v4_a_description_is_edited_in_the_answer_and_the_question_asked_again() {
    has(&[
        "button('Edit', 'ghost small', 'edit', open)",
        "'Saved. The next question uses it.'",
        "button('Ask again', 'small', null, () => askAgain(asked))",
        "'A saved answer does not change. To get a new one, delete it under Saved and ask again.'",
        "'This was changed somewhere else. Close the table, open it and try again.'",
        "error.code === 'STALE' ? new Error(changedElsewhere)",
    ]);
    // One text changes in a document read just now, and it is a person's.
    let save = part("function saveMeaning(", "function described(");
    for text in ["api('GET', `/workspaces/${id}/knowledge`)", "target.origin = 'user';", "{ version, doc }"] {
        assert!(save.contains(text), "{text}");
    }
}

#[test]
fn v6_a_name_in_an_answer_says_its_source() {
    has(&["sourceLabel(origin(), item.meaning, workspace, item.file)"]);
}

#[test]
fn v7_a_join_can_be_marked_wrong_from_an_answer() {
    has(&["'Not used in questions'"]);
    // One join changes in a document read just now; a refusal leaves the box as it was.
    let save = part("function saveJoin(", "function described(");
    for text in [
        "api('GET', `/workspaces/${id}/knowledge`)",
        "target.excluded = excluded;",
        "{ version, doc }",
        "error.code === 'STALE' ? new Error(changedElsewhere)",
    ] {
        assert!(save.contains(text), "{text}");
    }
    let answer = part("function usedInAnswer(", "async function ask(");
    assert!(answer.contains("check('This join is wrong', j.excluded)"));
    assert!(answer.contains("box.checked = !box.checked;"));
}

#[test]
fn long_trailing_zeros_are_left_out_and_the_exact_value_stays() {
    assert!(APP_JS.contains(r"const LONG_ZEROS = /^(-?\d+)\.(\d*[1-9])?0{6,}$/;"));
    assert!(APP_JS.contains("title: exact"));
    assert!(APP_JS.contains("'no data'"));
}

#[test]
fn a_draft_not_run_shows_the_checked_sql() {
    // Shown, edited and copied from one place: the checked text, or the model's own for an older answer.
    let block = part("const sqlBlock = ", "const chooseTables = ");
    // An answer that ran carries the checked text too, and still shows the model's.
    assert!(block.contains("const shown = answer.status === 'not_run' ? answer.checkedSql ?? answer.sql : answer.sql;"));
    assert!(block.contains("el('pre', {}, highlight(shown))"));
    assert!(block.contains("value: shown,"));
    assert!(!block.contains("highlight(answer.sql)"));
    assert!(block.contains("copyButton(() => editor.value)"));
}

#[test]
fn a_very_long_sql_text_is_not_read_for_names() {
    has(&["const longestNamedSql = 20000;", "'This SQL is too long to list its names.'"]);
    // The length is looked at before the text is read.
    let draw = part("function usedInAnswer(", "async function ask(");
    let limit = draw.find("text.length > longestNamedSql").expect("the limit");
    assert!(limit < draw.find("namedInSql(text, known.doc)").expect("the reading"));
}

#[test]
fn the_used_list_follows_the_sql_while_it_is_edited() {
    // Typing is the only way the text of a card changes, and "Run this SQL" does not wait for "Done".
    let block = part("const sqlBlock = ", "const chooseTables = ");
    assert!(block.contains("editor.addEventListener('input', reread);"));
    // An unchanged list is not drawn again, so that a panel opened under it stays open.
    let list = part("function usedInAnswer(", "async function ask(");
    assert!(list.contains("if (key === drawn) return;"));
}

#[test]
fn a_draft_says_that_the_row_limit_is_added_when_it_runs() {
    // The checked text has no limit of its own: the app stops reading at the row limit of the workspace.
    has(&["'The row limit is applied when the app runs the SQL. It is not part of this text.'"]);
}

#[test]
fn the_read_from_line_is_not_shown_over_the_run_of_an_edited_sql() {
    // "Read from" names the tables of the answer's own SQL, and the answer of a run does not name them.
    let show = part("const chooseTables = ", "return { turn, details: panel };");
    assert!(show.contains("const lead = text && el('p', { className: 'lead' }, text);"));
    assert!(show.contains("const ran = edited => { if (text.startsWith('Read from:')) lead.hidden = edited; };"));
    assert!(show.contains("sqlBlock(answer, after, first, () => redraw(), ran, link)"));
    // Told before the request, so that the old line is not left over an error or the new rows.
    let block = part("const sqlBlock = ", "const chooseTables = ");
    assert!(block.contains("const asShown = editor.value;"));
    let told = block.find("ran(editor.value !== asShown);").expect("told");
    assert!(told < block.find("await api('POST', `/workspaces/${id}/run`").expect("the run"));
}

#[test]
fn the_line_is_muted_text_that_follows_an_edit_and_stays_off_a_refused_answer() {
    assert!(APP_JS.contains("function sqlMeaning({ answer, sql, known })"));
    assert!(APP_JS.contains("className: 'muted sql-meaning'"));
    assert!(APP_JS.contains("`What the SQL does: ${text}.`"));
    assert!(APP_JS.contains("['blocked', 'failed', 'cannot_answer'].includes(answer.status)"));
    assert!(APP_CSS.contains(".sql-meaning"));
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
