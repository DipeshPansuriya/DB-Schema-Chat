//! Your tables (docs/NEW-LOOK.md, lane D).

#[path = "common/screen.rs"]
mod screen;

use std::io::Write;
use std::process::{Command, Stdio};

use dbsc_web::{APP_CSS, APP_JS};
use screen::{has, matches, part};

#[test]
fn saving_schema_knowledge_removes_only_the_ticked_joins() {
    // D1: a splice at indexOf of a join already gone (-1) took the last one.
    assert!(!APP_JS.contains("doc.joins.splice"));
    assert!(APP_JS.contains("doc.joins = doc.joins.filter"));
}

#[test]
fn schema_knowledge_shows_what_was_saved() {
    // D7: after a save the screen is drawn from the stored document; excluded tables and columns are marked.
    let review = part("async function review(", "// ---- AI on this computer ----");
    assert!(review.contains("doc = next;"));
    assert!(review.contains("saidAfter(await commit(change), text);"));
    assert!(review.contains("t.excluded ? 'Not used'"));
    assert!(review.contains("c.excluded && el('span', { className: 'yt-chip guess' }, 'Not used')"));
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
    // N2: an emptied or removed word is not stored; the screen is drawn from what was stored.
    let from = APP_JS.find("// ---- team words ----").unwrap();
    let to = APP_JS.find("// ---- end of team words ----").unwrap();
    let script = format!(
        "{}\nconst old = {{ term: 'a', meaning: 'b', origin: 'file', file: 'f.csv' }};\n\
         process.stdout.write(JSON.stringify(knowledgeWords([{{ was: old, term: 'a', meaning: 'b' }}, {{ was: old, term: ' ', meaning: 'b' }},\n\
         {{ term: 'gone', meaning: '', removed: true }}, {{ was: old, term: 'a', meaning: 'c' }}, {{ term: ' new ', meaning: '' }}])));",
        &APP_JS[from..to]
    );
    let mut node = Command::new("node").arg("-").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("node is needed");
    node.stdin.take().unwrap().write_all(script.as_bytes()).unwrap();
    let out = node.wait_with_output().unwrap();
    assert!(out.status.success(), "node failed");
    let got: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        got,
        serde_json::json!([
            { "term": "a", "meaning": "b", "origin": "file", "file": "f.csv" },
            { "term": "a", "meaning": "c", "origin": "user", "file": "f.csv" },
            { "term": "new", "meaning": "", "origin": "user" },
        ])
    );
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
        "`Show tables without a description (${count})`",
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
    has(&["titleRow('Your tables', workspace)", "'Add a description'", "`${count} need a description`"]);
    has(&["const savedNote = 'Saved. The next question uses it.';"]);
    assert!(part("async function review(", "// ---- AI on this computer ----").contains("toast(text, undo);"));
}

/// The approved concept: cards, the picked table beside them (a sheet on a phone), popups, and one request at a time.
#[test]
fn your_tables_is_arranged_as_the_approved_sample() {
    has(&[
        "'Find a table or column'",
        "'See all links'",
        "`Team words (${doc.glossary.length})`",
        "'About this database'",
        "'Go to Chat'",
        "'Do not use this table in questions'",
        "'Do not use this column in questions'",
        "'Save and do the next one'",
        "'No table with that name.'",
        "'No table matches.'",
        "const done = queue.then(",
    ]);
    for rule in [".yt-split", ".yt-cards", ".yt-card", ".yt-side", "dialog.yt-sheet", "dialog.yt-all"] {
        assert!(dbsc_web::APP_CSS.contains(rule), "{rule}");
    }
}

#[test]
fn v6_a_source_names_its_file_when_one_is_kept() {
    has(&[
        "function sourceLabel(origin, meaning, workspace, file)",
        "if (file) return `From the file ${file}`;",
        "function joinLabel(origin, file)",
        "function tableSource(origin, meaning, workspace, file)",
        "file ? `${kind}, from the file ${file}` : kind",
        "sourceLabel(t.origin, t.meaning, workspace, t.file)",
        "sourceLabel(c.origin, c.meaning, workspace, c.file)",
        "sourceLabel(term.origin, term.meaning, workspace, term.file)",
        "joinLabel(join.origin, join.file)",
        "`From the file ${files.join(', ')}`",
    ]);
}

#[test]
fn v7_a_join_can_be_marked_wrong_and_ticked_back() {
    has(&[
        "'This is wrong'",
        "'A wrong join is no longer suggested to the model. SQL that uses it is not refused.'",
        "mark('This is wrong', { excluded: true }",
        "mark('Use it again', { excluded: false }",
        "mark('Yes it is right', { confirmed: true }",
    ]);
    // Your tables: every link can be marked wrong, a foreign key too; only a link that is not one has Remove.
    let review = part("async function review(", "// ---- AI on this computer ----");
    assert!(review.contains("const remove = join.origin !== 'fk' && button('Remove'"));
    assert!(review.contains("wrongJoinNote"));
    assert!(review.contains("error.code === 'STALE'"));
}

#[test]
fn v8_tables_can_be_added_from_your_tables() {
    // From Your tables, and for nobody who may not give a file.
    let review = part("async function review(", "// ---- AI on this computer ----");
    assert!(review.contains("fromFile(workspace) && takesSchemaFile()"));
    assert!(review.contains("'Add tables from a file'"));
}

/// The count of tables without a description is also the filter that shows only those.
#[test]
fn the_count_of_bare_tables_is_their_filter() {
    let review = part("async function review(", "// ---- AI on this computer ----");
    assert!(review.contains("button('', 'yt-bare', null"));
    assert!(review.contains("cards[i].hidden = (onlyBare && !!t.meaning)"));
}

/// The sample shows the three steps on Home only, and on an empty new chat.
#[test]
fn the_setup_screens_show_no_step_cards() {
    assert!(!APP_JS.contains("setupSteps"));
}

#[test]
fn a_confirmation_can_be_taken_back_and_is_saved_like_the_other_link_buttons() {
    has(&["group.proof === 'confirmed' && mark('Not sure', { confirmed: false }, 'The link is a guess again.'),"]);
    // `mark` saves at once, with the toast and its Undo.
    has(&["saidAfter(await commit(change), text);"]);
}

#[test]
fn the_tick_of_do_not_use_says_in_sight_that_it_does_not_protect_the_data() {
    let row = part("const useRow = (label, excluded) => {", "async function editTable(");
    assert!(
        row.contains("el('p', { className: 'muted small' }, 'Keeps it out of questions here. It does not protect the data.')")
    );
    assert!(row.contains("info(leftOutNote())"));
    assert_eq!(APP_JS.matches("= useRow(").count(), 2);
}

#[test]
fn undo_sends_back_the_whole_document_of_before_with_the_current_version() {
    let saving = part("const send = wanted => {", "const many = doc.tables.length");
    assert!(saving.contains("{ version: current, doc: next }") && saving.contains("await send(() => before);"));
    assert!(saving.contains("const next = structuredClone(doc);"));
}

/// A removed link moves the numbers of those after it: "This link" would show another one, so the pick is dropped.
#[test]
fn a_picked_link_is_let_go_when_the_number_of_links_changes() {
    has(&["if (only?.joins && doc.joins.length !== linkCount) only = null;", "linkCount = doc.joins.length;"]);
}

/// On a phone: the search and "Show diagram" first, then the links of the picked or searched tables, or the first ten.
#[test]
fn all_links_on_a_phone_starts_with_the_search_and_a_short_list() {
    has(&[
        "el('div', { className: 'yt-all-body' }, map.node, rows)",
        "const shortList = phone.matches && !table && !only?.joins && !whole && list.length > 10;",
        "button(`Show all ${list.length}`, 'small yt-more', null,",
        "if (phone.matches) map.node.addEventListener('input',",
    ]);
}

/// The buttons of the bar move as one group, and on a narrow page the three quiet ones show their icon alone.
#[test]
fn the_buttons_of_the_bar_stay_together_and_turn_into_icons_on_a_narrow_page() {
    has(&[
        "el('div', { className: 'yt-acts' }, allButton, wordsButton, aboutButton,",
        "allButton.title = 'See all links';",
        "aboutButton.title = 'About this database';",
        "wordsButton.title = `Team words (${doc.glossary.length})`;",
    ]);
    assert!(APP_CSS.contains(".yt-bar > input { flex: 1 1 10rem; max-width: 16rem; }"));
    assert!(APP_CSS.contains(".yt-acts { display: flex;"));
    // A phone: the buttons wrap one by one, as before, and the search takes a whole row.
    assert!(APP_CSS.contains(".yt-acts { display: contents; }"));
    assert!(APP_CSS.contains(".yt-bar > input { order: 1; flex: 1 1 100%; max-width: none; }"));
    // Icons only follows the room of the page, and the words stay for a screen reader.
    assert!(matches(
        r"@container page \(max-width: [\d.]+rem\) \{\s*\.yt-acts button > span \{ position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset\(50%\);",
        APP_CSS
    ));
}
