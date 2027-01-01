//! The shared popup parts (web/popup.js, docs/NEW-LOOK.md 9) and the side menu. The parts are run with `node` over a
//! small stand-in for the page, because what matters is what they do; so these tests need `node` on the PATH.

#[path = "common/screen.rs"]
mod screen;

use std::io::Write;
use std::process::{Command, Stdio};

use dbsc_web::{APP_CSS, APP_JS};
use screen::{has, matches, part};
use serde_json::{Value, json};

/// Elements that keep what is appended, their listeners and whether a dialog is open.
const PAGE: &str = r#"
class Node_ {
  constructor(tag) { this.tag = tag; this.children = []; this.attributes = {}; this.on = {}; this.style = {}; this.parent = null; }
  append(...nodes) { for (const n of nodes) { if (n instanceof Node_) { n.remove(); n.parent = this; } this.children.push(n); } }
  remove() { if (this.parent) this.parent.children = this.parent.children.filter(c => c !== this); this.parent = null; }
  replaceChildren(...nodes) { for (const c of [...this.children]) if (c instanceof Node_) c.remove(); this.children = []; this.append(...nodes); }
  get textContent() { return this.children.map(c => (c instanceof Node_ ? c.textContent : c)).join(''); }
  set textContent(text) { this.replaceChildren(text); }
  get all() { return this.children.filter(c => c instanceof Node_).flatMap(c => [c, ...c.all]); }
  get isConnected() { return this === document.body || !!this.parent?.isConnected; }
  contains(node) { return node === this || this.all.includes(node); }
  setAttribute(name, value) { this.attributes[name] = String(value); }
  addEventListener(type, run) { (this.on[type] ??= []).push(run); }
  removeEventListener(type, run) { this.on[type] = (this.on[type] ?? []).filter(r => r !== run); }
  fire(type, more = {}) {
    const event = { target: this, prevented: false, preventDefault() { this.prevented = true; }, stopPropagation() {}, ...more };
    for (const run of this.on[type] ?? []) run(event);
    return event;
  }
  querySelector(list) {
    if (list === ':popover-open') return this.all.find(n => n.popoverOpen) ?? null;
    const tags = list.split(',').map(s => s.trim().split(/[:[.]/)[0]);
    return this.all.find(n => tags.includes(n.tag)) ?? null;
  }
  focus() { document.activeElement = this; }
  showModal() { this.open = true; }
  close() { this.open = false; }
}
const document = {
  createElement: tag => new Node_(tag),
  createElementNS: (space, tag) => new Node_(tag),
  querySelector: () => null,
  querySelectorAll: () => document.body.all.filter(n => n.tag === 'dialog' && n.open),
  body: new Node_('body'),
  activeElement: null,
};
const window = new Node_('window');
let asked = 0;
let answer = false;
const confirm = () => { asked++; return answer; };
const editState = { unsaved: null };
const hosted = false;
const here = text => text;
const location = { hash: '' };
const find = (root, test) => root.all.find(test);
const named = (root, words) => find(root, n => n.tag === 'button' && (n.textContent === words || n.ariaLabel === words));
const dialog = () => find(document.body, n => n.tag === 'dialog');
const tick = () => new Promise(done => setTimeout(done, 5));
"#;

/// What the script `body` returns, after the helpers of the served script and the popup parts.
fn run(body: &str) -> Value {
    let script = format!(
        "{PAGE}\n{}\n{}\n{}\n(async () => {{ {body} }})().then(v => {{ process.stdout.write(JSON.stringify(v)); process.exit(0); }});\n",
        part("function el(", "async function api("),
        part("function field(", "// Wraps rows in a form"),
        part("// ---- popup parts ----", "// ---- end of popup parts ----"),
    );
    let mut node = Command::new("node")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("node is needed to run the screen's script");
    node.stdin.take().expect("stdin").write_all(script.as_bytes()).expect("script sent");
    let out = node.wait_with_output().expect("node ran");
    assert!(out.status.success(), "node failed");
    serde_json::from_slice(&out.stdout).expect("JSON")
}

/// A popup with one field, opened from a button; `save` and `changed` come from the test.
const OPEN: &str = r#"
const opener = el('button', {});
document.body.append(opener);
opener.focus();
let dirty = false, calls = 0, result = 'open', fail = null, hold = null;
const input = el('input', {});
const save = () => { calls++; if (fail) throw new Error(fail); return hold; };
const popup = (extra) => editPopup({ title: 'Change <b>', body: input, save, changed: () => dirty, extra }).then(v => { result = v; });
"#;

#[test]
fn the_info_button_keeps_its_words_as_text() {
    let got = run(r#"
        const node = info(['<img src=x>', 'Second.']);
        const button = find(node, n => n.tag === 'button');
        const pop = find(node, n => n.popover === 'auto');
        pop.getBoundingClientRect = button.getBoundingClientRect = () => ({ left: 0, top: 0, bottom: 20, width: 10, height: 10 });
        window.innerWidth = 300; window.innerHeight = 300;
        const before = button.attributes['aria-expanded'];
        pop.fire('toggle', { newState: 'open' });
        const opened = button.attributes['aria-expanded'];
        pop.fire('toggle', { newState: 'closed' });
        return { name: button.ariaLabel, type: button.type, text: button.textContent, paragraphs: pop.children.map(c => c.textContent),
          target: button.popoverTargetElement === pop, states: [before, opened, button.attributes['aria-expanded']],
          listening: (window.on.resize ?? []).length, styled: node.all.some(n => 'style' in n.attributes) };
    "#);
    assert_eq!(
        got,
        json!({ "name": "More about this", "type": "button", "text": "!", "paragraphs": ["<img src=x>", "Second."],
            "target": true, "states": ["false", "true", "false"], "listening": 0, "styled": false })
    );
}

#[test]
fn the_info_box_stays_inside_the_window() {
    let got = run(r#"
        const view = { width: 360, height: 800 };
        const size = { width: 300, height: 100 };
        return [
          popPlace({ left: 10, top: 10, bottom: 34 }, size, view),
          popPlace({ left: 340, top: 10, bottom: 34 }, size, view),
          popPlace({ left: 100, top: 760, bottom: 784 }, size, view),
        ];
    "#);
    assert_eq!(got, json!([[10, 40], [52, 40], [52, 654]]));
}

/// A position is set from script; a style written on an element is refused by the security header.
#[test]
fn the_popup_parts_write_no_style_attribute_and_parse_no_html() {
    let code = part("// ---- popup parts ----", "// ---- end of popup parts ----");
    assert!(!matches(r"setAttribute\('style'|cssText|innerHTML|insertAdjacentHTML|style:", code));
    assert!(code.contains(".style.left = ") && code.contains(".style.top = "));
}

#[test]
fn the_popup_takes_the_focus_and_gives_it_back() {
    let got = run(&format!(
        r#"{OPEN}
        popup();
        const box = dialog();
        const first = [box.open, document.activeElement === input, find(box, n => n.tag === 'h2').textContent];
        named(box, 'Cancel').fire('click');
        await tick();
        return [first, asked, result, !!dialog(), document.activeElement === opener, editState.unsaved];
    "#
    ));
    assert_eq!(got, json!([[true, true, "Change <b>"], 0, null, false, true, null]));
}

#[test]
fn escape_cancel_and_the_cross_ask_when_something_changed() {
    let got = run(&format!(
        r#"{OPEN}
        popup();
        dirty = true;
        const box = dialog();
        const unsaved = editState.unsaved();
        const escape = box.fire('keydown', {{ key: 'Escape' }}).prevented;
        const cancel = box.fire('cancel').prevented;
        named(box, 'Cancel').fire('click');
        named(box, 'Close').fire('click');
        const kept = [asked, box.open, result];
        answer = true;
        box.fire('keydown', {{ key: 'Escape' }});
        await tick();
        return [unsaved, escape, cancel, kept, asked, result, !!dialog()];
    "#
    ));
    assert_eq!(got, json!([true, true, true, [4, true, "open"], 5, null, false]));
}

/// An open info box takes Escape first: the popup stays.
#[test]
fn escape_with_an_open_info_box_is_left_to_the_box() {
    let got = run(&format!(
        r#"{OPEN}
        popup();
        const box = dialog();
        const tip = el('span', {{}});
        tip.popoverOpen = true;
        box.append(tip);
        return [box.fire('keydown', {{ key: 'Escape' }}).prevented, box.open];
    "#
    ));
    assert_eq!(got, json!([false, true]));
}

#[test]
fn the_buttons_are_disabled_while_it_saves() {
    let got = run(&format!(
        r#"{OPEN}
        let done;
        hold = new Promise(resolve => {{ done = resolve; }});
        popup([{{ label: 'Save and next', save }}]);
        dirty = true;
        const box = dialog();
        const form = find(box, n => n.tag === 'form');
        const names = ['Close', 'Cancel', 'Save and next', 'Save'];
        const off = () => names.map(n => !!named(box, n).disabled);
        form.fire('submit');
        form.fire('submit');
        box.fire('keydown', {{ key: 'Escape' }});
        const during = [off(), calls, asked, box.open, !!editState.unsaved()];
        done();
        await tick();
        return [during, result, !!dialog(), editState.unsaved];
    "#
    ));
    assert_eq!(got, json!([[[true, true, true, true], 1, 0, true, false], "Save", false, null]));
}

#[test]
fn a_failed_save_keeps_the_popup_and_says_why() {
    let got = run(&format!(
        r#"{OPEN}
        fail = 'That name is taken.';
        popup([{{ label: 'Save and next', save: () => {{}} }}]);
        const box = dialog();
        find(box, n => n.tag === 'form').fire('submit');
        await tick();
        const kept = [box.open, result, find(box, n => n.className === 'callout bad').textContent, !!named(box, 'Save').disabled];
        named(box, 'Save and next').fire('click');
        await tick();
        return [kept, result, !!dialog()];
    "#
    ));
    assert_eq!(got, json!([[true, "open", "That name is taken.", false], "Save and next", false]));
}

#[test]
fn a_message_goes_into_the_open_dialog_and_outlives_it() {
    let got = run(&format!(
        r#"{OPEN}
        popup();
        const box = dialog();
        let undone = 0;
        toast('<i>Saved</i>', () => {{ undone++; }});
        await tick();
        const status = () => find(document.body, n => n.role === 'status' && n.className === 'toast');
        const inside = [box.contains(status()), status().textContent];
        named(box, 'Cancel').fire('click');
        const after = [status().parent === document.body, box.contains(status())];
        named(status(), 'Undo').fire('click');
        await tick();
        toast('One');
        toast('Two');
        await tick();
        return [inside, after, undone, document.body.all.filter(n => n.className === 'toast').map(n => n.textContent)];
    "#
    ));
    assert_eq!(got, json!([[true, "<i>Saved</i>Undo"], [true, false], 1, ["Two"]]));
}

#[test]
fn a_wide_window_has_a_side_menu_with_every_place() {
    has(&[
        "const sideNav = el('nav', { className: 'side-nav', ariaLabel: 'Main' },",
        "item('#/workspaces', 'Home', 'home', home),",
        "item(to('ask'), 'Chat', 'chat', tab === 'ask')),",
        "group('Your data', item(to('review'), 'Your tables', 'schema', tab === 'review'), of('connect'), of('upload')),",
        "group('Kept', of('saved'), of('history')),",
        "of('ai'),",
        "item(settingsAt, 'Settings', 'settings', settingsHere),",
        "item('#/admin', 'Admin', 'admin', page === 'admin')));",
        "account(' side-account')",
    ]);
    // The side menu from 52rem up, the bar of four places below it; never both.
    assert!(matches(
        r"@media \(max-width: 52rem\) \{[\s\S]*?\.side-toggle, \.side-nav, \.side-account \{ display: none; \}",
        APP_CSS
    ));
    assert!(matches(r"@media \(min-width: 52\.02rem\) \{[\s\S]*?\.topbar > \.nav \{ display: none; \}", APP_CSS));
}

/// Labels or icons: remembered in the browser, and only these two words are read back.
#[test]
fn the_side_menu_collapses_and_remembers_it() {
    has(&[
        "return value === 'open' || value === 'rail' ? value : null;",
        "matchMedia('(min-width: 90rem)')",
        "localStorage.setItem('dbsc-menu',",
        "setAttribute('aria-expanded', String(shown === 'open'))",
        "ariaLabel = 'Menu names'",
    ]);
    // The line about the cloud is outside the menu, so a narrow menu cannot hide it.
    has(&["cloudSlot.replaceChildren(line)"]);
    assert!(APP_CSS.contains(":root[data-menu=rail] { --side: 3.5rem; }"));
}

/// Icons only: the address is cut from sight, so its first letter stands there and carries it.
#[test]
fn the_icon_strip_keeps_the_address_under_the_pointer() {
    has(&[
        "el('span', { className: 'email-mark', role: 'img', title: me.email, ariaLabel: me.email }, me.email.slice(0, 1).toUpperCase())",
    ]);
    assert!(APP_CSS.contains(".email-mark { display: none;"));
    assert!(APP_CSS.contains(":root[data-menu=rail] .side-account .email { display: none; }"));
    assert!(APP_CSS.contains(":root[data-menu=rail] .side-account .email-mark { display: grid;"));
}

/// The line about the cloud may take two rows: what sticks under it starts under its real height.
#[test]
fn the_room_under_the_cloud_line_follows_its_height() {
    let from = APP_JS.find("// ---- cloud height ----").expect("the measuring part");
    let to = APP_JS.find("// ---- end of cloud height ----").unwrap();
    let script = format!(
        "let seen, wide = true; const got = [], set = {{}};\n\
         const cloudSlot = {{ offsetHeight: 0 }};\n\
         const document = {{ documentElement: {{ style: {{ setProperty: (k, v) => {{ set[k] = v; }}, removeProperty: k => {{ delete set[k]; }} }} }} }};\n\
         const matchMedia = () => ({{ get matches() {{ return wide; }} }});\n\
         class ResizeObserver {{ constructor(run) {{ seen = run; }} observe() {{}} }}\n\
         {}\n\
         for (const [height, isWide] of [[36, true], [49, true], [49, false], [49, true], [0, true]]) {{\n\
         cloudSlot.offsetHeight = height; wide = isWide; seen(); got.push(set['--bar-h'] ?? null); }}\n\
         process.stdout.write(JSON.stringify(got));",
        &APP_JS[from..to]
    );
    let mut node = Command::new("node").arg("-").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("node is needed");
    node.stdin.take().unwrap().write_all(script.as_bytes()).unwrap();
    let out = node.wait_with_output().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&out.stdout).unwrap(), json!(["36px", "49px", null, "49px", null]));
}
