//! UiAssetTests.cs: rules the plain static UI must keep (docs/DESIGN.md), over what the binary serves.

#[path = "common/screen.rs"]
mod screen;

use dbsc_web::{APP_CSS, APP_JS, INDEX_HTML, THEME_JS};
use regex::Regex;
use screen::{has, matches};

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

/// Two styles (docs/NEW-LOOK.md 3.2): Calm needs nothing, and the one stored word that is accepted is "friendly".
#[test]
fn the_style_is_applied_before_the_first_paint_and_only_a_known_name() {
    assert!(
        THEME_JS.contains(
            "if (localStorage.getItem('dbsc-style') === 'friendly') document.documentElement.dataset.style = 'friendly';"
        )
    );
    assert!(APP_CSS.contains(":root[data-style=\"friendly\"] {"));
    // The security header allows no style written on an element.
    assert!(!matches(r"\.style\.cssText|setAttribute\('style'", APP_JS));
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

#[test]
fn e2e3387_a_stopped_app_gets_a_plain_message() {
    // D2: said in `api`, the one place that calls the app. A cancelled call stays what it was.
    let api = &APP_JS[APP_JS.find("async function api(").unwrap()..APP_JS.find("function field(").unwrap()];
    assert!(matches(
        r"try \{\s*response = await fetch\('/api' \+ path, \{[\s\S]*text = await response\.text\(\);\s*\} catch \(error\) \{\s*(//[^\n]*\s*)?if \(signal\?\.aborted\) throw error;\s*throw new Error\('The app is not running\. Start it, then try again\.'\);",
        api
    ));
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
    // On the sign-in screen and above every screen where something is typed: the short line, with the whole notice
    // behind "More".
    assert!(APP_JS.contains("open ? registerRow : el('p', { className: 'muted' }, here('New accounts are closed on this computer.'))), shortDemoNotice('Demo for sample data only. Type nothing private: the owner of this server can see what you enter. '), themeSwitch()"));
    assert!(APP_JS.contains("view.append(shortDemoNotice() || '')"));
}

#[test]
fn a_signed_out_page_asks_for_nothing_that_needs_a_sign_in() {
    assert!(APP_JS.contains("!('dbsc-key' in localStorage)"));
    assert!(!APP_JS.contains("Promise.all([api('GET', '/auth/me')"));
}

#[test]
fn v10_a_phone_has_a_bottom_bar_and_a_short_demo_notice() {
    has(&[
        // The four places of the top bar. "More" opens by keyboard, says whether it is open, and closes on Escape.
        "const opener = button('More', 'more-button', 'more', () => setOpen(panel.hidden));",
        "opener.setAttribute('aria-expanded', String(open));",
        "if (event.key !== 'Escape' || panel.hidden) return;",
        "opener.focus();",
        "el('nav', { className: 'nav', ariaLabel: 'Main' }",
        "'Demo for sample data only. Type nothing private. Check dates in answers. '",
        "el('span', { className: 'more' }, 'More')), el('p', {}, DEMO_NOTICE)",
    ]);
    // On a phone the four places stand at the bottom; no screen is wider than a small phone.
    assert!(matches(r"@media \(max-width: 52rem\) \{[\s\S]*?\.nav \{ position: fixed;", APP_CSS));
    assert!(APP_CSS.contains("repeat(auto-fit, minmax(min(17rem, 100%), 1fr))"));
    // Home: its columns and the text of a workspace row may shrink to the window, and long names wrap.
    for rule in [
        ".cols2 { display: grid; grid-template-columns: minmax(0, 1fr);",
        ".space { flex: 1 1 0; min-width: 0;",
        ".space > * { max-width: 100%; overflow-wrap: anywhere; }",
    ] {
        assert!(APP_CSS.contains(rule), "missing: {rule}");
    }
}

/// docs/NEW-LOOK.md 3.1: the bar holds no workspace box; a screen names its workspace under its title, and the link
/// goes to Home to switch.
#[test]
fn the_workspace_is_named_under_the_title_and_not_in_the_bar() {
    assert!(!APP_JS.contains("ariaLabel: 'Workspace'") && !APP_CSS.contains(".picker"));
    has(&[
        "el('p', { className: 'small muted' }, 'Workspace: ', el('a', { href: '#/workspaces' }, workspace.name), ' (change)')",
        "el('div', { className: 'title' }, el('h1', {}, title), workspaceLine(workspace))",
        "title.nodeType ? title : el('h1', {}, title)",
    ]);
}

/// docs/NEW-LOOK.md 3.1: the top bar keeps every screen in reach.
#[test]
fn the_top_bar_reaches_every_screen() {
    has(&[
        "place('#/workspaces', 'Home', 'home'",
        "'Chat', 'chat'",
        "'Your tables', 'schema'",
        "['upload', 'connect', 'saved', 'history', 'ai', 'settings']",
        "connect: ['Database', 'plug', connect]",
        // Chat and Your tables take the workspace of the address, else the last one, else the one Home picks (ui_guide).
        "barWorkspace(list, id, last, hosted)",
        // Without a workspace, More offers the look of the app.
        "'#/settings'",
        "place('#/admin', 'Admin',",
        "card('Appearance'",
    ]);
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
    assert!(APP_CSS.contains("p { margin: 0 0 var(--s2); text-wrap: pretty; overflow-wrap: anywhere; }"));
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
fn notes3292_focus_goes_to_the_question_box_after_cancel() {
    // Both Cancel buttons leave the screen with their request, so the keyboard is put on the question box.
    assert!(APP_JS.contains("if (cancel.signal.aborted) question.focus();"));
    // Not for a run that was stopped because its chat was left: that one is not on the screen any more.
    assert!(APP_JS.contains("if (cancel.signal.aborted && after.isConnected) question.focus();"));
}

#[test]
fn cloud_the_line_of_the_top_bar_says_where_a_question_goes() {
    has(&[
        "`Cloud AI is on: ${to}. Questions and schema details leave this computer.`",
        "`Cloud AI is on: ${to}. Questions, schema details and sample values leave this computer.`",
        "'This workspace is answered on this computer only.'",
        "'This workspace is answered without the cloud, by the AI model on another computer.'",
    ]);
}

/// The app reads no provider key from the environment, so the example file offers none (C-9).
#[test]
fn the_example_env_file_names_no_provider_key() {
    let example = include_str!("../../../.env.example");
    assert!(example.contains("APP_MASTER_KEY=") && !example.contains("API_KEY"));
}

#[test]
fn a_password_is_kept_nowhere_in_the_browser() {
    // The browser stores the theme, the style, the width of the menu, the number of the last workspace and the sign-in key only.
    for call in Regex::new(r"localStorage\.setItem\([^;]*;").unwrap().find_iter(APP_JS) {
        let known = r"'dbsc-menu', menuShown\(\) === 'open' \? 'rail' : 'open'\)|'dbsc-theme', value\)|'dbsc-style', value\)|'dbsc-workspace', String\(Number\(id\)\)\)|'dbsc-key', .*\.key\);";
        assert!(matches(known, call.as_str()), "{}", call.as_str());
    }
    assert!(!APP_JS.contains("sessionStorage"));
}

#[test]
fn v9_the_same_names_everywhere() {
    has(&[
        "review: ['Your tables', 'schema', review]",
        "saved: ['Saved', 'check', savedQuestions]",
        // The same three steps as on Home.
        "['Add your database', 'Or try the sample shop.', 'connect']",
        "['Check your tables', 'Fix any wrong description.', 'review']",
        "['Ask a question', 'Like you would ask a colleague.', 'ask']",
    ]);
    assert!(!APP_JS.contains("DDL"));
    assert!(!APP_JS.contains("Schema knowledge'"));
}

// The binary serves one script and one style sheet, joined from files in `web/` (src/lib.rs). Every file must be in,
// once, and in this order: the files are one script, so a value must be defined before the code that runs it.
const SCRIPTS: &[&str] = &[
    "core.js",
    "popup.js",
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
    "example.js",
    "main.js",
];
const STYLES: &[&str] =
    &["app.css", "shell.css", "results.css", "chat.css", "guide.css", "tables.css", "pages.css", "map.css", "answermap.css"];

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
