//! Your tables (docs/NEW-LOOK.md, lane D).

#[path = "common/screen.rs"]
mod screen;

use dbsc_web::APP_JS;
use screen::{has, matches, part};

#[test]
fn saving_schema_knowledge_removes_only_the_ticked_joins() {
    // D1: a splice at indexOf of a join already gone (-1) took the last one.
    assert!(!APP_JS.contains("doc.joins.splice"));
    assert!(APP_JS.contains("doc.joins = doc.joins.filter"));
}

#[test]
fn schema_knowledge_shows_what_was_saved() {
    // D7: removed joins leave the list; excluded tables and columns are marked.
    assert!(APP_JS.contains("row.remove()"));
    assert!(matches(r"mark\.hidden = !target\.excluded", APP_JS));
}

/// ADR 0004, M3, "Views": the schema screen says what "Do not use" does not do, word for word.
#[test]
fn the_schema_screen_says_what_do_not_use_covers() {
    let sentence = "\"Do not use\" keeps a table or column out of questions in this workspace. It does not cover database \
                    views that read it, and it does not change what the database account can read. To protect data, do not \
                    grant it to that account.";
    assert!(APP_JS.contains(&format!("el('p', {{ className: 'muted' }}, '{sentence}')")));
}

#[test]
fn an_emptied_glossary_term_leaves_the_screen_once_saved() {
    // N2
    assert!(APP_JS.contains("if (!term.term) group.remove();"));
}

#[test]
fn v2_the_knowledge_screen_says_where_each_text_came_from() {
    has(&[
        // The kind of the source, from the stored origin.
        "'You typed this'",
        "'From an uploaded file'",
        "'Comment in the database'",
        "'Comment in the schema file'",
        "'No description yet'",
        "'Set in the database'",
        "'Guess from a diagram'",
        // Only the tables without a description.
        "`Show tables without a description (${bare})`",
        // A glossary word has its own Remove.
        "button('Remove', 'small', null",
        // New tables of a connected database.
        "'New tables in the database?'",
        "'Read the database again'",
        // Unsaved changes ask before the screen is left, also on reload.
        "'You have changes that are not saved. Leave without saving?'",
        "window.addEventListener('beforeunload'",
    ]);
}

#[test]
fn v9_the_screen_of_tables_says_what_to_do_and_what_a_save_means() {
    has(&["head(titleRow('Your tables', workspace), 'Read each short description. Change what is wrong, then press Save. \
           Then ask your question.')"]);
    assert!(
        part("async function review(", "// ---- AI on this computer ----")
            .contains("return 'Saved. The next question uses it.';")
    );
}

/// docs/NEW-LOOK.md 3.8 and the approved sample: one dense list, the picked table's columns, the map beside, one save bar.
#[test]
fn your_tables_is_arranged_as_the_approved_sample() {
    has(&[
        "'Find a table'",
        "'Table'",
        "'What is in it'",
        "'Text came from'",
        "'Open to change'",
        "'Needs a description'",
        "`Columns of ${",
        "'Do not use this table in questions'",
        "'Saving is safe. Your database is not changed.'",
        "'Go to Chat'",
        "'No table with that name.'",
        "'No table matches.'",
    ]);
    for rule in [".yt .tsplit", "minmax(0, 11fr) minmax(0, 9fr)", ".yt .tlist", ".yt .colpanel"] {
        assert!(dbsc_web::APP_CSS.contains(rule), "{rule}");
    }
}

#[test]
fn v6_a_source_names_its_file_when_one_is_kept() {
    has(&[
        "function sourceLabel(origin, meaning, workspace, file)",
        "if (file) return `From the file ${file}`;",
        "function joinLabel(origin, file)",
        "file ? `${kind}, from the file ${file}` : kind",
        "sourceLabel(target.origin, target[key], workspace, target.file)",
        "sourceLabel(c.origin, c.meaning, workspace, c.file)",
        "sourceLabel(term.origin, term.meaning, workspace, term.file)",
        "badge(joinLabel(j.origin, j.file))",
    ]);
}

#[test]
fn v7_a_join_can_be_marked_wrong_and_ticked_back() {
    has(&[
        "'This join is wrong'",
        "'A wrong join is no longer suggested to the model. SQL that uses it is not refused.'",
        "j.excluded = wrong.checked;",
    ]);
    // Your tables: every join has the box, a foreign key too; only a guess has Remove.
    let review = part("async function review(", "// ---- AI on this computer ----");
    assert!(review.contains("check('This join is wrong', j.excluded)"));
    assert!(review.contains("wrongRow, confirmRow, j.origin !== 'fk' && removeRow"));
    assert!(review.contains("error.code === 'STALE'"));
}

#[test]
fn v8_tables_can_be_added_from_your_tables() {
    // From Your tables, and for nobody who may not give a file.
    let review = part("async function review(", "// ---- AI on this computer ----");
    assert!(review.contains("fromFile(workspace) && takesSchemaFile()"));
    assert!(review.contains("'Add tables from a file'"));
}

/// The sample's search takes the whole width: the filter is the count in the save bar, not a button of its own row.
#[test]
fn the_filter_of_bare_tables_is_the_count_of_the_save_bar() {
    let review = part("async function review(", "// ---- AI on this computer ----");
    assert!(review.contains("el('div', { className: 'tfind' }, el('label', { className: 'field' }, find)),"));
    assert!(review.contains("button('', 'bare-only', null"));
    assert!(review.contains("actions.prepend(el('p', {}, bareOnly, left,"));
}

/// The sample shows the three steps on Home only, and on an empty new chat.
#[test]
fn the_setup_screens_show_no_step_cards() {
    assert!(!APP_JS.contains("setupSteps"));
}
