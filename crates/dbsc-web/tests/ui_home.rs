//! Home and sign-in, over what the binary serves (docs/NEW-LOOK.md, lane A).

#[path = "common/screen.rs"]
mod screen;

use dbsc_web::{APP_CSS, APP_JS};
use screen::{has, matches, part};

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
    has(&[
        "shortDemoNotice('Demo for sample data only. Type nothing private: the owner of this server can see what you enter. '), themeSwitch()",
    ]);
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
        // The reason stands behind the "!" of the card.
        "w.canDelete === false ? info(keptForDemo) : remove",
    ]);
}

#[test]
fn home_uses_only_what_the_api_already_gives() {
    has(&["api('GET', `/workspaces/${open.id}/knowledge`)", "starterMade(doc)"]);
    assert!(APP_JS.contains("guideRead(list, path => api('GET', path))"));
}

#[test]
fn a_question_asked_on_home_is_sent_once_and_a_recent_one_only_opens() {
    has(&[
        // A recent question opens its chat; without a number its words go to the box.
        "el('a', { href: `#/w/${w.id}/ask?chat=${c.id}` }, ...words)",
        "askInChat(w.id, c.title)",
        // Typed, picked from the tiles, or "Run again": sent, and a second press while leaving sends nothing more.
        "once(() => askFromHome(chosen.id, words, told ? goes.textContent : '', asking))",
        "once(() => askFromHome(open.id, text, told ? goes.textContent : '', tiles))",
        "runAgain(q.workspace.id, q.question, savedBox)",
        "if (sent) return;",
        "if (!words) return input.focus();",
        // The hook of Chat: nothing is sent unless asked for, and the question never goes into the address.
        "function askInChat(id, question, send = false) {",
        "const address = `#/w/${id}/ask`;",
        "if (next.send) send.requestSubmit();",
    ]);
}

#[test]
fn the_ask_box_is_named_and_asks_the_workspace_that_is_chosen() {
    has(&[
        "input.setAttribute('aria-labelledby', 'h-ask');",
        "ariaLabel: 'Workspace to ask'",
        "if (where) where.value = String(open.id);",
        // A workspace from a file gives no numbers, and the box says so.
        "note.hidden = !fromFile(chosen);",
    ]);
}

#[test]
fn a_card_offers_ask_and_your_tables_and_a_card_for_a_new_workspace_ends_the_grid() {
    has(&["`#/w/${w.id}/review`", "`${next} in ${w.name}`", "el('li', { className: 'new-card' }"]);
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

#[test]
fn the_next_step_line_and_the_cards_say_the_state_in_plain_words() {
    assert!(APP_CSS.contains(".page.home .nextline p { max-width: none; }"));
    has(&[
        "shortBadge('From a file', 'From a file, no database')",
        "shortBadge('Not read yet', 'Connected, tables not read yet', 'warn')",
    ]);
}

#[test]
fn home_says_where_a_question_goes_in_the_words_of_chat() {
    let line = part("function whereLine(", "const dollars = ");
    let script = format!(
        "const here = t => t, away = () => false;\n{line}\n\
         const ai = {{ models: [{{ id: 'm', name: 'Small' }}], selected: 'm', engine: {{ state: 'running' }} }};\n\
         const cloud = {{ to: 'Acme', name: 'Big', far: false }};\n\
         process.stdout.write(JSON.stringify([{{ cloud }}, {{ cloud, here: true }}, {{ cloud, here: true, values: true }}].map(w => whereLine(ai, w))));\n"
    );
    let out = std::process::Command::new("node").arg("-e").arg(script).output().expect("node is needed");
    assert!(out.status.success(), "node failed");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        r#"["Small AI, on this computer","Big at Acme. Your question leaves this computer.","Big at Acme. Your question and sample values leave this computer."]"#
    );
    // One helper for both screens, and Home says it for the chosen workspace.
    has(&["const source = whereLine(ai, where);", "goes.textContent = whereLine(ai, whereOf(ai, workspace.settings));"]);
}

// What a press on Home hands to Chat: [workspace, question, send]. `press` is run in Node over the real code, with
// the AI on this computer, on another one, in the cloud, and with a state that cannot be read.
fn pressed(press: &str) -> String {
    let where_of = part("function cloudOf(", "const dollars = ");
    let presses = part("// ---- where a press goes ----", "// ---- end of where a press goes ----");
    let script = format!(
        "const here = t => t, away = () => false, hosted = false, services = {{ acme: 'Acme' }};\n{where_of}\n{presses}\n\
         const local = {{ models: [{{ id: 'm', name: 'Small' }}], selected: 'm', engine: {{ state: 'running' }} }};\n\
         const states = [local, {{ ...local, engine: {{ state: 'running', remote: true }} }},\n\
           {{ ...local, cloud: {{ on: true, provider: 'acme', name: 'Big' }} }}, null];\n\
         let ai;\n\
         const api = async (method, path) => {{ if (!ai) throw new Error('down'); return path === '/ai' ? ai : {{ settings: {{ localOnly: false }} }}; }};\n\
         const out = [];\n\
         const askInChat = (...a) => out.push(a);\n\
         const screen = {{ isConnected: true }};\n\
         (async () => {{ {press}\n process.stdout.write(JSON.stringify(out)); }})();\n"
    );
    let out = std::process::Command::new("node").arg("-e").arg(script).output().expect("node is needed");
    assert!(out.status.success(), "node failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn run_again_sends_by_itself_only_when_the_ai_is_on_this_computer() {
    assert_eq!(
        pressed("for (ai of states) await runAgain(7, 'q', screen);"),
        r#"[[7,"q",true],[7,"q",false],[7,"q",false],[7,"q",false]]"#
    );
    // The person has left Home meanwhile: nothing pulls them to Chat.
    assert_eq!(pressed("ai = local; await runAgain(7, 'q', { isConnected: false });"), "[]");
}

#[test]
fn a_press_on_home_sends_only_when_the_line_on_screen_still_holds() {
    let line = "const line = 'Small AI, on this computer';";
    assert_eq!(
        pressed(&format!("{line} for (ai of states) await askFromHome(7, 'q', line, screen);")),
        r#"[[7,"q",true],[7,"q",false],[7,"q",false],[7,"q",false]]"#
    );
    // No line on screen yet: the words go to Chat unsent.
    assert_eq!(pressed("ai = local; await askFromHome(7, 'q', '', screen);"), r#"[[7,"q",false]]"#);
}

#[test]
fn until_the_line_is_there_a_press_on_home_sends_nothing() {
    // Not told at first, and again not told from the moment another workspace is chosen.
    has(&["let told = false;", "[told, goes.textContent] = [false, ''];"]);
}
