//! Size limits of the guard. The numbers are settings; that each check exists is not.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuardLimits {
    pub max_sql_length: usize,
    pub max_sql_tokens: usize,
    pub max_sql_depth: usize,
    /// Caps a written string and a sized cast.
    pub max_text_length: usize,
    /// Caps how often string building can multiply a stored value, over all query levels.
    pub max_text_growth: usize,
    /// The longest `generate_series` a query may ask for by literal bounds.
    pub max_series_length: i64,
}

impl Default for GuardLimits {
    fn default() -> Self {
        Self {
            max_sql_length: 20_000,
            max_sql_tokens: 4_000,
            max_sql_depth: 40,
            max_text_length: 1_000,
            max_text_growth: 100,
            max_series_length: 100_000,
        }
    }
}

impl GuardLimits {
    /// Not settings: more than this is not a report query.
    pub const MAX_STRING_CALLS: usize = 50;
    /// Written characters (literals, padding, formats) one value may hold, over all query levels.
    pub const MAX_WRITTEN_CHARACTERS: u64 = 100_000;
    /// The growth of all string-building calls of one statement together.
    pub const MAX_GROWTH_OF_ALL_CALLS: u64 = 1_000;
    pub const MAX_QUERY_DEPTH: usize = 10;
    /// The parts of one statement as the server holds them, every copy it makes counted (ADR 0004, section 15).
    pub const MAX_EXPANDED_NODES: u64 = 20_000;
    pub const TOO_MANY_PARTS: &'static str = "The database would write parts of this query again and again, more than \
        20,000 parts in all. Put a plain column before IN or BETWEEN, use a shorter list, or nest fewer EXISTS.";
    pub const MAX_PADDED_CHARACTERS: u64 = 10_000_000;
    pub const TOO_MUCH_PADDING: &'static str =
        "char(n) over that many generate_series values would fill too much memory. Use a shorter type or a smaller series.";

    /// `lookup` gives the value of a setting by name. A value that cannot be used is an error, never the default.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let d = Self::default();
        let read = |name: &str, fallback: usize, min: usize, max: usize| match lookup(name) {
            None => Ok(fallback),
            Some(text) => text
                .trim()
                .parse()
                .ok()
                .filter(|v| (min..=max).contains(v))
                .ok_or_else(|| format!("{name} must be {min} to {max}.")),
        };
        Ok(Self {
            max_sql_length: read("MaxSqlLength", d.max_sql_length, 1_000, 100_000)?,
            max_sql_tokens: read("MaxSqlTokens", d.max_sql_tokens, 500, 20_000)?,
            max_sql_depth: read("MaxSqlDepth", d.max_sql_depth, 10, 100)?,
            max_text_length: read("MaxTextLength", d.max_text_length, 100, 10_000)?,
            max_text_growth: read("MaxTextGrowth", d.max_text_growth, 10, 100_000)?,
            max_series_length: match lookup("MaxSeriesLength") {
                None => d.max_series_length,
                Some(text) => text.trim().parse().map_err(|_| "MaxSeriesLength must be a whole number.".to_string())?,
            },
        })
    }
}
