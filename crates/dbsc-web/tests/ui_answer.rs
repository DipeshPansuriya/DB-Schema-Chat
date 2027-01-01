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
        "free && answer.status === 'answered' ? ['Draft: check before you use the numbers', 'warn']",
        // The long form of the note, the last lines of Details; the mark stays on the card.
        // Straight in "About this answer", in no fold that can be closed.
        "if (free) panel.append(el('section', {}, el('p', { className: 'muted small' },",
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
    has(&["'See saved questions'"]);
    assert!(matches(r"const link = savedLink\(\);[\s\S]{0,300}link\.focus\(\);", APP_JS));
}

#[test]
fn notes3292_run_this_sql_has_a_cancel() {
    // The same button, signal and outcome as the Cancel of a question: a dropped call, then "Cancelled.".
    let run = part("button('Run this SQL'", "return { node: el('section', { className: 'sql' }");
    for text in [
        "const go = async (fromCard, quiet, cancel = new AbortController()) => {",
        "button('Cancel', 'small', null, () => cancel.abort())",
        "api('POST', `/workspaces/${id}/run`, { messageId: answer.messageId, sql }, cancel.signal)",
        "cancel.signal.aborted ? el('p', { className: 'muted' }, 'Cancelled.') : formError(error)",
    ] {
        assert!(run.contains(text), "{text}");
    }
    // Cancel stays above the fixed question box.
    assert!(run.contains("(fromCard ? after : status).scrollIntoView({ block: 'nearest' });"));
}

#[test]
fn notes3292_the_usual_line_hides_once_the_time_is_passed() {
    assert!(APP_JS.contains("usual.hidden = !(p.typicalSeconds > 0) || p.seconds > p.typicalSeconds;"));
}

#[test]
fn e2e3387_a_saved_answer_has_one_badge_and_no_assumed_heading() {
    for text in [
        "const checked = !free && answer.status === 'answered';",
        "if (!checked) reply.append(badge(label, tone));",
        "if (!free) reply.append(checked ? '' : ' ', badge('Saved answer', checked ? 'good' : 'accent'));",
        // The line about the saved query is not something the AI assumed.
        "el('h3', {}, free ? 'Assumed' : 'About this query')",
        "if (assumed && free) {",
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
        "not_run: ['Draft: not run', 'warn']",
        "'Not run: this workspace has no database connection.'",
        // No Run button without a connection; the SQL is on the card and can be copied.
        "const noRun = !workspace.hasConnection;",
        "sqlCopy(() => editor.value), toggle, !noRun && run",
        "if (block.onCard) reply.append(block.onCard, readOnlyAdvice());",
        "const onCard = answer.status === 'not_run' ? el('pre', {}, highlight(shown)) : null;",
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
    assert!(block.contains("sqlCopy(() => editor.value)"));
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
    let show = part("const chooseTables = ", "return { turn, details: panel, rerun };");
    assert!(show.contains("const lead = text && el('p', { className: 'said' }, text);"));
    assert!(show.contains("const ran = edited => { if (text.startsWith('Read from:')) lead.hidden = edited; };"));
    assert!(show.contains("sqlBlock(answer, first, () => redraw(), ran, link, { after, runSlot, results })"));
    // Told before the request, so that the old line is not left over an error or the new rows.
    let block = part("const sqlBlock = ", "const chooseTables = ");
    assert!(block.contains("const asShown = editor.value;"));
    let told = block.find("ran(editor.value !== asShown);").expect("told");
    assert!(told < block.find("await api('POST', `/workspaces/${id}/run`").expect("the run"));
}

#[test]
fn the_line_is_muted_text_that_follows_an_edit_and_stays_off_a_refused_answer() {
    assert!(APP_JS.contains("function sqlMeaning({ answer, sql, known })"));
    assert!(APP_JS.contains("el('p', { className: 'sql-meaning' })"));
    // It is read first in Details, before any SQL.
    assert!(APP_JS.contains("el('h3', {}, 'What this answer used'), meaning ?? '', used"));
    assert!(APP_JS.contains("`${text[0].toUpperCase()}${text.slice(1)}.`"));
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

/// docs/NEW-LOOK.md 3.4: the result, one plain line, quiet tabs and thumbs on the card; the rest in Details.
#[test]
fn the_card_is_short_and_the_rest_stands_in_details() {
    let card = part("function answerCard(", "return { turn, details: panel, rerun };");
    let order = ["reply.append(after);", "reply.append(lead);", "el('div', { className: 'links' }, tabs, opener, rating)"];
    let at: Vec<usize> = order.iter().map(|text| card.find(text).unwrap_or_else(|| panic!("{text}"))).collect();
    assert!(at.is_sorted(), "{at:?}");
    for text in [
        // The SQL, the tables it used, the table choice and what keeps the result are Details, not the card.
        "panel.append(about, assumed ?? '', choice ? el('section', {}, choice) : '', keep, elsewhere, block.node);",
        "keep.append(el('summary', {}, el('h3', {}, 'Keep the result')), keepRows);",
        "opener.dataset.open = 'details';",
        "button('See what was assumed'",
        "const facts = modelFacts(answer.details);",
    ] {
        assert!(card.contains(text), "{text}");
    }
    has(&["el('div', { className: 'bubble' }", "el('span', { className: 'avatar', ariaHidden: 'true' }"]);
}

#[test]
fn a_reopened_chat_offers_the_run_on_the_card() {
    has(&[
        "'Results are not stored. Run the SQL to see them again.'",
        "const showResult = () => button('Show the result', 'primary', 'play', () => block.go(true));",
        "info('Results are not stored. Run the SQL to see them again.')",
    ]);
}

#[test]
fn a_question_saved_from_this_page_is_not_offered_to_save_again() {
    let save = part("function correct(", "function stageText(");
    for text in ["savedHere.has(key)", "savedHere.add(key)", "'Saved. '", "className = 'ghost'"] {
        assert!(save.contains(text), "{text}");
    }
}

/// Words first: the SQL stands folded at the end of Details, with "Edit and run" and "Copy SQL" inside it.
#[test]
fn the_sql_is_folded_under_show_sql() {
    let block = part("const sqlBlock = ", "const chooseTables = ");
    assert!(block.contains("el('details', { className: 'showsql' }, el('summary', {}, 'Show SQL'), view, editor, links,"));
    assert!(!block.contains("showsql.open"));
}

#[test]
fn the_shown_sql_says_in_sight_to_run_it_with_an_account_that_can_only_read() {
    has(&[
        "const readOnlyAdvice = () => el('p', { className: 'muted small' }, 'Check the SQL, then run it with an account that can only read.');",
        // Inside "Show SQL", and right under the SQL that a draft that is not run shows on the card.
        "readOnlyAdvice(), status)",
        "if (block.onCard) reply.append(block.onCard, readOnlyAdvice());",
    ]);
    assert!(!APP_JS.contains("info('Check the SQL, then run it"));
}

/// One row and one column holding a number is said large; the table stays in Details.
#[test]
fn an_answer_that_is_one_number_is_said_large() {
    let script = format!(
        "{}\n{}\n}}\nconst of = (type, rows, truncated) => oneNumber({{ columns: [{{ name: 'n', type }}], rows, truncated }});\n\
         process.stdout.write(JSON.stringify([of('bigint', [['42']]), of('', [['1.50']]), of('text', [['Pune']]),\n\
           of('bigint', [[null]]), of('bigint', [['1'], ['2']]), of('bigint', [['1']], true),\n\
           oneNumber({{ columns: [{{ name: 'a' }}, {{ name: 'b' }}], rows: [['1', '2']] }})]));",
        APP_JS.lines().find(|line| line.starts_with("const numeric")).expect("types of number"),
        function("oneNumber"),
    );
    let mut node = std::process::Command::new("node")
        .arg("-")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("node is needed to run the screen's script");
    std::io::Write::write_all(&mut node.stdin.take().expect("stdin"), script.as_bytes()).expect("script sent");
    let out = node.wait_with_output().expect("node ran");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "[true,true,false,false,false,false,false]");
    assert!(APP_CSS.contains(".result-number"));
    // The question already stands as the title of a chat with one question, so its bubble is not shown again.
    assert!(APP_JS.contains("all.length === 1 && bubble.textContent === heading.textContent"));
}
