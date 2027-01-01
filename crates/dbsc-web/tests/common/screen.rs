//! Helpers of the screen tests (ui_*.rs), over the script and style sheet the binary serves.
#![allow(dead_code)] // each test file takes what it needs

use dbsc_web::{APP_CSS, APP_JS};
use regex::Regex;

pub fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).unwrap().is_match(text)
}

pub fn has(texts: &[&str]) {
    for text in texts {
        assert!(APP_JS.contains(text), "{text}");
    }
}

/// The text of the page from one function to the next.
pub fn part(from: &str, to: &str) -> &'static str {
    let start = APP_JS.find(from).unwrap_or_else(|| panic!("{from}"));
    &APP_JS[start..start + APP_JS[start..].find(to).unwrap_or_else(|| panic!("{to}"))]
}

/// The rules of the narrow window: the inside of every 48rem block, since each lane's file has its own.
pub fn narrow_css() -> String {
    let mut rules = String::new();
    for block in APP_CSS.split("@media (max-width: 48rem) {").skip(1) {
        let mut depth = 1;
        let end = block.char_indices().find(|&(_, c)| {
            depth += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            depth == 0
        });
        rules.push_str(&block[..end.expect("the block ends").0]);
    }
    rules
}
