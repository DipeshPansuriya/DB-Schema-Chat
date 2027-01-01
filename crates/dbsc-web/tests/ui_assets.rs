//! UiAssetTests.cs: rules the plain static UI must keep (docs/DESIGN.md), over what the binary serves.

use dbsc_web::{APP_CSS, APP_JS, INDEX_HTML, THEME_JS};
use regex::Regex;

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).unwrap().is_match(text)
}

#[test]
fn loads_nothing_from_the_internet() {
    for file in [INDEX_HTML, APP_JS, APP_CSS, THEME_JS] {
        assert!(!matches(r#"(src|href)\s*=\s*["']https?://|url\(\s*["']?https?:|@import"#, file));
    }
}

#[test]
fn page_has_no_inline_script_or_style_so_the_csp_holds() {
    assert!(!matches(r"<style|\sstyle=|\son\w+=", INDEX_HTML));
    // The regex crate has no look-ahead: every script tag must carry a source.
    for tag in Regex::new(r"<script[^>]*>").unwrap().find_iter(INDEX_HTML) {
        assert!(matches(r"\ssrc=", tag.as_str()), "{}", tag.as_str());
    }
}

#[test]
fn database_and_model_text_is_never_parsed_as_html() {
    assert!(!matches(r"\.(inner|outer)HTML|insertAdjacentHTML|document\.write", APP_JS));
}

#[test]
fn theme_follows_the_system_and_can_be_overridden() {
    assert!(APP_CSS.contains("color-scheme: light dark"));
    assert!(matches(r#"\[data-theme="?light"?\]"#, APP_CSS));
    assert!(matches(r#"\[data-theme="?dark"?\]"#, APP_CSS));
    assert!(THEME_JS.contains("dbsc-theme"));
    assert!(matches(r#"<script src="theme\.js"></script>[\s\S]*</head>"#, INDEX_HTML));
}

#[test]
fn keyboard_focus_stays_visible_and_motion_can_be_reduced() {
    assert!(APP_CSS.contains(":focus-visible"));
    assert!(APP_CSS.contains("prefers-reduced-motion"));
    assert!(!matches(r":focus(-visible)?\s*\{[^}]*outline:\s*(none|0)\s*;", APP_CSS));
}

// ADR 0002 adds two fixed services, chosen from a list, and a key box for each. Still no typed address or model name,
// no host in the page, and no other service.
#[test]
fn no_screen_has_a_provider_address_or_key_field() {
    assert!(!matches(r"(?i)claude|openai|anthropic|api ?key|server address|base ?url|/providers|provider", INDEX_HTML));
    assert!(!matches(r"(?i)claude|openai|anthropic|api ?key|server address|base ?url|/providers", APP_JS));
    assert!(!matches(r"(?i)openrouter\.ai|ollama\.com", APP_JS));
}

// Screen test.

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

/// ADR 0004, M3, "Views": the schema screen says what "Do not use" does not do, word for word.
#[test]
fn the_schema_screen_says_what_do_not_use_covers() {
    let sentence = "\"Do not use\" keeps a table or column out of questions in this workspace. It does not cover database \
                    views that read it, and it does not change what the database account can read. To protect data, do not \
                    grant it to that account.";
    assert!(APP_JS.contains(&format!("el('p', {{ className: 'muted' }}, '{sentence}')")));
}

// Screen regression.

#[test]
fn the_schema_can_be_read_again_without_the_password() {
    // N1: a control on Connection, a link wherever the message shows, and no "Connected" alone before the read.
    assert!(APP_JS.contains("form('Read the schema again'"));
    assert!(APP_JS.contains("'Connected, schema not read'"));
    assert!(matches(r"message\??\.includes\('Read the schema again'\)", APP_JS));
}

#[test]
fn an_emptied_glossary_term_leaves_the_screen_once_saved() {
    // N2
    assert!(APP_JS.contains("if (!term.term) group.remove();"));
}

#[test]
fn the_sign_in_screen_has_its_own_title() {
    assert!(APP_JS.contains("document.title = 'Sign in - DB Schema Chat';"));
}

// Saved queries, PLAN.md step 5 task 3.

#[test]
fn this_is_correct_and_the_saved_list_are_on_the_screen() {
    // The button, its two texts, and no button on a saved answer.
    assert!(APP_JS.contains("form('This is correct'"));
    assert!(APP_JS.contains("'Saved. The same question is now answered without the AI.'"));
    assert!(APP_JS.contains("'To save a question, ask it in a new chat.'"));
    assert!(APP_JS.contains("if (answer.model === 'saved' || !answer.columns?.length) return null;"));
    // The result of "Run this SQL" sends the SQL that gave it.
    assert!(APP_JS.contains("correct(id, result, first, sql)"));
    // A saved answer is marked as one.
    assert!(APP_JS.contains("badge('Saved answer'"));
    // The list, behind its sidebar entry; Delete asks first.
    assert!(APP_JS.contains("saved: ['Saved', 'check', savedQuestions]"));
    assert!(APP_JS.contains("`Works for any ${q.period}`"));
    assert!(APP_JS.contains("`No longer works: ${q.problem}`"));
    assert!(APP_JS.contains("'Nothing saved yet.'"));
    assert!(matches(r"confirm\([\s\S]{0,200}api\('DELETE', `/workspaces/\$\{id\}/examples/", APP_JS));
}

// Saved questions and history, PLAN.md "Fix round after review 3272", screen notes.

#[test]
fn the_saved_and_history_screens_say_what_happened() {
    // After a save: the button stays off and reads Saved, the link to the list has the focus.
    assert!(APP_JS.contains("action.textContent = 'Saved';"));
    assert!(APP_JS.contains("action.disabled = spent;"));
    assert!(matches(r"'See saved questions'\);[\s\S]{0,300}link\.focus\(\);", APP_JS));
    assert!(APP_JS.contains("replaced ? 'Saved. It replaced an older saved question.'"));
    // The list: date lines, the two helps, distinct Delete names, how to change one.
    for text in [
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
    ] {
        assert!(APP_JS.contains(text), "{text}");
    }
    assert!(APP_JS.contains("error.code === 'ENGINE_NOT_RUNNING' &&"));
    // As `12 Mar 2026`, in the user's own time; some engines write "Sept" for en-GB.
    assert!(APP_JS.contains("'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ')"));
}

// The waiting screen and the example chips, PLAN.md step 6 task 2.

#[test]
fn the_waiting_screen_names_each_stage_and_saved_questions_come_first() {
    for text in [
        "el('span', {}, 'Starting...')",
        "`Waiting: the AI is answering another question... ${p.seconds} s`",
        "`Reading your question... ${p.seconds} s`",
        "`Writing the query... ${p.seconds} s, ${p.chars} characters so far`",
        "`Trying another way... ${p.seconds} s`",
        "`Running the query... ${p.seconds} s`",
        "`Usually about ${p.typicalSeconds} s on this computer.`",
        // Up to 3 saved questions that still work, else the generated ones, also when the list cannot be read.
        "kept.filter(q => !q.problem).slice(0, 3).map(q => q.question)",
        "mine.length ? mine : generated",
        "api('GET', `/workspaces/${id}/examples`).catch(() => [])",
        // A click fills the box and does not send.
        "button(text, 'chip', null, () => { question.value = text; fit(); question.focus(); })",
    ] {
        assert!(APP_JS.contains(text), "{text}");
    }
    assert!(matches(r"usual\.hidden = !\(p\.typicalSeconds > 0\)", APP_JS));
    assert!(!APP_JS.contains("Writing and checking the query..."));
}

// The narrowed promise, PLAN.md "After 11.7", option 1.

#[test]
fn a_free_answer_is_a_draft_and_checked_questions_come_first() {
    for text in [
        // A saved answer is not free: it gets none of the draft texts.
        "const free = answer.model !== 'saved';",
        "free && answer.status === 'answered' ? ['Draft', 'warn']",
        "if (free) reply.append(el('p', { className: 'muted' },",
        "'Draft from a small AI on this computer. It is often wrong. Have the SQL checked before you use the numbers.'",
        "if (free && hard.test(asked)) reply.append(callout('warn',",
        "'Questions like this are usually answered wrongly here. Ask someone who knows the data.'",
        // Whole words of the question, with the question a reply answers.
        r"const hard = /\b(compare|growth|running|rank|never|without)\b/i;",
        "const asked = replyTo ? `${before} ${userText}` : userText;",
        // The empty chat.
        "'Saved questions give checked answers. A new question gets a draft that you must check.'",
        "el('h3', { hidden: true }, 'Checked questions')",
        "checked.hidden = !mine.length;",
        "checked, examples].filter(Boolean)",
    ] {
        assert!(APP_JS.contains(text), "{text}");
    }
    for gone in ["Written by a small AI", "Ask in your own words."] {
        assert!(!APP_JS.contains(gone), "{gone}");
    }
}

#[test]
fn the_ai_setup_screen_says_what_leaves_this_computer() {
    // Ollama connects to the internet by itself, so "nothing is sent" is not ours to say.
    assert!(APP_JS.contains(
        "'The AI runs on this computer. This app sends your data to no other computer. Ollama, the program that runs the AI, makes its own internet connections.'"
    ));
    assert!(!APP_JS.contains("Your data is not sent anywhere"));
}

// The admin part, PLAN.md 12, task A4.

#[test]
fn adm_the_admin_page_has_its_sections() {
    for text in [
        // The link, and the sections everyone gets.
        "el('a', { href: '#/admin' }, icon('admin'), el('span', {}, 'Admin'))",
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
    // A password is kept nowhere: the browser stores the theme and the sign-in key only.
    for call in Regex::new(r"localStorage\.setItem\([^;]*;").unwrap().find_iter(APP_JS) {
        assert!(matches(r"'dbsc-theme', value\)|'dbsc-key', .*\.key\);", call.as_str()), "{}", call.as_str());
    }
    assert!(!APP_JS.contains("sessionStorage"));
}

// Task A6.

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

// Screen wording notes of that task.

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
fn notes3292_focus_goes_to_the_question_box_after_cancel() {
    // Both Cancel buttons leave the screen with their request, so the keyboard is put on the question box.
    assert_eq!(APP_JS.matches("if (cancel.signal.aborted) question.focus();").count(), 2);
}

// A-10: the sign-in key does not stay behind.

#[test]
fn a10_the_key_goes_when_sign_out_fails_and_on_a_401() {
    // Sign out: the failure of the call is caught, so the line after it runs.
    assert!(matches(r"api\('POST', '/auth/logout'\)\.catch\(\(\) => \{\}\);\s*localStorage\.removeItem\('dbsc-key'\);", APP_JS));
    // A 401 ends the sign-in it was asked with; a wrong password typed under Admin does not (BAD_LOGIN).
    assert!(matches(
        r"status === 401 && data\?\.error\?\.code !== 'BAD_LOGIN'\) \{[^}]*getItem\('dbsc-key'\) === key\) localStorage\.removeItem\('dbsc-key'\);[^}]*'#/login'",
        APP_JS
    ));
}

// PLAN.md 12.3, S4: no URL carries the sign-in key.

#[test]
fn s4_the_page_never_puts_the_key_into_a_url() {
    // One place calls the app, with a path alone, and the key goes in its header.
    assert_eq!(APP_JS.matches("fetch(").count(), 1);
    assert!(APP_JS.contains("await fetch('/api' + path, {"));
    assert_eq!(APP_JS.matches("'X-Dbsc-Key': key").count(), 1);
    // The stored key is read there only: once to send it, once to drop it after a 401.
    assert_eq!(APP_JS.matches("getItem('dbsc-key')").count(), 2);
    assert_eq!(Regex::new(r"\+ key\b|\$\{key\}\S*[?&]|[?&#](dbsc-)?key=").unwrap().find_iter(APP_JS).count(), 0);
}

// Screen checks of that task.

/// The rules of the narrow window: the text of the 48rem block.
fn narrow_css() -> &'static str {
    let block = &APP_CSS[APP_CSS.find("@media (max-width: 48rem)").unwrap()..];
    &block[..block.find("@media (prefers-reduced-motion").unwrap()]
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
fn e2e3387_a_stopped_app_gets_a_plain_message() {
    // D2: said in `api`, the one place that calls the app. A cancelled call stays what it was.
    let api = &APP_JS[APP_JS.find("async function api(").unwrap()..APP_JS.find("function field(").unwrap()];
    assert!(matches(
        r"try \{\s*response = await fetch\('/api' \+ path, \{[\s\S]*text = await response\.text\(\);\s*\} catch \(error\) \{\s*(//[^\n]*\s*)?if \(signal\?\.aborted\) throw error;\s*throw new Error\('The app is not running\. Start it, then try again\.'\);",
        api
    ));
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

// The cloud model, ADR 0002.

fn has(texts: &[&str]) {
    for text in texts {
        assert!(APP_JS.contains(text), "{text}");
    }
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
fn cloud_every_place_of_section_2_says_where_a_question_goes() {
    has(&[
        // Side bar.
        "`Cloud AI is on: ${to}. Questions and schema details leave this computer.`",
        "`Cloud AI is on: ${to}. Questions, schema details and sample values leave this computer.`",
        // AI setup.
        "'The AI runs on this computer. This app sends your data to no other computer. Ollama, the program that runs the AI, makes its own internet connections.'",
        "`The AI is ${model} at ${to}. Your questions and details of your schema are sent over the internet. Result rows are not sent.`",
        "`The AI is ${model} at ${to}. Your questions, details of your schema and sample values are sent over the internet. Result rows are not sent.`",
        // Upload.
        "'What you upload is read by the AI on this computer, together with your questions. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.'",
        "`With each question ${to} is sent what your uploads say about the tables it needs: names, meanings, description and glossary. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.`",
        "`With each question ${to} is sent what your uploads say about the tables it needs: names, meanings, description, glossary and value lists. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.`",
        // Settings.
        "'The AI, and how far a query may go.'",
        "'Runs on this computer. Choosing a model applies at once, from the next question.'",
        "`Answers come from ${model} at ${to}. The models below are not used while the cloud is on.`",
        "'Sample values. They only reach the AI on this computer. Default: on.'",
        "`Sample values. They are not sent to ${to} unless you also tick the box below. Default: on.`",
        "`Sample values. They are sent to ${to} with your questions. Default: on.`",
        // Ask: under the box, under an answer, while waiting.
        "`${chosen.name} AI, on this computer`",
        "`${model} at ${to}. Your question leaves this computer.`",
        "`${model} at ${to}. Your question and sample values leave this computer.`",
        "`Written by ${from.model} at ${from.to}. Check the SQL and the numbers before using them.`",
        "`Usually about ${p.typicalSeconds} s on this computer.`",
        "`Usually about ${p.typicalSeconds} s.`",
        // Unchanged, on the sign-in screen.
        "'Result rows are never sent to the model'",
    ]);
    // The local line under an answer is the narrowed one of PLAN.md "After 11.7", held by
    // `a_free_answer_is_a_draft_and_checked_questions_come_first`, not the older sentence of section 2.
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
        "'This workspace is answered on this computer only.'",
        "'This workspace is answered on this computer only, and no AI model is ready here. Set one up in AI setup, or untick the box in Settings.'",
        "'Workspaces kept on this computer use the model chosen below.'",
        // Disabled while the workspace stays here; Reset ticks it; anything but a stored false is ticked.
        "cloudValues.disabled = localOnly.checked;",
        "localOnly.checked = true;",
        "settings?.localOnly !== false",
        // A workspace that stays here is loaded like any local one; a cloud one is not.
        "if (chosen && !where.here) api('POST', '/ai/load')",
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
        // Sent with a question only when the screen said it goes to the cloud.
        "...(where.here ? { notice: where.cloud.notice, cloudModel: where.cloud.model, cloudValues: where.values } : {})",
        "error.code === 'CLOUD_CHANGED'",
        // With the cloud on, no local model is needed to go on.
        "next.disabled = !(ai.selected || cloudOf(ai).on);",
    ]);
}

/// The app reads no provider key from the environment, so the example file offers none (C-9).
#[test]
fn the_example_env_file_names_no_provider_key() {
    let example = include_str!("../../../.env.example");
    assert!(example.contains("APP_MASTER_KEY=") && !example.contains("API_KEY"));
}

/// Hosted review H-10: on a server the page says "this server", and that it is a demo.
#[test]
fn every_mention_of_this_computer_follows_the_mode() {
    // Comments, and the one line that does the replacing, show nothing.
    for line in APP_JS.lines().filter(|line| !line.trim_start().starts_with("//") && !line.starts_with("const here =")) {
        if let Some(at) = line.find("his computer") {
            assert!(line[..at].contains("here("), "{line}");
        }
    }
    assert!(APP_JS.contains("text.replaceAll('this computer', 'this server')"));
}

#[test]
fn a_public_page_says_it_is_a_demo_and_what_is_kept() {
    for words in [
        "demo",
        "sample data",
        "nothing private",
        "uploads, questions and SQL are kept on this server",
        "reset your password",
        // How to read what an answer says about dates.
        "saved answer",
        "counted from today",
        "other dates",
        "wrong rows",
    ] {
        let line = APP_JS.lines().find(|line| line.contains("const DEMO_NOTICE")).expect("the notice");
        assert!(line.to_lowercase().contains(&words.to_lowercase()), "{words}: {line}");
    }
    // Whole on the sign-in screen; above every screen where something is typed, the short line with the whole notice
    // behind "More".
    assert!(APP_JS.contains("open ? registerRow : el('p', { className: 'muted' }, here('New accounts are closed on this computer.'))), demoNotice(), themeSwitch()"));
    assert!(APP_JS.contains("view.append(shortDemoNotice() || '')"));
}

// An engine on another host, and public mode (ADR 0005, 4).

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
    assert!(matches(r"hosted \? null : el\('p', \{ className: 'muted' \}, 'Before you connect a real database", APP_JS));
}

#[test]
fn the_ai_step_never_stops_a_person_who_cannot_set_the_model_up() {
    assert!(APP_JS.contains("if (away(ai)) next.disabled = false;"));
    assert!(APP_JS.contains("ai: away(ai) || !!ai.selected"));
}

#[test]
fn a_signed_out_page_asks_for_nothing_that_needs_a_sign_in() {
    assert!(APP_JS.contains("!('dbsc-key' in localStorage)"));
    assert!(!APP_JS.contains("Promise.all([api('GET', '/auth/me')"));
}

#[test]
fn long_trailing_zeros_are_left_out_and_the_exact_value_stays() {
    assert!(APP_JS.contains(r"const LONG_ZEROS = /^(-?\d+)\.(\d*[1-9])?0{6,}$/;"));
    assert!(APP_JS.contains("title: exact"));
    assert!(APP_JS.contains("'no data'"));
}

#[test]
fn a_narrow_window_shows_the_demo_notice_first_and_wraps_a_wide_value() {
    assert!(matches(r"@media \(max-width: 48rem\)[\s\S]*\.signin \.notice \{ order: -1; \}", APP_CSS));
    assert!(matches(r"@media \(max-width: 48rem\)[\s\S]*\.result td \{[^}]*overflow-wrap: anywhere", APP_CSS));
}

// A workspace without a database connection, ADR 0006.

/// The text of the page from one function to the next.
fn part(from: &str, to: &str) -> &'static str {
    let start = APP_JS.find(from).unwrap_or_else(|| panic!("{from}"));
    &APP_JS[start..start + APP_JS[start..].find(to).unwrap_or_else(|| panic!("{to}"))]
}

#[test]
fn nc_the_connection_screen_offers_a_schema_file_outside_the_demo() {
    has(&[
        "'I can connect the database'",
        "'I have no connection: use a schema file'",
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
        "takesSchemaFile() ? 'Connect a database or add a schema file first.' : 'Connect a database first.'",
        "takesSchemaFile() ? ' or add a schema file before you ask your first question.' : ' before you ask your first question.'",
        "up to ${hosted ? '128 KB' : '2 MB'}",
    ]);
    assert!(APP_JS.contains("const offerRemove = !hosted && workspace.canDelete !== false;"));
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
fn nc_the_screen_says_where_the_schema_came_from() {
    has(&[
        "`Schema from the file ${workspace.schemaFile ?? 'you gave'}",
        "'Schema read from the database'",
        "'Schema file, not connected'",
    ]);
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
fn nc_sql_that_is_not_run_has_no_run_no_result_and_no_save() {
    has(&[
        "not_run: ['Draft, not run', 'warn']",
        "'Not run: this workspace has no database connection.'",
        // No Run button without a connection; the SQL is open and can be copied.
        "const noRun = !workspace.hasConnection;",
        "!noRun && run, toggle, copyButton(() => editor.value)",
        "block.open = answer.status === 'not_run';",
        "not_run: ['Checked, not run',",
        "'Saving works once a database is connected.",
        "'No database is connected. A new question gets SQL as a draft, checked against your schema and not run.'",
    ]);
    // The result table needs columns, and a not run answer has none; so has the save.
    assert!(part("function resultTable(", "function outcome(").contains("if (!answer.columns?.length) return null;"));
}

#[test]
fn nc_an_engine_on_another_host_is_not_called_this_computer() {
    // Outside public mode: there "this computer" already reads "this server".
    assert!(APP_JS.contains("far: ai?.engine?.remote === true && !hosted,"));
    has(&[
        "'This workspace is answered without the cloud, by the AI model on another computer.'",
        "'Answer this database without the cloud'",
        "'Sample values. They only reach the AI model on another computer. Default: on.'",
        "'Draft from a small AI on another computer. It is often wrong. Have the SQL checked before you use the numbers.'",
        "'Off. Every question is answered by the AI model on another computer.'",
        "'Do not send to the cloud'",
    ]);
}

// Easier screens, PLAN.md 15.

#[test]
fn v1_a_workspace_is_deleted_from_its_card_and_from_settings() {
    has(&[
        // The card and the end of Settings open the box of Admin.
        "deleteBox(w, remove, () => afterDelete(w.name))",
        "card('Delete this workspace'",
        "'Removes this workspace from the app. Your database is not touched.'",
        "deleteBox({ ...workspace, id }, drop, () => afterDelete(workspace.name))",
        // Public mode only, for a connected workspace.
        "hosted && workspace.hasConnection && el('p', {}, 'This is a demo. Without the sample password you cannot connect the sample again.')",
        // Afterwards the Workspaces screen opens and says so, with no workspace chosen.
        "`The workspace ${name} was deleted.`",
        "location.hash = '#/workspaces';",
    ]);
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
        "'Foreign key'",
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
        // A new chat: the wrong SQL is not context for the next one.
        "pick.value = '';\n    await load();",
    ]);
    // One text changes in a document read just now, and it is a person's.
    let save = part("function saveMeaning(", "function described(");
    for text in ["api('GET', `/workspaces/${id}/knowledge`)", "target.origin = 'user';", "{ version, doc }"] {
        assert!(save.contains(text), "{text}");
    }
}

#[test]
fn v9_plain_words_and_the_next_step() {
    has(&[
        // 1. A card says the next step.
        "'Next: connect the database'",
        "'Next: read the schema'",
        "'Ready to ask'",
        // 2. The same names everywhere.
        "review: ['Your tables', 'schema', review]",
        "head('What the app knows', 'Correct anything that is wrong, then save.')",
        "['connect', file ? 'Schema' : 'Connection'], ['upload', 'Files'], ['review', 'Check'], ['ask', 'Ask']",
        "'Next: check what the app knows'",
        // 3. What a file changed.
        "'Nothing new in this file.'",
        "`Added ${count(r.added)}.`",
        "'See them in Your tables'",
        // 4. No "DDL".
        "table definitions (CREATE TABLE)",
        // 5. The list of chats.
        "el('option', { value: '' }, 'Earlier chats')",
        // 6. No model.
        "'New questions cannot be answered now. Saved questions still work.'",
        // 7. After the first read, and files are optional.
        "button('Start asking', 'primary', null",
        "'Next: add files that explain the data (optional)'",
    ]);
    assert!(!APP_JS.contains("DDL"));
    assert!(!APP_JS.contains("Schema knowledge'"));
    // 8. The save says what it means; Settings keeps its own word.
    assert!(
        part("async function review(", "// ---- AI on this computer ----")
            .contains("return 'Saved. The next question uses it.';")
    );
}

#[test]
fn v10_a_phone_has_a_one_row_menu_and_a_short_demo_notice() {
    has(&[
        "button('Menu', 'small menu', null",
        "menu.setAttribute('aria-expanded', String(open));",
        "'Demo for sample data only. Type nothing private. Check dates in answers. '",
        "el('span', { className: 'more' }, 'More')), el('p', {}, DEMO_NOTICE)",
    ]);
    // Closed, the side bar of a narrow window is one row; no screen is wider than a small phone.
    assert!(narrow_css().contains("#side:not(.open) > :is(select, nav, .account) { display: none; }"));
    assert!(APP_CSS.contains("repeat(auto-fit, minmax(min(17rem, 100%), 1fr))"));
    assert!(APP_CSS.contains("repeat(auto-fill, minmax(min(14rem, 100%), 1fr))"));
    assert!(APP_CSS.contains(".menu { display: none; }"));
}

#[test]
fn v6_a_source_names_its_file_when_one_is_kept() {
    has(&[
        "function sourceLabel(origin, meaning, workspace, file)",
        "if (file) return `From the file ${file}`;",
        "function joinLabel(origin, file)",
        "file ? `${kind}, from the file ${file}` : kind",
        // Your tables: tables, columns, glossary words and joins. The names in an answer: the same two.
        "sourceLabel(target.origin, target[key], workspace, target.file)",
        "sourceLabel(c.origin, c.meaning, workspace, c.file)",
        "sourceLabel(term.origin, term.meaning, workspace, term.file)",
        "sourceLabel(origin(), item.meaning, workspace, item.file)",
        "badge(joinLabel(j.origin, j.file))",
    ]);
}

#[test]
fn v7_a_join_can_be_marked_wrong_and_ticked_back() {
    has(&[
        "'This join is wrong'",
        "'Not used in questions'",
        "'A wrong join is no longer suggested to the model. SQL that uses it is not refused.'",
        "j.excluded = wrong.checked;",
    ]);
    // Your tables: every join has the box, a foreign key too; only a guess has Remove.
    let review = part("async function review(", "// ---- AI on this computer ----");
    assert!(review.contains("check('This join is wrong', j.excluded)"));
    assert!(review.contains("wrongRow, confirmRow, j.origin !== 'fk' && removeRow"));
    assert!(review.contains("error.code === 'STALE'"));
    // From an answer: one join changes in a document read just now; a refusal leaves the box as it was.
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
    // From Your tables, and for nobody who may not give a file.
    let review = part("async function review(", "// ---- AI on this computer ----");
    assert!(review.contains("fromFile(workspace) && takesSchemaFile()"));
    assert!(review.contains("'Add tables from a file'"));
}

#[test]
fn a_prepared_demo_workspace_offers_no_delete_and_says_why() {
    has(&[
        "const keptForDemo = 'This workspace was prepared for the demo and cannot be deleted, because the sample could not be connected again.';",
        // The card, the end of Settings, Admin and the Connection screen.
        "w.canDelete === false ? el('p', { className: 'muted' }, keptForDemo) : remove",
        "if (workspace.canDelete === false) return card('Delete this workspace', el('p', { className: 'muted' }, keptForDemo));",
        "const offerRemove = !hosted && workspace.canDelete !== false;",
        "workspace.canDelete === false && el('p', { className: 'muted' }, keptForDemo)",
    ]);
    assert!(part("function myWorkspaces(", "function deletedWorkspaces(").contains("w.canDelete === false"));
}

#[test]
fn a_draft_not_run_shows_the_checked_sql() {
    // Shown, edited and copied from one place: the checked text, or the model's own for an older answer.
    let block = part("const sqlBlock = ", "const show = ");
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
    let block = part("const sqlBlock = ", "const show = ");
    assert!(block.contains("editor.addEventListener('input', reread);"));
    // An unchanged list is not drawn again, so that a panel opened under it stays open.
    let list = part("function usedInAnswer(", "async function ask(");
    assert!(list.contains("if (key === drawn) return;"));
}

#[test]
fn a_long_file_name_in_a_badge_wraps() {
    // A file name can be 200 characters with no space, and a join badge shows it.
    let badge = APP_CSS.lines().find(|line| line.starts_with(".badge {")).expect("the badge rule");
    assert!(!badge.contains("nowrap"), "{badge}");
    assert!(badge.contains("max-width: 100%;"));
    assert!(badge.contains("overflow-wrap: anywhere;"));
    // Beside the badges, the line under a text and the line about the schema name a file too, also in a wide window.
    assert!(APP_CSS.contains(".source { margin-top: var(--s1); overflow-wrap: anywhere; }"));
    assert!(APP_CSS.contains("p { margin: 0 0 var(--s3); text-wrap: pretty; overflow-wrap: anywhere; }"));
}

#[test]
fn a_workspace_without_a_connection_is_not_asked_for_one() {
    // The request would answer 404, which the browser logs as an error.
    assert!(APP_JS.contains("(await workspace).hasConnection\n  ? api('GET', `/workspaces/${id}/connection`)"));
    assert_eq!(APP_JS.matches("/connection`)").count(), 2, "the one read, and the removal");
    // Every screen hands it the workspace it reads.
    assert_eq!(APP_JS.matches("connectionOf(id)").count(), 0);
    assert_eq!(APP_JS.matches("connectionOf(id, own)").count(), 4);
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
fn a_draft_says_that_the_row_limit_is_added_when_it_runs() {
    // The checked text has no limit of its own: the app stops reading at the row limit of the workspace.
    has(&["'The row limit is applied when the app runs the SQL. It is not part of this text.'"]);
}

#[test]
fn the_read_from_line_is_not_shown_over_the_run_of_an_edited_sql() {
    // "Read from" names the tables of the answer's own SQL, and the answer of a run does not name them.
    let show = part("const show = (userText", "const status = el(");
    assert!(show.contains("const lead = text && el('p', { className: 'lead' }, text);"));
    assert!(show.contains("const ran = edited => { if (text.startsWith('Read from:')) lead.hidden = edited; };"));
    assert!(show.contains("sqlBlock(answer, after, first, () => redraw(), ran, link)"));
    // Told before the request, so that the old line is not left over an error or the new rows.
    let block = part("const sqlBlock = ", "const show = ");
    assert!(block.contains("const asShown = editor.value;"));
    let told = block.find("ran(editor.value !== asShown);").expect("told");
    assert!(told < block.find("await api('POST', `/workspaces/${id}/run`").expect("the run"));
}

// The binary serves one script and one style sheet, joined from files in `web/` (src/lib.rs). Every file must be in,
// once, and in this order: the files are one script, so a value must be defined before the code that runs it.
const SCRIPTS: &[&str] = &[
    "core.js",
    "cloud.js",
    "shell.js",
    "workspaces.js",
    "schema.js",
    "review.js",
    "models.js",
    "superset.js",
    "settings.js",
    "answer.js",
    "names.js",
    "chat.js",
    "saved.js",
    "admin.js",
    "starters.js",
    "clarify.js",
    "chats.js",
    "results.js",
    "guide.js",
    "explain.js",
    "feedback.js",
    "map.js",
    "tablemap.js",
    "diagram.js",
    "answermap.js",
    "main.js",
];
const STYLES: &[&str] = &["app.css", "results.css", "chat.css", "guide.css", "map.css", "answermap.css"];

#[test]
fn every_screen_file_is_served_once_and_in_order() {
    let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    for (extension, parts, served) in [("js", SCRIPTS, APP_JS), ("css", STYLES, APP_CSS)] {
        let read = |name: &&str| std::fs::read_to_string(web.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let texts: Vec<String> = parts.iter().map(read).collect();
        for (name, text) in parts.iter().zip(&texts) {
            assert!(text.ends_with('\n'), "{name} must end with a new line");
        }
        assert!(texts.concat() == served, "the served {extension} is not these files in this order");
        for entry in std::fs::read_dir(&web).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            // theme.js is served on its own: it runs before the page is drawn.
            if name.ends_with(&format!(".{extension}")) && name != "theme.js" {
                assert!(parts.contains(&name.as_str()), "web/{name} is not served");
            }
        }
    }
}

// Places where a later part of the screen is added without editing the screen around it.
#[test]
fn every_screen_hook_is_defined_once_and_called() {
    for hook in ["starters", "tableChoice", "chatTools", "resultTools", "firstSteps", "sqlMeaning", "thumbs"] {
        let defined = APP_JS.matches(&format!("function {hook}(")).count();
        assert_eq!(defined, 1, "{hook} must be defined once");
        assert!(APP_JS.matches(&format!("{hook}(")).count() > 1, "{hook} is never called");
    }
}
