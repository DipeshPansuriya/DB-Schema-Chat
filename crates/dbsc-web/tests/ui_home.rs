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
    has(&["'Next: connect the database'", "'Next: read the schema'", "'Ready to ask'", "'Schema file, not connected'"]);
}

#[test]
fn a_prepared_demo_card_offers_no_delete_and_says_why() {
    has(&[
        "const keptForDemo = 'This workspace was prepared for the demo and cannot be deleted, because the sample could not be connected again.';",
        "w.canDelete === false ? el('p', { className: 'muted' }, keptForDemo) : remove",
    ]);
}
