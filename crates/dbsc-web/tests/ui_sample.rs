//! The answer card, Home and Your tables as the approved sample pages (docs/NEW-LOOK.md, section 9). Functions of the
//! screen are run as the binary serves them, so these tests need `node` on the PATH.

use std::io::Write;
use std::process::{Command, Stdio};

#[path = "common/screen.rs"]
mod screen;

use dbsc_web::APP_JS;
use screen::{has, part};
use serde_json::{Value, json};

/// The part of the served script between two marker lines.
fn marked(name: &str) -> &'static str {
    part(&format!("// ---- {name} ----"), &format!("// ---- end of {name} ----"))
}

/// Runs a script and gives the JSON it wrote.
fn node(script: &str) -> Value {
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

/// Runs `call` with the screen's readers of SQL and the stored tables `doc`.
fn with_sql(call: &str) -> Value {
    let column = |name: &str, meaning: &str| json!({ "name": name, "meaning": meaning });
    let doc = json!({ "tables": [{ "schema": "public", "name": "cust_mst", "meaning": "", "columns": [
        column("c_id", ""), column("c_city", "City."), column("c_seg", "The segment a customer is put in by sales"),
    ] }] });
    node(&format!(
        "const longestNamedSql = 20000;\n{}\n{}\nconst doc = {doc};\nprocess.stdout.write(JSON.stringify({call}));\n",
        marked("names in SQL"),
        marked("what the SQL does"),
    ))
}

const BY_CITY: &str =
    "SELECT c_city, count(*) AS customer_count FROM public.cust_mst GROUP BY c_city ORDER BY customer_count DESC";

#[test]
fn the_line_of_the_card_says_what_was_done_with_the_short_description_of_a_column() {
    let lines = with_sql(&format!("[sqlInWords({0}, doc, true), sqlInWords({0}, doc)]", json!(BY_CITY)));
    assert_eq!(
        lines,
        json!([
            "counts rows of cust_mst for each city, sorted by the count, highest first",
            "counts rows of cust_mst for each c_city, sorted by the count, highest first",
        ])
    );
    has(&["text.startsWith('Read from:') ? sqlInWords(shownSql, known.doc, true) : ''"]);
}

#[test]
fn a_column_heading_is_the_short_description_or_the_name_in_words() {
    let call = "columnTitles(['c_city', 'customer_count', 'c_seg', 'C_CITY'], 'SELECT c_city, c_seg, count(*) AS customer_count FROM cust_mst GROUP BY c_city, c_seg', doc)";
    assert_eq!(with_sql(call), json!(["City", "Customer count", "C seg", "City"]));
    // A table that the SQL does not name lends no words.
    assert_eq!(with_sql("columnTitles(['c_city'], 'SELECT 1', doc)"), json!(["C city"]));
    has(&[
        "result.titles = columnTitles(result.columns.map(c => c.name), sql, known.doc);",
        // Downloads and copies keep the real names.
        "const names = answer.columns.map(c => c.name);",
    ]);
}

#[test]
fn a_column_heading_borrows_a_description_only_for_exactly_that_column() {
    // Two tables, each with its own column `seg`; `price` is in the second only.
    let shop = "{ tables: [{ name: 'cust', columns: [{ name: 'city', meaning: 'Home town' }, { name: 'seg', meaning: 'Segment' }] }, \
         { name: 'item', columns: [{ name: 'price', meaning: 'List price' }, { name: 'seg', meaning: 'Shelf' }] }] }";
    let titles = |columns: &str, sql: &str| with_sql(&format!("columnTitles({columns}, {}, {shop})", json!(sql)));
    let plain = json!(["Price"]);
    // The column itself, also with its table's name, a quoted name, `*`, DISTINCT, TOP and an alias that is its own name.
    for sql in [
        "SELECT price FROM item",
        "SELECT i.price FROM item i",
        "SELECT DISTINCT \"price\" FROM item",
        "SELECT TOP (5) price FROM item",
        "SELECT price AS price FROM item",
        "SELECT * FROM item",
        "SELECT i.* FROM item AS i",
        "WITH c AS (SELECT price FROM item) SELECT price FROM c",
    ] {
        assert_eq!(titles("['price']", sql), json!(["List price"]), "{sql}");
    }
    // An alias, an expression, and a name given somewhere inside the SQL.
    for sql in [
        "SELECT city AS price FROM cust, item",
        "SELECT sum(price) AS price FROM item",
        "SELECT sum(price) price FROM item",
        "SELECT price * 2 AS price FROM item",
        "SELECT price = sum(price) FROM item",
        "WITH c AS (SELECT sum(price) AS price FROM item) SELECT price FROM c",
        "SELECT price FROM (SELECT count(*) price FROM item) x",
        "SELECT price FROM (SELECT count(*) FROM item) AS x(price)",
        "WITH c (price) AS (SELECT count(*) FROM item) SELECT price FROM c, item",
        "SELECT * FROM (SELECT sum(price) AS price FROM item) x",
        "SELECT price FROM item UNION SELECT city FROM cust",
    ] {
        assert_eq!(titles("['price']", sql), plain, "{sql}");
    }
    assert_eq!(titles("['items_sold']", "SELECT count(*) AS items_sold FROM item"), json!(["Items sold"]));
    // The same name in two used tables; in one used table it is that table's.
    let both = "SELECT c.seg, i.price FROM cust c JOIN item i ON i.price = c.city";
    assert_eq!(titles("['seg', 'price']", both), json!(["Seg", "List price"]));
    assert_eq!(titles("['seg']", "SELECT seg FROM item"), json!(["Shelf"]));
}

#[test]
fn the_row_count_and_the_time_stand_under_technical_facts_and_a_cut_result_stays_on_the_card() {
    let table = part("function resultTable(", "function outcome(");
    assert!(table.contains("figure.rowsSaid = count + (answer.ms ? ` in ${answer.ms} ms` : '');"), "{table}");
    assert!(table.contains("answer.truncated ? badge(`Only the first ${answer.rows.length} rows.`, 'warn')"));
    assert!(table.contains("'No rows.'"));
    has(&["facts.rows(figure?.rowsSaid ?? '');", "el('summary', {}, 'Technical facts')"]);
}

#[test]
fn the_latest_answer_of_an_opened_chat_reads_its_rows_once_by_the_run_of_the_button() {
    // The same run as the button, offered only where the button is: answered, connected, no rows kept.
    has(&[
        "if (answer.status === 'answered' && !noRun) {",
        "rerun = cancel => block.go(true, true, cancel);",
        "return { turn, details: panel, rerun };",
    ]);
    let load = part("const load = async pressed => {", "const chats = el('details'");
    assert!(load.contains("const again = log.lastElementChild?.rerun;"), "{load}");
    // Only for a chat opened by a press: an address that came from somewhere else leaves the button.
    assert!(load.contains("if (!again || !pressed) return;"), "{load}");
    assert!(load.contains("if (!ok && mine === loads) earlier.hidden = false;"), "{load}");
    assert_eq!(APP_JS.matches("rerun()").count() + APP_JS.matches("again(cancel)").count(), 1);
}

#[test]
fn only_a_press_inside_the_app_opens_a_chat_that_runs_by_itself() {
    let script = format!(
        "{}\nconst press = extra => {{ chatNext.ask = null; pressedChat({{ button: 0, ...extra }}, 3, 7); return chatNext.ask; }};\n\
         process.stdout.write(JSON.stringify([press({{}}), press({{ ctrlKey: true }}), press({{ metaKey: true }}), press({{ shiftKey: true }}), press({{ altKey: true }}), press({{ button: 1 }})]));\n",
        marked("handed to Chat"),
    );
    // A press that opens another tab or window leaves no mark in this one.
    assert_eq!(node(&script), json!([{ "id": "3", "chat": 7 }, null, null, null, null, null]));
    has(&[
        // The recent question of Home, the chat list, and nothing read from the address.
        "link.addEventListener('click', event => pressedChat(event, w.id, c.id));",
        "await load(next?.id === String(id) && next.chat === wanted);",
        "load(true);",
    ]);
}

#[test]
fn the_run_of_an_opened_chat_stops_on_leaving_and_never_holds_a_question_back() {
    let script = format!(
        "{}\nconst busy = () => Object.assign(new Error(), {{ code: 'BUSY' }});\n\
         const run = async (failures) => {{ let sent = 0; const send = async () => {{ if (sent++ < failures) throw busy(); return 'answer'; }};\n\
         try {{ return [await pastStoppedRun(send, () => {{}}), sent]; }} catch (e) {{ return [e.code, sent]; }} }};\n\
         (async () => {{ const out = [await run(1)]; const cancel = new AbortController(); chatNext.quiet = cancel; stopQuietRun();\n\
         out.push(cancel.signal.aborted, chatNext.quiet, await run(1), await run(2));\n\
         process.stdout.write(JSON.stringify(out)); }})();\n",
        marked("handed to Chat"),
    );
    // With no run stopped, BUSY is shown as it is. Just after one, the question is sent once more.
    assert_eq!(node(&script), json!([["BUSY", 1], true, null, ["answer", 2], ["BUSY", 2]]));
    let load = part("const load = async pressed => {", "const chats = el('details'");
    // Another chat, a new one, and a question sent stop it; so does another screen.
    assert!(load.contains("stopQuietRun();"), "{load}");
    has(&[
        "const answer = await pastStoppedRun(() => api('POST', `/workspaces/${id}/ask`,",
        "// What is left behind is stopped: a chat's rows must not keep the person busy.\n  stopQuietRun();",
        // The same signal as the Cancel button of the card, which also stops it.
        "const go = async (fromCard, quiet, cancel = new AbortController()) => {",
        "if (cancel.signal.aborted && after.isConnected) question.focus();",
    ]);
    assert_eq!(APP_JS.matches("stopQuietRun();").count(), 3);
}

#[test]
fn a_recent_question_says_when_in_words() {
    let script = format!(
        "{}\nconst now = new Date(2026, 5, 20, 12, 0);\nconst ago = (d, h = 12, m = 0) => timeWords(new Date(2026, 5, d, h, m).toISOString(), now);\n\
         process.stdout.write(JSON.stringify([ago(20, 12, 0), ago(20, 11, 59), ago(20, 11, 50), ago(20, 9), ago(19, 23), ago(17), ago(13), ago(6), ago(1), timeWords('', now), timeWords('nonsense', now)]));\n",
        marked("time in words"),
    );
    assert_eq!(
        node(&script),
        json!([
            "just now",
            "1 minute ago",
            "10 minutes ago",
            "3 hours ago",
            "Yesterday",
            "3 days ago",
            "Last week",
            "6 Jun 2026",
            "1 Jun 2026",
            "",
            ""
        ])
    );
    has(&["[w.name, timeWords(c.lastAt, new Date())].filter(Boolean).join(', ')"]);
}

#[test]
fn a_workspace_row_of_home_is_one_line_with_the_full_words_in_its_title() {
    has(&["el('h3', { title: w.name }, w.name)", "last.title = last.textContent;"]);
    let css = include_str!("../../../web/guide.css");
    assert!(
        css.contains(".space h3, .space .last { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }")
    );
    // The columns of the sample, although the delete button takes a part of the row.
    assert!(css.contains("grid-template-columns: minmax(0, 7rem) minmax(0, 8rem) minmax(0, 1fr) 7.5rem 11rem;"));
    // The next step is one line too, also the longest one: "Next: add the database".
    assert!(css.contains(".space .go { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis;"));
    has(&["el('span', { className: 'go', title: next }, next)"]);
}

#[test]
fn no_starter_chip_is_cut() {
    let fit = part("function starterRow(", "function starters(");
    // A chip whose words do not fit whole waits behind "More"; the first wraps inside the chip instead.
    assert!(fit.contains("text.scrollHeight > text.clientHeight || text.scrollWidth > text.clientWidth"), "{fit}");
    assert!(fit.contains("if (cut(chips[0]) || over()) chips[0].classList.add('shrink');"), "{fit}");
    let css = include_str!("../../../web/chat.css");
    assert!(css.contains(".composer .chips button.shrink > span, .composer .chips.open button > span { display: block; white-space: normal; -webkit-line-clamp: none; }"));
    // "Fewer" stays in sight over a long list.
    assert!(css.contains(
        ".composer .chips.open button.more-chip { flex: 1 1 100%; position: sticky; bottom: 0; background: var(--surface); }"
    ));
}

#[test]
fn on_a_phone_the_kept_folds_of_your_tables_stand_behind_one_and_a_type_keeps_one_line() {
    has(&[
        "el('details', { className: 'morefolds' }, el('summary', {}, 'Connections, words and about this database'), ...folds)",
        "more.open = !phone.matches;",
    ]);
    let css = include_str!("../../../web/tables.css");
    assert!(css.contains(".yt .morefolds > summary { display: none; }"));
    assert!(css.contains(".yt .colpanel td:nth-child(2) { white-space: nowrap; }"));
}
