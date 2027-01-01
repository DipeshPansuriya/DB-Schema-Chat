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
    assert!(js.contains("resultsFormula.test(") && js.contains("resultsNumber.test("));
    assert!(APP_CSS.contains(".results-tools"));
}

#[test]
fn a_formula_sign_after_a_separator_inside_a_cell_is_written_as_text_too() {
    let js = script();
    // The pattern the script replaces with, run here over the same cells.
    let from = js.find("const resultsInner = /").expect("the pattern") + "const resultsInner = /".len();
    let pattern = &js[from..from + js[from..].find("/g;").expect("the end of the pattern")];
    let inner = regex::Regex::new(pattern).expect("a pattern");
    let written = |cell: &str| inner.replace_all(cell, "${1}'${2}").into_owned();
    for sign in ['=', '+', '-', '@', '＝', '＋', '－', '＠'] {
        for before in [";", "\t", "\r", "\n", "\r\n", "; ", "\n  "] {
            assert_eq!(written(&format!("a{before}{sign}1")), format!("a{before}'{sign}1"), "{before:?}{sign}");
        }
    }
    assert_eq!(written("a;=1;+2\n@3"), "a;'=1;'+2\n'@3");
    assert_eq!(written(";;=1"), ";;'=1");
    for plain in ["-5", "-1.5e-3", "a-b", "x = y", "a;b - c", "one\ntwo", "me@example.com"] {
        assert_eq!(written(plain), plain);
    }
    // A cell that is wholly a number is left as it is, and the CSV and the copied table both go through this.
    assert!(js.contains("if (resultsNumber.test(value)) return value;"));
    assert!(js.contains(r#"replace(resultsInner, "$1'$2")"#));
}

#[test]
fn a_chart_is_offered_by_rule_and_drawn_without_a_library() {
    let js = script();
    // 2 to 50 rows, one label column, at least one number column.
    assert!(js.contains("answer.rows.length < 2 || answer.rows.length > 50"));
    assert!(js.contains("labels.length !== 1 || !numbers.length"));
    // The chart is shown first, and the table stays for a screen reader while it shows.
    for text in ["'Table'", "'Chart'", "'Show'", "ariaSelected", "results-unseen", "'No numbers to draw.'", "show(true);"] {
        assert!(js.contains(text), "{text}");
    }
    assert!(js.contains("`The chart shows the first ${answer.rows.length} rows only.`"));
    assert!(js.contains("createElementNS") && !js.contains("innerHTML") && !js.contains(".style."));
    // Bars lie flat at every width, as in the approved sample, and are drawn again when the width changes.
    assert!(js.contains("const draw = rule.line ? resultsLine : resultsFlat;") && js.contains("ResizeObserver"));
    // From 64rem the chart and its table stand side by side.
    assert!(js.contains("matchMedia('(min-width: 64rem)')") && APP_CSS.contains(".result.results-charted {"));
    // Colours come from the tokens, so the chart follows the light and the dark theme.
    for token in [".results-chart .results-bar", "fill: var(--accent)", "fill: var(--text)", "stroke: var(--line-strong)"] {
        assert!(APP_CSS.contains(token), "{token}");
    }
}
