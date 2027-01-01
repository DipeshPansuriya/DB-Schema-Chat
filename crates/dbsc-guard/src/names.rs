//! The fixed words: function allow-lists, date parts, and what is unsafe by intent.

use dbsc_core::DbKind;

/// How big the result of a function can be (ADR 0004). A function cannot be listed without one, and the rules match
/// it with no catch-all arm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Class {
    /// A number, truth value, date, interval or one character.
    Scalar,
    /// No longer than its longest argument.
    NotLonger,
    /// The parts add up, the separator counted between every pair.
    Joined,
    /// Text times `ceil(len(with) / len(find))`; `find` and `with` are written texts.
    Replaced,
    /// The format is a short written text and counts as ten times its length.
    Formatted,
    /// The written width.
    Sized,
    /// Bounded by the server's own type: the printer casts the input to `nvarchar(4000)`.
    Collected,
    /// Rows, bounded by the series rules.
    Rows,
}

use Class::{Collected, Formatted, Joined, NotLonger, Replaced, Rows, Scalar, Sized};

/// Aggregate, window, date, string, math and null functions. Anything else, including user functions, is refused.
/// Functions that can produce huge values (repeat, replicate, space, lpad, rpad, string_to_array, array_to_string,
/// and on PostgreSQL string_agg and array_agg) are left out on purpose.
const COMMON: &[(&str, Class)] = &[
    ("count", Scalar),
    ("sum", Scalar),
    ("avg", Scalar),
    ("row_number", Scalar),
    ("rank", Scalar),
    ("dense_rank", Scalar),
    ("ntile", Scalar),
    ("percent_rank", Scalar),
    ("cume_dist", Scalar),
    ("abs", Scalar),
    ("round", Scalar),
    ("ceiling", Scalar),
    ("floor", Scalar),
    ("power", Scalar),
    ("sqrt", Scalar),
    ("exp", Scalar),
    ("log", Scalar),
    ("log10", Scalar),
    ("sign", Scalar),
    ("year", Scalar),
    ("month", Scalar),
    ("day", Scalar),
    ("min", NotLonger),
    ("max", NotLonger),
    ("percentile_cont", NotLonger),
    ("percentile_disc", NotLonger),
    ("lag", NotLonger),
    ("lead", NotLonger),
    ("first_value", NotLonger),
    ("last_value", NotLonger),
    ("lower", NotLonger),
    ("upper", NotLonger),
    ("trim", NotLonger),
    ("ltrim", NotLonger),
    ("rtrim", NotLonger),
    ("substring", NotLonger),
    ("left", NotLonger),
    ("right", NotLonger),
    ("reverse", NotLonger),
    ("coalesce", NotLonger),
    ("nullif", NotLonger),
    ("greatest", NotLonger),
    ("least", NotLonger),
    ("concat", Joined),
    ("concat_ws", Joined),
    ("replace", Replaced),
];

const POSTGRES: &[(&str, Class)] = &[
    ("stddev", Scalar),
    ("stddev_pop", Scalar),
    ("stddev_samp", Scalar),
    ("variance", Scalar),
    ("var_pop", Scalar),
    ("var_samp", Scalar),
    ("bool_and", Scalar),
    ("bool_or", Scalar),
    ("every", Scalar),
    ("bit_and", Scalar),
    ("bit_or", Scalar),
    ("corr", Scalar),
    ("covar_pop", Scalar),
    ("covar_samp", Scalar),
    ("regr_avgx", Scalar),
    ("regr_avgy", Scalar),
    ("regr_count", Scalar),
    ("regr_intercept", Scalar),
    ("regr_r2", Scalar),
    ("regr_slope", Scalar),
    ("regr_sxx", Scalar),
    ("regr_sxy", Scalar),
    ("regr_syy", Scalar),
    ("now", Scalar),
    ("current_date", Scalar),
    ("current_time", Scalar),
    ("current_timestamp", Scalar),
    ("localtime", Scalar),
    ("localtimestamp", Scalar),
    ("clock_timestamp", Scalar),
    ("statement_timestamp", Scalar),
    ("transaction_timestamp", Scalar),
    ("date_trunc", Scalar),
    ("date_part", Scalar),
    ("date_bin", Scalar),
    ("extract", Scalar),
    ("age", Scalar),
    ("isfinite", Scalar),
    ("justify_days", Scalar),
    ("justify_hours", Scalar),
    ("justify_interval", Scalar),
    ("to_date", Scalar),
    ("to_timestamp", Scalar),
    ("make_date", Scalar),
    ("make_time", Scalar),
    ("make_timestamp", Scalar),
    ("make_timestamptz", Scalar),
    ("make_interval", Scalar),
    ("timezone", Scalar),
    ("length", Scalar),
    ("char_length", Scalar),
    ("character_length", Scalar),
    ("octet_length", Scalar),
    ("position", Scalar),
    ("strpos", Scalar),
    ("starts_with", Scalar),
    ("ascii", Scalar),
    ("chr", Scalar),
    ("array_length", Scalar),
    ("cardinality", Scalar),
    ("ceil", Scalar),
    ("ln", Scalar),
    ("mod", Scalar),
    ("trunc", Scalar),
    ("div", Scalar),
    ("cbrt", Scalar),
    ("pi", Scalar),
    ("degrees", Scalar),
    ("radians", Scalar),
    ("sin", Scalar),
    ("cos", Scalar),
    ("tan", Scalar),
    ("asin", Scalar),
    ("acos", Scalar),
    ("atan", Scalar),
    ("atan2", Scalar),
    ("gcd", Scalar),
    ("width_bucket", Scalar),
    ("num_nulls", Scalar),
    ("num_nonnulls", Scalar),
    ("mode", NotLonger),
    ("nth_value", NotLonger),
    ("substr", NotLonger),
    ("split_part", NotLonger),
    ("initcap", NotLonger),
    ("btrim", NotLonger),
    ("translate", NotLonger),
    ("overlay", Joined),
    ("to_char", Formatted),
    ("to_number", Formatted),
    // Rows: size checked by the rules.
    ("generate_series", Rows),
];

const SQL_SERVER: &[(&str, Class)] = &[
    ("count_big", Scalar),
    ("stdev", Scalar),
    ("stdevp", Scalar),
    ("var", Scalar),
    ("varp", Scalar),
    ("approx_count_distinct", Scalar),
    ("checksum_agg", Scalar),
    ("getdate", Scalar),
    ("getutcdate", Scalar),
    ("sysdatetime", Scalar),
    ("sysutcdatetime", Scalar),
    ("sysdatetimeoffset", Scalar),
    ("current_timestamp", Scalar),
    ("dateadd", Scalar),
    ("datediff", Scalar),
    ("datediff_big", Scalar),
    ("datepart", Scalar),
    ("datename", Scalar),
    ("datetrunc", Scalar),
    ("date_bucket", Scalar),
    ("datefromparts", Scalar),
    ("datetimefromparts", Scalar),
    ("datetime2fromparts", Scalar),
    ("datetimeoffsetfromparts", Scalar),
    ("smalldatetimefromparts", Scalar),
    ("timefromparts", Scalar),
    ("switchoffset", Scalar),
    ("todatetimeoffset", Scalar),
    ("eomonth", Scalar),
    ("isdate", Scalar),
    ("len", Scalar),
    ("datalength", Scalar),
    ("charindex", Scalar),
    ("patindex", Scalar),
    ("ascii", Scalar),
    ("unicode", Scalar),
    ("char", Scalar),
    ("nchar", Scalar),
    ("square", Scalar),
    ("pi", Scalar),
    ("degrees", Scalar),
    ("radians", Scalar),
    ("sin", Scalar),
    ("cos", Scalar),
    ("tan", Scalar),
    ("asin", Scalar),
    ("acos", Scalar),
    ("atan", Scalar),
    ("atn2", Scalar),
    ("cot", Scalar),
    ("isnumeric", Scalar),
    ("approx_percentile_cont", NotLonger),
    ("approx_percentile_disc", NotLonger),
    ("translate", NotLonger),
    ("isnull", NotLonger),
    ("choose", NotLonger),
    ("iif", NotLonger),
    ("stuff", Joined),
    ("format", Formatted),
    ("str", Sized),
    ("string_agg", Collected),
    // Rows: size checked by the rules.
    ("generate_series", Rows),
];

pub(crate) fn functions(kind: DbKind) -> impl Iterator<Item = (&'static str, Class)> {
    let own = match kind {
        DbKind::Postgres => POSTGRES,
        DbKind::SqlServer => SQL_SERVER,
    };
    COMMON.iter().chain(own).copied()
}

/// The list word for `name` (already in lower case), or `None` when the function is not allowed.
pub(crate) fn function(kind: DbKind, name: &str) -> Option<&'static str> {
    functions(kind).find(|(word, _)| *word == name).map(|(word, _)| word)
}

pub(crate) fn class(kind: DbKind, name: &str) -> Option<Class> {
    functions(kind).find(|(word, _)| *word == name).map(|(_, class)| class)
}

/// PostgreSQL words that are syntax, not functions of `pg_catalog`, and so are printed without a schema.
pub(crate) fn is_syntax_word(name: &str) -> bool {
    matches!(
        name,
        "coalesce"
            | "nullif"
            | "greatest"
            | "least"
            | "current_date"
            | "current_time"
            | "current_timestamp"
            | "localtime"
            | "localtimestamp"
    )
}

/// Words that are a function without brackets when written bare.
pub(crate) fn is_niladic(word: &str) -> bool {
    ["current_user", "session_user", "system_user", "user", "current_catalog", "current_role", "current_schema"]
        .iter()
        .any(|niladic| niladic.eq_ignore_ascii_case(word))
}

const UNSAFE_START: &[&str] = &[
    "pg_",
    "dblink",
    "lo_",
    "xp_",
    "sp_",
    "fn_",
    "txid_",
    "inet_",
    "openrowset",
    "openquery",
    "opendatasource",
    "object_",
    "suser_",
    "has_",
    "@@",
];

const UNSAFE_NAMES: &[&str] = &[
    "set_config",
    "current_setting",
    "nextval",
    "setval",
    "currval",
    "lastval",
    "setseed",
    "version",
    "copy",
    "serverproperty",
    "connectionproperty",
    "loginproperty",
    "session_context",
    "context_info",
    "host_name",
    "app_name",
    "original_login",
    "user_name",
    "user_id",
    "db_name",
    "db_id",
    "waitfor",
];

/// Writes, locks and table hints: a statement holding one is never worth another attempt.
const WRITE_WORDS: &[&str] = &[
    "insert",
    "update",
    "delete",
    "merge",
    "truncate",
    "drop",
    "alter",
    "create",
    "grant",
    "revoke",
    "exec",
    "execute",
    "into",
    "nolock",
    "tablock",
    "tablockx",
    "updlock",
    "xlock",
    "holdlock",
    "rowlock",
    "readuncommitted",
];

/// Side effects, files, network, settings, system information, locks. Not on an allow-list, so refused either way;
/// this only decides that the model is not asked to try again.
pub(crate) fn is_unsafe(name: &str) -> bool {
    let lower = name.to_lowercase();
    UNSAFE_START.iter().any(|start| lower.starts_with(start))
        || lower.contains("_to_xml")
        || UNSAFE_NAMES.contains(&lower.as_str())
}

/// True when a word of the statement is a write or an unsafe name.
pub(crate) fn reads_unsafe<'a>(words: impl IntoIterator<Item = &'a str>) -> bool {
    let (mut before, mut last) = (String::new(), String::new());
    for word in words {
        let lower = word.to_lowercase();
        if WRITE_WORDS.contains(&lower.as_str()) || is_unsafe(&lower) || (before == "next" && last == "value" && lower == "for") {
            return true;
        }
        before = std::mem::replace(&mut last, lower);
    }
    false
}

/// `EXTRACT` fields of PostgreSQL.
pub(crate) const EXTRACT_FIELDS: &[&str] =
    &["year", "quarter", "month", "week", "day", "hour", "minute", "second", "dow", "doy", "epoch", "isodow"];

/// Units of a PostgreSQL `INTERVAL '1' DAY`.
pub(crate) const INTERVAL_UNITS: &[&str] = &["year", "month", "week", "day", "hour", "minute", "second"];

/// Date parts of SQL Server, with their abbreviations.
pub(crate) const DATE_PARTS: &[&str] = &[
    "year",
    "yy",
    "yyyy",
    "quarter",
    "qq",
    "q",
    "month",
    "mm",
    "m",
    "dayofyear",
    "dy",
    "y",
    "day",
    "dd",
    "d",
    "week",
    "wk",
    "ww",
    "weekday",
    "dw",
    "hour",
    "hh",
    "minute",
    "mi",
    "n",
    "second",
    "ss",
    "s",
    "millisecond",
    "ms",
    "microsecond",
    "mcs",
    "nanosecond",
    "ns",
    "tzoffset",
    "tz",
    "iso_week",
    "isowk",
    "isoww",
];

/// Functions of SQL Server whose first argument is a date part and not a value.
pub(crate) fn takes_date_part(name: &str) -> bool {
    matches!(name, "dateadd" | "datediff" | "datediff_big" | "datepart" | "datename" | "datetrunc" | "date_bucket")
}

pub(crate) fn word_in(list: &'static [&'static str], word: &str) -> Option<&'static str> {
    list.iter().find(|entry| entry.eq_ignore_ascii_case(word)).copied()
}
