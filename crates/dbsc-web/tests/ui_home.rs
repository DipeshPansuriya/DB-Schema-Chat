//! Home and sign-in, over what the binary serves (docs/NEW-LOOK.md, lane A).

#[path = "common/screen.rs"]
mod screen;

use dbsc_web::{APP_CSS, APP_JS};
use screen::{has, matches};

#[test]
fn the_sign_in_screen_has_its_own_title() {
    assert!(APP_JS.contains("document.title = 'Sign in - DB Schema Chat';"));
}

#[test]
fn a_narrow_window_shows_the_demo_notice_first() {
    assert!(matches(r"@media \(max-width: 48rem\)[\s\S]*\.signin \.notice \{ order: -1; \}", APP_CSS));
}

#[test]
fn the_sign_in_block_stays_one_centred_block_on_a_wide_window() {
    // The block has a largest width and the card a width of its own: nothing grows with the window.
    assert!(matches(
        r"\.signin \{[^}]*grid-template-columns: minmax\(0, 1fr\) 26rem;[^}]*max-width: 58rem;[^}]*margin-inline: auto;",
        APP_CSS
    ));
    assert!(matches(r"\.signin \{[^}]*align-content: center;", APP_CSS));
    // In one column the card keeps that width too, in the middle.
    assert!(matches(
        r"@media \(max-width: 48rem\) \{\s*\.signin \{ grid-template-columns: minmax\(0, 26rem\); justify-content: center;",
        APP_CSS
    ));
    assert!(matches(r"\.signin \.segmented \{[^}]*width: max-content;", APP_CSS));
}

#[test]
fn the_sign_in_card_has_the_demo_notice_in_one_line_with_the_whole_behind_more() {
    has(&["shortDemoNotice('Demo for sample data only. Type nothing private. '), themeSwitch()"]);
}

#[test]
fn the_sample_picture_is_decoration_and_leaves_a_phone_to_the_card() {
    has(&["peek.setAttribute('aria-hidden', 'true');"]);
    assert!(matches(r"@media \(max-width: 48rem\)[\s\S]*\.peek[^{]*\{ display: none; \}", APP_CSS));
}

#[test]
fn the_sign_in_screen_says_that_rows_stay_here() {
    has(&["'Result rows are never sent to the model'"]);
}

#[test]
fn v1_a_workspace_is_deleted_from_its_card() {
    has(&[
        "deleteBox(w, remove, () => afterDelete(w.name))",
        "`The workspace ${name} was deleted.`",
        "location.hash = '#/workspaces';",
    ]);
}

#[test]
fn a_card_says_the_next_step() {
    has(&["'Next: add the database'", "'Next: read the tables'", "'Ask a question'", "'From a file, no database'"]);
}

#[test]
fn a_prepared_demo_card_offers_no_delete_and_says_why() {
    has(&[
        "const keptForDemo = 'This workspace was prepared for the demo and cannot be deleted, because the sample could not be connected again.';",
        "w.canDelete === false ? el('p', { className: 'muted' }, keptForDemo) : remove",
    ]);
}

#[test]
fn home_uses_only_what_the_api_already_gives() {
    has(&["api('GET', `/workspaces/${open.id}/knowledge`)", "starterMade(doc)"]);
    assert!(APP_JS.contains("guideRead(list, path => api('GET', path))"));
}

#[test]
fn a_question_picked_on_home_goes_to_the_question_box_and_only_run_again_sends_it() {
    has(&[
        // A recent question opens its chat; without a number its words go to the box.
        "el('a', { href: `#/w/${w.id}/ask?chat=${c.id}` }, ...words)",
        "askInChat(w.id, c.title)",
        "askInChat(q.workspace.id, q.question, true)",
        "askInChat(open.id, text)",
        // The hook of Chat: nothing is sent unless asked for, and the question never goes into the address.
        "function askInChat(id, question, send = false) {",
        "const address = `#/w/${id}/ask`;",
        "if (next.send) send.requestSubmit();",
    ]);
}

#[test]
fn a_new_database_is_named_in_place_and_goes_to_the_next_screen() {
    has(&[
        "'Add my own database'",
        "api('POST', '/workspaces', { name: name.value })",
        "location.hash = `#/w/${created.id}/${ai.selected || cloudOf(ai).on ? 'connect' : 'ai'}`;",
        "'A workspace is one database.'",
    ]);
}

// Names of a database, a model or a person are text, and every size on Home is a variable or a sample size.
#[test]
fn home_takes_its_colours_from_the_variables() {
    let css = include_str!("../../../web/guide.css");
    assert!(!css.contains('#') && !css.contains("rgb(") && !css.contains("px;"), "a value outside the variables");
}

// As on the sample: the buttons of the "All set" line stand at its right end, and every row is one line.
#[test]
fn the_all_set_line_and_the_workspace_rows_follow_the_sample() {
    assert!(APP_CSS.contains(".page.home .allset p { max-width: none; }"));
    has(&[
        "shortBadge('From a file', 'From a file, no database')",
        "shortBadge('Not read yet', 'Connected, tables not read yet', 'warn')",
    ]);
}
