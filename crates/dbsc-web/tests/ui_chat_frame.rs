//! The chat screen around an answer: question box, starters, chat list (docs/NEW-LOOK.md, lane B).

#[path = "common/screen.rs"]
mod screen;

use dbsc_web::APP_JS;
use screen::has;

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
        "el('h3', { hidden: true }, 'Checked questions')",
        "checked.hidden = !mine.length;",
        "checked, examples].filter(Boolean)",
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
    has(&["el('option', { value: '' }, 'Earlier chats')", "'New questions cannot be answered now. Saved questions still work.'"]);
}
