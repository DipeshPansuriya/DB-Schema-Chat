//! Files, Database, Saved, History, Settings, AI setup and Admin (docs/NEW-LOOK.md, lane E).

#[path = "common/screen.rs"]
mod screen;

use dbsc_web::{APP_CSS, APP_JS};
use regex::Regex;
use screen::{has, matches, narrow_css, part};

#[test]
fn the_saved_list_asks_before_it_deletes() {
    has(&["`Works for any ${q.period}`", "`No longer works: ${q.problem}`", "'Nothing saved yet.'"]);
    assert!(matches(r"confirm\([\s\S]{0,200}api\('DELETE', `/workspaces/\$\{id\}/examples/", APP_JS));
}

/// Saved questions and history, PLAN.md "Fix round after review 3272", screen notes.
#[test]
fn the_saved_and_history_screens_say_what_happened() {
    // The list: date lines, the two helps, distinct Delete names, how to change one.
    has(&[
        "`Saved ${day}. Runs the query exactly as saved.`",
        "`Saved ${day}. Only the dates of the ${q.period} change.`",
        "'If you hid this table or column in Your tables, show it again. Else delete this question and ask again.'",
        "'{from}, {to} and {next} are filled with the dates of the period you ask about.'",
        "remove.ariaLabel = `Delete saved question: ${q.question}`;",
        "To change one, delete it and ask again in a new chat.",
        // The engine error says what Ollama is.
        "'Ollama is the program that runs the AI on this computer. Your saved questions still work.'",
        // History: the two new verdicts.
        "running: ['No result',",
        "cancelled: ['Stopped',",
        "'Still running, or the app stopped before it finished.'",
        "error.code === 'ENGINE_NOT_RUNNING' &&",
        // As `12 Mar 2026`, in the user's own time; some engines write "Sept" for en-GB.
        "'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ')",
    ]);
}

#[test]
fn cloud_the_setup_upload_and_settings_screens_say_where_a_question_goes() {
    has(&[
        "'The AI runs on this computer. This app sends your data to no other computer. Ollama, the program that runs the AI, makes its own internet connections.'",
        "`The AI is ${model} at ${to}. Your questions and details of your schema are sent over the internet. Result rows are not sent.`",
        "`The AI is ${model} at ${to}. Your questions, details of your schema and sample values are sent over the internet. Result rows are not sent.`",
        "'What you upload is read by the AI on this computer, together with your questions. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.'",
        "`With each question ${to} is sent what your uploads say about the tables it needs: names, meanings, description and glossary. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.`",
        "`With each question ${to} is sent what your uploads say about the tables it needs: names, meanings, description, glossary and value lists. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.`",
        "'The AI, and how far a query may go.'",
        "'Runs on this computer. Choosing a model applies at once, from the next question.'",
        "`Answers come from ${model} at ${to}. The models below are not used while the cloud is on.`",
        "'Sample values. They only reach the AI on this computer. Default: on.'",
        "`Sample values. They are not sent to ${to} unless you also tick the box below. Default: on.`",
        "`Sample values. They are sent to ${to} with your questions. Default: on.`",
    ]);
}

#[test]
fn the_local_only_box_and_its_texts_are_there() {
    // Section 11.
    has(&[
        "'Where questions are answered'",
        "'Answer this database on this computer only'",
        "`Nothing about this database is sent to ${to}. Questions are answered by the AI on this computer.`",
        "`Questions about this database are sent to ${to}, with the names and meanings of its tables and columns. Result rows are never sent.`",
        "`Send questions about this database to ${to}?`",
        "'With each question the app sends: the names and types of the tables and columns it picks, how they join, their meanings, the description and glossary, your question, and in a follow-up the earlier question and its SQL. What was sent cannot be taken back.'",
        "'Allow'",
        "'Workspaces kept on this computer use the model chosen below.'",
        // Disabled while the workspace stays here; Reset ticks it; anything but a stored false is ticked.
        "cloudValues.disabled = localOnly.checked;",
        "localOnly.checked = true;",
        "settings?.localOnly !== false",
    ]);
}

#[test]
fn cloud_the_card_has_a_password_box_and_offers_tested_models_only() {
    has(&[
        "card('Cloud AI'",
        "type: 'password', required: true, maxLength: 512, autocomplete: 'new-password'",
        // Read, emptied, then sent: the key does not stay in the page.
        "const typed = box.value;\n      box.value = '';",
        "api('PUT', `/ai/cloud/keys/${id}`, { key: typed })",
        "api('DELETE', `/ai/cloud/keys/${id}`)",
        "api('PUT', '/ai/cloud', { on: true, provider: entry.provider, model: entry.model, notice: cloud.notice })",
        "api('PUT', '/ai/cloud', { on: false, provider: cloud.provider, model: cloud.model, notice: cloud.notice })",
        "'No cloud model has been tested yet.'",
        "'The daily limit is shared by all accounts.'",
        // With the cloud on, no local model is needed to go on.
        "next.disabled = !(ai.selected || cloudOf(ai).on);",
    ]);
}

#[test]
fn cloud_the_dialog_and_the_values_question_are_word_for_word() {
    // Section 1.
    has(&[
        "'Turn on a cloud model?'",
        "`Workspaces that allow it will be answered by ${model} at ${to}, over the internet, not on this computer. Every workspace stays on this computer until its owner allows the cloud for it in Settings.`",
        "'With each question the app sends: the names and types of the tables and columns it picks, how they join, their meanings, the description and glossary, your question, and in a follow-up the earlier question and its SQL.'",
        "'Lists of column values are not sent. The owner of a workspace can allow them in its Settings.'",
        "'The app never sends result rows, the database address or login, or the SQL of a view. Descriptions, meanings and questions are sent as written, so a name or number typed into them is sent too.'",
        "`What was sent cannot be taken back. ${to} charges your account for each question, and its terms decide what it keeps.`",
        "'Saved questions are still answered here, with nothing sent.'",
        "'Keep on this computer'",
        "'Turn on'",
        "'Also send sample values to the cloud model'",
        "`Sample values from this database, such as names of statuses, places or products, will be sent to ${to} with your questions. This cannot be taken back.`",
    ]);
    // The safe button has the focus, and the focus goes back to where it was.
    has(&["box.showModal();\n    keep.focus();", "opener.focus();"]);
}

/// e2e D2: in a small window the focus on the button at the bottom opened the box scrolled to its end.
#[test]
fn cloud_a_dialog_too_tall_for_the_window_opens_at_its_top() {
    has(&[
        "if (box.scrollHeight > box.clientHeight) {",
        "const first = box.firstElementChild;\n      first.tabIndex = -1;\n      first.focus();\n      box.scrollTop = 0;",
    ]);
}

#[test]
fn the_settings_save_always_sends_local_only() {
    let save = &APP_JS[APP_JS.find("await api('PUT', `/workspaces/${id}/settings`, {").unwrap()..];
    let body = &save[..save.find("});").unwrap()];
    assert!(body.contains("localOnly: localOnly.checked,"), "{body}");
    assert!(body.contains("shareDataValuesCloud: cloudValues.checked,"), "{body}");
    // The server lets data out only with the notice the person read: the one on screen, not a newly fetched one.
    assert!(body.contains("notice: cloud.notice,"), "{body}");
    // What the screen showed as stored goes back with it, and is renewed by each save.
    assert!(body.contains("shown,"), "{body}");
    assert!(APP_JS.contains("let shown = s;") && APP_JS.contains("shown = await api('PUT', `/workspaces/${id}/settings`, {"));
    assert!(!body.contains('?') && !body.contains("..."), "{body}");
}

/// C-13: the save that can be refused goes first, so a refused one changes nothing, and the boxes are read again.
#[test]
fn a_refused_settings_save_changes_nothing_and_offers_reload() {
    let screen = &APP_JS[APP_JS.find("async function settings(view, id)").unwrap()..];
    let save = &screen[screen.find("form('Save'").unwrap()..];
    let save = &save[..save.find("return 'Saved.';").unwrap() + 800];
    let workspace = save.find("await api('PUT', `/workspaces/${id}/settings`").unwrap();
    let options = save.find("await api('PUT', '/ai/options'").unwrap();
    assert!(workspace < options, "the AI options are written only after the settings are accepted");
    // Both refusals: the server's 409 and the screen's own, before anything is sent.
    assert!(save.contains("{ code: 'STALE' }"), "{save}");
    assert!(save.contains("if (error.code !== 'STALE') throw error;"), "{save}");
    assert!(save.contains("formError(error)"), "the server's message is shown");
    assert!(save.contains("button('Reload', 'small', null, () => route())"), "{save}");
}

/// C-14: the settings are accepted, then the AI options fail: the form says which was saved.
#[test]
fn a_failed_ai_options_save_says_the_settings_were_saved() {
    let screen = &APP_JS[APP_JS.find("async function settings(view, id)").unwrap()..];
    let save = &screen[screen.find("await api('PUT', '/ai/options'").unwrap()..];
    let save = &save[..save.find("return 'Saved.';").unwrap()];
    assert!(save.contains("catch (error)"), "{save}");
    assert!(
        save.contains("callout('warn', 'The workspace settings were saved. The AI options were not.'), formError(error)"),
        "{save}"
    );
}

#[test]
fn the_files_screen_offers_sql_and_says_its_limit() {
    // D3
    assert!(matches(r"accept: '[^']*\.sql[,']", APP_JS));
    assert!(!APP_JS.contains("are not read yet. "));
    assert!(!matches(r"SQL[^'\n]*not read", APP_JS));
    assert!(APP_JS.contains("SQL files up to 2 MB"));
}

#[test]
fn both_number_boxes_beside_a_slider_have_a_name() {
    // D5: the label element names its first control only, which is the slider.
    assert!(APP_JS.contains("input.ariaLabel = label;"));
}

#[test]
fn the_engine_line_follows_the_engine() {
    // D6
    assert!(APP_JS.contains("aiModels(showEngine)"));
}

#[test]
fn the_schema_can_be_read_again_without_the_password() {
    // N1: a control on Connection, a link wherever the message shows, and no "Connected" alone before the read.
    assert!(APP_JS.contains("form('Read the tables again'"));
    assert!(APP_JS.contains("'Connected, tables not read yet'"));
    assert!(matches(r"message\??\.includes\('Read the schema again'\)", APP_JS));
}

#[test]
fn the_ai_setup_screen_says_what_leaves_this_computer() {
    // Ollama connects to the internet by itself, so "nothing is sent" is not ours to say.
    assert!(APP_JS.contains(
        "'The AI runs on this computer. This app sends your data to no other computer. Ollama, the program that runs the AI, makes its own internet connections.'"
    ));
    assert!(!APP_JS.contains("Your data is not sent anywhere"));
}

#[test]
fn a_demo_or_remote_engine_screen_offers_nothing_a_visitor_cannot_do() {
    // One rule for both: what the visitor reads, and no advice to start or close anything.
    assert!(APP_JS.contains("const away = ai => hosted || ai.engine.remote === true;"));
    assert!(APP_JS.contains("'Saved questions still work. Try again later.'"));
    // No download, stop or "Try again" download where someone else adds the models.
    assert!(APP_JS.contains("if (ai.engine.remote) return [];"));
    // The machine facts and the model's "For smaller computers." are left out.
    assert!(APP_JS.contains("!away(ai) && el('p', { className: 'muted machine' }"));
    assert!(APP_JS.contains("away(ai) ? '' : `${m.about} ${gigabytes(m.downloadBytes)}. `"));
    // The engine's own name and the explanation of it are for the person who runs it.
    assert!(matches(r"error\.code === 'ENGINE_NOT_RUNNING' && !hosted &&", APP_JS));
    // README.md is not something a visitor has.
    assert!(matches(r"hosted \? null : 'Before you connect a real database", APP_JS));
}

#[test]
fn the_ai_step_never_stops_a_person_who_cannot_set_the_model_up() {
    assert!(APP_JS.contains("if (away(ai)) next.disabled = false;"));
    assert!(APP_JS.contains("ai: away(ai) || !!chosen"));
}

#[test]
fn nc_the_read_result_and_the_errors_are_in_plain_words() {
    has(&[
        "`${report.tables} tables, ${report.columns} columns and ${report.joins} joins read.`",
        "'Tables left out', report.leftOut",
        "'Statements not understood', report.skipped",
        "'Keys or comments for something the file does not give', report.unknown",
        "BAD_FILE:",
        "TOO_LARGE:",
        "HAS_CONNECTION:",
        "DEMO_LIMIT:",
    ]);
    // Names from a file are text nodes in a list that can be opened.
    assert!(APP_JS.contains("el('li', {}, text)"));
}

#[test]
fn nc_a_live_read_is_announced_and_its_differences_are_listed() {
    has(&[
        "'Saving a connection replaces the schema from the file with a live read of the database.",
        "summary.differences",
        "differences.tablesGone",
        "differences.tablesNew",
        "differences.columnsGone",
        "differences.columnsNew",
        "differences.typesChanged",
        "differences.joinsGone",
    ]);
}

#[test]
fn nc_removing_a_connection_asks_first_and_says_what_stays() {
    assert!(matches(r"confirm\([\s\S]{0,600}api\('DELETE', `/workspaces/\$\{id\}/connection`\)", APP_JS));
    has(&["Erased: the saved host, user and password.", "Kept: the schema as last read", "Nothing in your database is touched."]);
}

#[test]
fn texts_of_columns_missing_from_a_new_file_are_announced_and_counted() {
    has(&[
        // Before the upload.
        "'A description of a column that is not in the new file is removed.'",
        // After it.
        "report.lostDescriptions > 0",
        "'1 description was on a column that is not in this file any more.'",
        "`${report.lostDescriptions} descriptions were on columns that are not in this file any more.`",
    ]);
}

#[test]
fn adm_the_delete_box_says_what_goes_and_what_stays() {
    for text in [
        // What goes.
        "'The saved connection with its password'",
        "'The uploaded files'",
        "'The schema knowledge and views'",
        "'The schema as read'",
        "'Conversations and messages'",
        "'Saved questions'",
        // What stays.
        "'The history lines'",
        "'The name of the workspace and the date'",
        "'Your database is not touched. This cannot be undone.'",
        // The button starts off and comes on only when the typed name matches.
        "const remove = el('button', { className: 'danger', disabled: true }, 'Delete workspace');",
        "const matches = () => name.value.trim() === workspace.name.trim();",
        "name.addEventListener('input', () => { remove.disabled = !matches(); });",
        "if (!matches()) return;",
        // A running question, the keyboard, and one place that deletes.
        "'A question is still running. Wait until it has ended, then delete.'",
        "error.code === 'BUSY'",
        "box.showModal();",
        "opener.focus();",
    ] {
        assert!(APP_JS.contains(text), "{text}");
    }
    assert_eq!(APP_JS.matches("api('DELETE', `/workspaces/${workspace.id}`)").count(), 1);
}

#[test]
fn e2e3387_the_server_section_fits_a_narrow_window() {
    // D1: the long label took the row and left the data folder 47 px. Label above value instead.
    assert!(narrow_css().contains(".facts { grid-template-columns: minmax(0, 1fr); }"));
    assert!(narrow_css().contains(".facts dd { margin-bottom: var(--s2); }"));
    assert!(matches(r"\.facts dd \{[^}]*overflow-wrap: anywhere;", APP_CSS));
    assert!(APP_JS.contains("el('dt', {}, 'Data folder'), el('dd', {}, el('code', {}, dataDir))"));
}

#[test]
fn e2e3387_a_person_stays_beside_their_button_in_a_narrow_window() {
    // Each person is one block: email, the other facts with their names, then the button.
    for text in [
        "el('table', { className: 'people' }",
        "el('span', { className: 'cell-label' }, 'Since: ')",
        "el('span', { className: 'cell-label' }, 'Workspaces: ')",
    ] {
        assert!(APP_JS.contains(text), "{text}");
    }
    assert!(APP_CSS.contains(".cell-label { display: none; }"));
    for text in [
        ".people thead { display: none; }",
        ".people, .people tbody, .people tr, .people td { display: block; }",
        ".people td { border: 0; padding-block: var(--s1); text-align: left; white-space: normal; overflow-wrap: anywhere; }",
        ".people .cell-label { display: inline; }",
    ] {
        assert!(narrow_css().contains(text), "{text}");
    }
}

#[test]
fn adm_the_admin_page_has_its_sections() {
    for text in [
        // The sections everyone gets.
        "card('My workspaces'",
        "card('Deleted workspaces'",
        "card('My password'",
        "`Workspace ${w.id}`",
        "'Show queries'",
        "form('Change'",
        "localStorage.setItem('dbsc-key', made.key);",
        // The installer's two sections.
        "card('People who can sign in'",
        "card('Server'",
        "'Add a person'",
        "'Give a new password'",
        "a.disabled ? 'Turn on' : 'Turn off'",
        "const turn = !a.isOwner && button(",
        "'Give it to the person. They can change it under Admin.'",
        "copyButton(() => password)",
        "'Closed'",
        "'Open: anyone on this computer can make an account'",
        // A wrong current password is not a sign-out.
        "data?.error?.code !== 'BAD_LOGIN'",
    ] {
        assert!(APP_JS.contains(text), "{text}");
    }
    // Another account's page has no People and no Server section: they are made in one place, for the installer,
    // and no other code asks an /admin route.
    assert!(APP_JS.contains("if (me.isOwner) view.append(...await Promise.all([people(), serverSettings()]));"));
    for name in ["people()", "serverSettings()"] {
        assert_eq!(APP_JS.matches(name).count(), 2, "{name}");
    }
    let admin_calls = Regex::new(r"['`]/admin/").unwrap();
    let start = APP_JS.find("async function people()").unwrap();
    let end = APP_JS.find("async function admin(").unwrap();
    assert_eq!(admin_calls.find_iter(&APP_JS[start..end]).count(), admin_calls.find_iter(APP_JS).count());
}

#[test]
fn nc_the_connection_screen_offers_a_schema_file_outside_the_demo() {
    has(&[
        // Two large choices side by side, each with one plain line.
        "'Connect a database'",
        "'Add tables from a file'",
        "'Database the SQL is for'",
        "['postgres', 'PostgreSQL'], ['sqlserver', 'SQL Server']",
        "'Use this schema'",
        "'No database is connected, so the app cannot run the SQL or check it against your data. You get a draft to check and run yourself.'",
        "'In our test with a PostgreSQL sample and no connection, each built-in model got about 10 of 34 simple questions right and none of 36 complex ones.'",
        "'SQL Server questions are not measured.'",
        "api('PUT', `/workspaces/${id}/schema?dialect=${dialect.value}${mode}`, data)",
    ]);
    // Public mode: the server takes a schema file from the owner alone, and the page offers it to nobody else.
    has(&[
        "const takesSchemaFile = () => !hosted || ownerState.here;",
        "const offerFile = takesSchemaFile() && !saved;",
        "ownerState.here = me.isOwner === true;",
        "takesSchemaFile() ? 'Add your database or a schema file first.' : 'Add your database first.'",
        "up to ${hosted ? '128 KB' : '2 MB'}",
    ]);
    assert!(APP_JS.contains("const offerRemove = !hosted && workspace.canDelete !== false;"));
}

#[test]
fn nc_the_screen_says_where_the_schema_came_from() {
    has(&["`Schema from the file ${workspace.schemaFile ?? 'you gave'}", "'Schema read from the database'"]);
}

#[test]
fn nc_history_and_saved_say_checked_not_run() {
    has(&["not_run: ['Checked, not run',", "'Saving works once a database is connected."]);
}

#[test]
fn nc_an_engine_on_another_host_is_not_called_this_computer() {
    // Outside public mode: there "this computer" already reads "this server".
    assert!(APP_JS.contains("far: ai?.engine?.remote === true && !hosted,"));
    has(&[
        "'Answer this database without the cloud'",
        "'Sample values. They only reach the AI model on another computer. Default: on.'",
        "'Off. Every question is answered by the AI model on another computer.'",
        "'Do not send to the cloud'",
    ]);
}

#[test]
fn v1_a_workspace_is_deleted_from_settings() {
    has(&[
        "card('Delete this workspace'",
        "'Removes this workspace from the app. Your database is not touched.'",
        "deleteBox({ ...workspace, id }, drop, () => afterDelete(workspace.name))",
        "hosted && workspace.hasConnection && el('p', {}, 'This is a demo. Without the sample password you cannot connect the sample again.')",
    ]);
}

#[test]
fn v9_the_setup_screens_say_the_next_step() {
    has(&[
        "'Next: check your tables'",
        "'Nothing new in this file.'",
        "`Added ${count(r.added)}.`",
        "'See them in Your tables'",
        "table definitions (CREATE TABLE)",
        "button('Start asking', 'primary', null",
        "'Next: add files that explain the data (optional)'",
    ]);
}

#[test]
fn v8_tables_are_added_from_another_file_or_all_replaced() {
    has(&[
        // Two choices once a schema is stored; adding is chosen at the start.
        "'Add tables from another file'",
        "'Replace with another file'",
        "type: 'radio', name: 'schema-mode'",
        "'Tables that are not in the new file are removed, with their descriptions.'",
        "confirm('Replace all tables? Tables that are not in this file are removed, with their descriptions.')",
        "adding ? '&mode=add' : ''",
        "api('PUT', `/workspaces/${id}/schema?dialect=${dialect.value}${mode}`, data)",
        "'Add tables'",
        "'Replace all tables'",
        "`${report.added} tables added, ${report.updated} updated, ${report.kept} kept.`",
    ]);
}

#[test]
fn a_prepared_demo_workspace_offers_no_removal_and_says_why() {
    has(&[
        // The end of Settings, Admin and the Connection screen.
        "if (workspace.canDelete === false) return card('Delete this workspace', el('p', { className: 'muted' }, keptForDemo));",
        "const offerRemove = !hosted && workspace.canDelete !== false;",
        "workspace.canDelete === false && el('p', { className: 'muted' }, keptForDemo)",
    ]);
    assert!(part("function myWorkspaces(", "function deletedWorkspaces(").contains("w.canDelete === false"));
}

#[test]
fn the_screens_of_a_workspace_name_it() {
    has(&[
        "titleRow('Database', workspace)",
        "titleRow('Files', workspace)",
        "titleRow('Settings', workspace)",
        "titleRow('Saved', workspace)",
        "titleRow('History', workspace)",
        "el('div', { className: 'title' }, title, workspaceLine(workspace))",
    ]);
}

#[test]
fn a_wide_window_shows_cards_side_by_side_and_a_phone_one_column() {
    let wide = &APP_CSS[APP_CSS.find("/* Boards of cards").expect("the rule")..];
    let wide = &wide[..wide.find("/* Files */").unwrap()];
    // One column, then two, then three.
    assert!(wide.contains(".board, .tiles { display: grid; grid-template-columns: minmax(0, 1fr);"), "{wide}");
    assert!(wide.contains(".board, .tiles { grid-template-columns: repeat(3, minmax(0, 1fr)); }"), "{wide}");
    assert!(
        wide.contains(".cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(30rem, 100%), 1fr));"),
        "{wide}"
    );
    // No field is stretched across a wide card.
    assert!(APP_CSS.contains(".rest .field { max-width: 32rem; }"));
    for (screen, class) in [
        (part("async function sourcesPage(", "async function connect("), "className: 'board'"),
        (part("async function savedQuestions(", "function queryList("), "className: 'cards'"),
        (part("function queryList(", "async function history("), "className: 'cards'"),
        (part("async function settings(", "saving.classList.add("), "className: 'tiles'"),
        (part("async function aiSetup(", "await Promise.all([draw(), drawCloud()]);"), "className: 'cols ai-board'"),
        (part("async function admin(", "// ---- end of admin ----"), "className: 'board admin-board'"),
    ] {
        assert!(screen.contains(class), "{class}: {screen}");
    }
}

#[test]
fn saved_and_history_are_cards_with_the_sql_on_demand() {
    let saved = part("async function savedQuestions(", "function queryList(");
    // Run opens Chat; the empty "Works for" column is gone.
    assert!(!APP_JS.contains("'Works for'"));
    assert!(saved.contains("copyButton(() => q.sql)"), "{saved}");
    assert!(saved.contains("sqlBox("), "{saved}");
    assert!(part("function sqlBox(", "async function savedQuestions(").contains("'Show SQL'"));
    assert!(APP_CSS.contains(".sql-pop {"));
}

#[test]
fn run_on_saved_follows_the_rule_of_run_again_on_home() {
    let saved = part("async function savedQuestions(", "function queryList(");
    // The rule itself is run in ui_home.rs: it sends by itself only with the AI on this computer.
    assert!(saved.contains("run.disabled = true;\n      runAgain(id, q.question, list);"), "{saved}");
    assert!(!saved.contains("askInChat("), "{saved}");
}

#[test]
fn a_saved_connection_reads_as_a_status_card_and_changes_in_a_popup() {
    has(&[
        "`Connected to ${saved.database} on ${saved.host}`",
        "'tables not read yet'",
        "'Change'",
        "'Remove the connection'",
        "saveLabel: 'Test and save'",
        "type: 'password', required: true, autocomplete: 'new-password'",
        "read.requestSubmit();",
    ]);
}

#[test]
fn settings_has_the_account_and_one_way_to_change_a_password() {
    has(&["card('Account'", "'Change password'", "card('Open results in Superset'"]);
    // Settings and Admin send the same request.
    assert_eq!(APP_JS.matches("api('POST', '/auth/password'").count(), 1);
    assert_eq!(APP_JS.matches("changePassword(current.value, next.value)").count(), 2);
}

/// One filled button a screen.
#[test]
fn the_second_buttons_of_a_screen_are_not_filled() {
    has(&[
        "read.querySelector('button').className = '';",
        "save.querySelector('button').className = '';",
        "password.querySelector('button').className = '';",
        "give.querySelector('button').className = '';",
        "control('cloud-on', cloud.on ? 'Use this model' : 'Turn on', '', async",
    ]);
}
