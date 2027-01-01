//! Asking back by rule (PLAN.md 11.3, step 3) is not built. Here so far: the check for a date word (step 1b).

const RELATIVE: [&str; 14] = [
    "today",
    "yesterday",
    "tomorrow",
    "last",
    "this",
    "next",
    "previous",
    "past",
    "current",
    "currently",
    "recent",
    "latest",
    "ago",
    "ytd",
];
const MONTHS: [&str; 12] =
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// Whether a question can only be answered knowing today's date (PLAN.md 11.3, step 1b, A1): it has a relative word, or
/// names a month and no year.
pub fn needs_today(text: &str) -> bool {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
    let year = |w: &str| w.len() == 4 && (w.starts_with("19") || w.starts_with("20")) && w.bytes().all(|b| b.is_ascii_digit());
    words.iter().any(|w| RELATIVE.contains(w)) || words.iter().any(|w| MONTHS.contains(w)) && !words.iter().any(|w| year(w))
}
