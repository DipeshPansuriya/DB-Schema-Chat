//! The chat screen around an answer: question box, starters, chat list (docs/NEW-LOOK.md, lane B).

#[path = "common/screen.rs"]
mod screen;

use dbsc_web::{APP_CSS, APP_JS};
use screen::{has, matches, part};

/// The example chips, PLAN.md step 6 task 2.
#[test]
fn saved_questions_come_first_as_chips() {
    has(&[
        // Up to 3 saved questions that still work, else the generated ones, also when the list cannot be read.
        "kept.filter(q => !q.problem).slice(0, 3).map(q => q.question)",
        "mine.length ? mine : generated",
        "api('GET', `/workspaces/${id}/examples`).catch(() => [])",
        // A click fills the box and does not send.
        "button(text, 'chip', null, () => { question.value = text; fit(); question.focus(); })",
    ]);
}

#[test]
fn the_empty_chat_puts_checked_questions_first() {
    has(&[
        "'Saved questions give checked answers. A new question gets a draft that you must check.'",
        "el('h3', { hidden: true, className: 'sr' }, 'Checked questions')",
        "checked.hidden = !mine.length;",
        // Above the question box, in one row, the checked ones first and marked.
        "status, checked, examples, el('div', { className: 'ask' }",
    ]);
    assert!(!APP_JS.contains("Ask in your own words."));
}

#[test]
fn cloud_the_line_under_the_box_says_where_a_question_goes() {
    has(&[
        "`${chosen.name} AI, on this computer`",
        "`${model} at ${to}. Your question leaves this computer.`",
        "`${model} at ${to}. Your question and sample values leave this computer.`",
        "...(where.here ? { notice: where.cloud.notice, cloudModel: where.cloud.model, cloudValues: where.values } : {})",
        "error.code === 'CLOUD_CHANGED'",
        "'This workspace is answered on this computer only, and no AI model is ready here. Set one up in AI setup, or untick the box in Settings.'",
        "if (chosen && !where.here) api('POST', '/ai/load')",
    ]);
}

#[test]
fn nc_an_empty_chat_without_a_database_says_what_to_do() {
    has(&[
        "takesSchemaFile() ? ' or add a schema file before you ask your first question.' : ' before you ask your first question.'",
        "'No database is connected. A new question gets SQL as a draft, checked against your schema and not run.'",
    ]);
}

/// The wrong SQL is not context for the next one.
#[test]
fn v4_asking_again_starts_a_new_chat() {
    has(&["pick.value = '';\n    await load();"]);
}

#[test]
fn v9_the_chat_lists_earlier_chats_and_says_when_nothing_can_be_asked() {
    has(&[
        "el('summary', {}, icon('chat'), ' Earlier chats')",
        "'New questions cannot be answered now. Saved questions still work.'",
    ]);
}

/// docs/NEW-LOOK.md, 3.6 and 3.3: chats, conversation and "About this answer", over the whole width.
#[test]
fn the_chat_has_three_columns_and_the_whole_width() {
    assert!(matches(r"\.page\.chat \{[^}]*max-width: none", APP_CSS));
    assert!(!APP_CSS.contains("max-width: 56rem; padding-bottom: 0"));
    assert!(matches(r"\.chatwrap \{ grid-template-columns: 13\.75rem minmax\(0, 1fr\) minmax\(20rem, 26%\)", APP_CSS));
    assert!(matches(r"@container page \(max-width: 66rem\) \{\s*\.chatwrap \{ grid-template-columns: minmax\(0, 1fr\)", APP_CSS));
    has(&["const DOCK_WIDE = '(min-width: 72rem)';", "const CHATS_FOLD = '(max-width: 66rem)';"]);
}

/// 3.5: one panel; a drawer below a page of 72rem that gives the focus back, and a keyboard way to an older answer.
#[test]
fn the_details_of_the_selected_answer_are_placed_in_one_panel() {
    let body = part("function answerPanel(", "async function ask(");
    for words in [
        "'About this answer'",
        "'Ask a question to see how it was worked out.'",
        "'Show details'",
        "method: 'dialog'",
        "node.showModal()",
        // Docked without show(), which would take the focus.
        "node.toggleAttribute('open', wide)",
        "if (details?.childElementCount) turn.classList.add('selected');",
    ] {
        assert!(body.contains(words), "{words}");
    }
    has(&["const { turn, details, rerun } = answerCard(context, userText, answer);", "panel.add(turn, details);"]);
}

#[test]
fn the_folded_chat_list_closes_on_escape_and_gives_the_focus_back() {
    let body = part("async function ask(", "async function askAgain(");
    assert!(body.contains("event.key !== 'Escape'"));
    assert!(body.contains("chats.querySelector('summary').focus()"));
}

/// 4, option A: made-up rows, clearly marked, nothing sent or stored, no Run, no thumbs, not in a demo.
#[test]
fn the_example_answer_is_marked_and_asks_the_server_nothing() {
    let body = part("// ---- example answer ----", "function route(");
    let body = &body[..body.find("async function").unwrap_or(body.len())];
    assert!(body.contains("'Example, not from your data'"));
    assert!(body.contains("!hosted && !workspace.hasConnection"));
    for never in ["api(", "fetch(", "localStorage", "'Run", "thumbs(", "innerHTML", "style:"] {
        assert!(!body.contains(never), "{never}");
    }
    // It stands outside the conversation, so a first real answer is still the first.
    has(&["sample.replaceChildren(example.turn);"]);
    assert!(!APP_JS.contains("log.append(example"));
}

/// Another screen opens Chat with a question ready, or a chat by its number. The text is not put in the address.
#[test]
fn another_screen_can_open_chat_with_a_question_or_a_chat() {
    has(&[
        "function askInChat(id, question, send = false) {",
        "const address = `#/w/${id}/ask`;",
        "if (next?.id === String(id) && next.question) {",
        "if (next.send) send.requestSubmit();",
        "new URLSearchParams(location.hash.split('?')[1]).get('chat')",
        "function starterMade(doc) {",
    ]);
}

/// No half chip above the question box: what does not fit in the row waits behind "More".
#[test]
fn the_starter_row_shows_whole_chips_and_keeps_the_rest_behind_more() {
    let body = part("function starterRow(", "function starters(");
    assert!(body.contains("'More'") && body.contains("box.scrollWidth > box.clientWidth"));
    assert!(body.contains("'aria-expanded'") && body.contains("new ResizeObserver("));
    assert!(part("function starters(", "// ---- ").contains("starterRow(box);"));
    assert!(APP_CSS.contains(".composer .chips.open { flex-wrap: wrap;"));
}

/// "Run again" on Home sends the question once: a Chat that fails to draw does not keep it for a later visit.
#[test]
fn a_handed_over_question_is_used_once_or_dropped() {
    let route = part("async function route() {", "let shownHash");
    assert!(route.find("const handed = chatNext.ask;") < route.find("chatNext.ask = null;"));
    assert!(route.find("chatNext.ask = null;").expect("cleared") < route.find("await ").expect("a call"));
    assert!(route.contains("await tabs[tab][2](view, id, handed);"));
    let ask = part("async function ask(", "async function askAgain(");
    assert!(ask.starts_with("async function ask(view, id, next)") && !ask.contains("chatNext.ask"));
}

/// docs/NEW-LOOK.md 3.9: the line under the question box says it in plain words.
#[test]
fn the_line_under_the_box_says_the_ai_is_not_running() {
    has(&["'AI not set up' : 'The AI is not running';"]);
    assert!(!APP_JS.contains("AI engine not running"));
}

/// A new chat asks under its heading, with large starter questions; a conversation asks at the foot, with three at most.
#[test]
fn the_question_box_is_under_the_heading_of_a_new_chat_and_at_the_foot_of_a_conversation() {
    assert!(matches(r"\.log \{[^}]*flex-direction: column", APP_CSS));
    assert!(matches(r"\.flow \{ margin-top: auto", APP_CSS));
    let tiles = part("function starterTile(", "function starters(");
    assert!(tiles.contains("pick(text)") && !tiles.contains("requestSubmit"));
    // One question box: it is moved, never made twice, and the typing place is kept.
    assert_eq!(APP_JS.matches("className: 'composer'").count(), 1);
    has(&[
        "if (first) empty.after(send);",
        "else talk.append(send);",
        "held?.focus({ preventScroll: true });",
        "tiles.hidden = !first || !tiles.childElementCount;",
        "talk.classList.toggle('tiled', !tiles.hidden);",
        "chips.slice(narrow ? 2 : 3)",
    ]);
    assert!(matches(r"\.talk\.tiled \.composer \.chips \{ display: none", APP_CSS));
    assert!(APP_CSS.contains(".flow > .composer { position: static;"));
    // The keys are behind "!", the place the question goes to stays in sight.
    has(&["info('Press Enter to ask. Shift+Enter starts a new line.')"]);
}

/// A whole question fits its chip on a wide window, so that three can stand in the row.
#[test]
fn a_chip_over_a_conversation_has_room_for_a_whole_question() {
    assert!(APP_CSS.contains(".composer .chips button { flex: 0 0 auto; max-width: min(30rem, 85%);"));
}
