//! Download, copy and chart under a result table (docs/DESIGN.md, "More help for the user"), over what the binary serves.

use dbsc_web::{APP_CSS, APP_JS};

/// The part of the served script that web/results.js holds.
fn script() -> &'static str {
    let from = APP_JS.find("// Download, copy and chart:").expect("results.js is served");
    let rest = &APP_JS[from..];
    &rest[..rest.find("// End of results.js.").unwrap_or(rest.len())]
}

#[test]
fn a_shown_result_can_be_downloaded_and_copied_from_the_rows_on_the_screen() {
    let js = script();
    for text in ["'Download CSV'", "`Download CSV (first ${shown} rows)`", "'Copy table'", "'Copied'", "'Copy failed'"] {
        assert!(js.contains(text), "{text}");
    }
    // No rows on the screen, no buttons.
    assert!(js.contains("if (!answer.rows?.length) return;"));
    // Only the rows already there are used.
    assert!(!js.contains("api(") && !js.contains("fetch("));
}

#[test]
fn the_csv_is_read_by_a_spreadsheet_and_holds_no_formula() {
    let js = script();
    for text in [r"'\uFEFF'", r"'\r\n'", "'\"\"'", "text/csv;charset=utf-8", ".csv`", "-rows`"] {
        assert!(js.contains(text), "{text}");
    }
    // A cell that starts like a formula is written as text, except a plain negative number.
    assert!(js.contains("resultsFormula.test(") && js.contains("!resultsNumber.test("));
    assert!(APP_CSS.contains(".results-tools"));
}
