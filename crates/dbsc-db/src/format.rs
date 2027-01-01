//! Values as the reference showed them (`Dialects/ResultReader.cs`): text, cut at `MAX_CELL`.

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

/// The reference's cell cap, in UTF-16 units as .NET counts text. The server is told to send little more than this
/// (ADR 0004, M4): a PostgreSQL column it cut arrives as 2,001 characters.
pub(crate) const MAX_CELL: usize = 2000;
const MAX_BYTES: usize = 64;

/// The PostgreSQL types whose text is reshaped.
pub(crate) mod oid {
    pub const BOOL: u32 = 16;
    pub const BYTEA: u32 = 17;
    pub const FLOAT4: u32 = 700;
    pub const FLOAT8: u32 = 701;
    pub const TIME: u32 = 1083;
    pub const TIMESTAMP: u32 = 1114;
    pub const TIMESTAMPTZ: u32 = 1184;
}

pub(crate) fn cut(text: &str) -> String {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        units += c.len_utf16();
        if units > MAX_CELL {
            return format!("{}...", &text[..at]);
        }
    }
    text.to_string()
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    let digits: String = bytes.iter().take(MAX_BYTES).map(|b| format!("{b:02X}")).collect();
    format!("0x{digits}")
}

pub(crate) fn date(value: NaiveDate) -> String {
    value.format("%Y-%m-%d").to_string()
}

/// `yyyy-MM-dd HH:mm:ss.FFF`: up to three fraction digits, cut, with trailing zeros dropped.
pub(crate) fn timestamp(value: NaiveDateTime) -> String {
    let mut text = value.format("%Y-%m-%d %H:%M:%S").to_string();
    let millis = value.nanosecond() % 1_000_000_000 / 1_000_000;
    if millis > 0 {
        text.push('.');
        text.push_str(format!("{millis:03}").trim_end_matches('0'));
    }
    text
}

/// A .NET `TimeSpan`: seven fraction digits, only when there is a fraction.
pub(crate) fn time_span(value: NaiveTime) -> String {
    let mut text = value.format("%H:%M:%S").to_string();
    let ticks = value.nanosecond() % 1_000_000_000 / 100;
    if ticks > 0 {
        text.push_str(&format!(".{ticks:07}"));
    }
    text
}

/// A .NET `DateTimeOffset` in the invariant culture, as the reference showed `datetimeoffset`.
pub(crate) fn offset_timestamp(value: DateTime<FixedOffset>) -> String {
    value.format("%m/%d/%Y %H:%M:%S %:z").to_string()
}

pub(crate) fn float64(value: f64) -> String {
    dotnet_float(value, format!("{value:e}"), 15)
}

pub(crate) fn float32(value: f32) -> String {
    dotnet_float(f64::from(value), format!("{value:e}"), 7)
}

/// The shortest digits that round-trip, with an exponent outside 1e-4 up to `10^large`, as .NET prints them.
/// `scientific` is Rust's `{:e}` form of the value.
fn dotnet_float(value: f64, scientific: String, large: i32) -> String {
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return match value {
            v if v.is_nan() => "NaN".into(),
            v if v > 0.0 => "Infinity".into(),
            _ => "-Infinity".into(),
        };
    };
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if exponent < -4 || exponent >= large {
        return format!("{mantissa}E{}{:02}", if exponent < 0 { '-' } else { '+' }, exponent.abs());
    }
    let (sign, mantissa) = mantissa.strip_prefix('-').map_or(("", mantissa), |m| ("-", m));
    let digits = mantissa.replace('.', "");
    if exponent < 0 {
        return format!("{sign}0.{}{digits}", "0".repeat((-exponent - 1) as usize));
    }
    let whole = exponent as usize + 1;
    if digits.len() <= whole {
        format!("{sign}{digits}{}", "0".repeat(whole - digits.len()))
    } else {
        format!("{sign}{}.{}", &digits[..whole], &digits[whole..])
    }
}

/// A decimal from its digits and scale.
pub(crate) fn decimal(value: i128, scale: u8) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let scale = usize::from(scale);
    let digits = format!("{:0>width$}", value.unsigned_abs(), width = scale + 1);
    let (whole, fraction) = digits.split_at(digits.len() - scale);
    if scale == 0 { format!("{sign}{whole}") } else { format!("{sign}{whole}.{fraction}") }
}

/// How the database compares names, from its collation; `None` when the collation does not say. Turkish and Azeri
/// collations treat i and I as different letters, so they are compared exactly.
pub(crate) fn case_rule(collation: Option<&str>) -> Option<bool> {
    let upper = collation?.to_ascii_uppercase();
    let parts: Vec<&str> = upper.split('_').collect();
    if parts.iter().any(|p| ["CS", "BIN", "BIN2"].contains(p)) {
        return Some(true);
    }
    if !parts.contains(&"CI") {
        return None;
    }
    Some(matches!(parts[0], "TURKISH" | "AZERI"))
}

/// One PostgreSQL value from the text the server wrote. `element` is the element type of an array, else 0. Text the
/// reference did not reshape, or that does not parse (`infinity`, BC years), is shown as PostgreSQL wrote it.
pub(crate) fn postgres_cell(type_oid: u32, element: u32, text: &str) -> String {
    if element != 0 {
        return postgres_array(element, text);
    }
    cut(&postgres_scalar(type_oid, text))
}

fn postgres_scalar(type_oid: u32, text: &str) -> std::borrow::Cow<'_, str> {
    let shown = match type_oid {
        oid::BOOL => Some(if text == "t" { "True" } else { "False" }.to_string()),
        oid::BYTEA => text.strip_prefix("\\x").map(|digits| {
            let digits = &digits[..digits.len().min(MAX_BYTES * 2)];
            format!("0x{}", digits.to_ascii_uppercase())
        }),
        oid::TIMESTAMP => NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S%.f").ok().map(timestamp),
        // As UTC, which is what the reference's driver handed over.
        oid::TIMESTAMPTZ => DateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S%.f%#z").ok().map(|v| timestamp(v.naive_utc())),
        oid::TIME => NaiveTime::parse_from_str(text, "%H:%M:%S%.f").ok().map(time_span),
        oid::FLOAT4 | oid::FLOAT8 => return text.replace('e', "E").into(),
        _ => None,
    };
    shown.map_or(text.into(), Into::into)
}

/// An array literal (`{a,"b c",NULL}`, nested for more dimensions) as its elements joined with ", ". Stops reading
/// once the cell is full. The server sends at most 2,001 characters of an array, so a longer one is marked as cut even
/// when what arrived joins to less than a full cell; its last element may then be a part of one.
fn postgres_array(element: u32, text: &str) -> String {
    // A lower bound other than 1 is written in front: `[0:1]={7,8}`.
    let body = text.find('{').map_or("", |at| &text[at..]);
    let mut chars = body.chars().peekable();
    let (mut joined, mut units, mut first) = (String::new(), 0, true);
    while units <= MAX_CELL {
        let Some(c) = chars.next() else { break };
        if matches!(c, '{' | '}' | ',') {
            continue;
        }
        let quoted = c == '"';
        let mut item = String::new();
        if quoted {
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => item.extend(chars.next()),
                    c => item.push(c),
                }
            }
        } else {
            item.push(c);
            while let Some(c) = chars.next_if(|c| !matches!(c, ',' | '}')) {
                item.push(c);
            }
        }
        if !std::mem::take(&mut first) {
            joined.push_str(", ");
            units += 2;
        }
        if quoted || item != "NULL" {
            let shown = postgres_scalar(element, &item);
            units += shown.encode_utf16().count();
            joined.push_str(&shown);
        }
    }
    let mut shown = cut(&joined);
    if text.chars().count() > MAX_CELL && joined.encode_utf16().count() <= MAX_CELL {
        shown.push_str("...");
    }
    shown
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, NaiveDate, NaiveTime};

    use super::*;

    fn at(text: &str) -> chrono::NaiveDateTime {
        chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S%.f").unwrap()
    }

    #[test]
    fn a_long_cell_is_cut_at_2000_utf16_units_without_splitting_a_pair() {
        assert_eq!(cut("abc"), "abc");
        assert_eq!(cut(&"a".repeat(2000)), "a".repeat(2000));
        assert_eq!(cut(&"a".repeat(2001)), "a".repeat(2000) + "...");
        // 1999 units, then a character of two units: it does not fit.
        assert_eq!(cut(&("a".repeat(1999) + "\u{1F600}b")), "a".repeat(1999) + "...");
    }

    #[test]
    fn bytes_show_as_hex_of_the_first_64() {
        assert_eq!(hex(&[0, 10, 255]), "0x000AFF");
        assert_eq!(hex(&[1; 100]), format!("0x{}", "01".repeat(64)));
    }

    #[test]
    fn times_match_the_reference_formats() {
        assert_eq!(timestamp(at("2026-01-12 10:00:00")), "2026-01-12 10:00:00");
        assert_eq!(timestamp(at("2026-01-12 10:00:00.129999")), "2026-01-12 10:00:00.129");
        assert_eq!(timestamp(at("2026-01-12 10:00:00.100")), "2026-01-12 10:00:00.1");
        assert_eq!(timestamp(at("2026-01-12 10:00:00.000999")), "2026-01-12 10:00:00");
        let time = |t: &str| time_span(NaiveTime::parse_from_str(t, "%H:%M:%S%.f").unwrap());
        assert_eq!(time("13:45:30"), "13:45:30");
        assert_eq!(time("13:45:30.123"), "13:45:30.1230000");
        let offset = DateTime::parse_from_rfc3339("2026-01-12T10:00:00.5+05:30").unwrap();
        assert_eq!(offset_timestamp(offset), "01/12/2026 10:00:00 +05:30");
        assert_eq!(date(NaiveDate::from_ymd_opt(2026, 1, 2).unwrap()), "2026-01-02");
    }

    #[test]
    fn floats_are_written_as_dotnet_writes_them() {
        assert_eq!(float64(1.5), "1.5");
        assert_eq!(float64(100.0), "100");
        assert_eq!(float64(-0.0001), "-0.0001");
        assert_eq!(float64(0.00001), "1E-05");
        assert_eq!(float64(1e14), "100000000000000");
        assert_eq!(float64(1.25e20), "1.25E+20");
        assert_eq!(float32(1.1), "1.1");
        assert_eq!(float32(1e7), "1E+07");
        assert_eq!(float64(f64::NAN), "NaN");
        assert_eq!(float64(f64::NEG_INFINITY), "-Infinity");
    }

    #[test]
    fn decimals_keep_their_scale() {
        assert_eq!(decimal(1250, 2), "12.50");
        assert_eq!(decimal(-5, 2), "-0.05");
        assert_eq!(decimal(42, 0), "42");
        assert_eq!(decimal(-(10_i128.pow(38) - 1), 38), format!("-0.{}", "9".repeat(38)));
    }

    #[test]
    fn postgres_text_is_reshaped_only_where_the_reference_did() {
        let show = |oid, text| postgres_cell(oid, 0, text);
        assert_eq!(show(oid::BOOL, "t"), "True");
        assert_eq!(show(oid::BOOL, "f"), "False");
        assert_eq!(show(1082, "2026-01-12"), "2026-01-12");
        assert_eq!(show(1082, "infinity"), "infinity");
        assert_eq!(show(oid::TIMESTAMP, "2026-01-12 10:00:00.123456"), "2026-01-12 10:00:00.123");
        assert_eq!(show(oid::TIMESTAMPTZ, "2026-01-12 10:00:00.5+05:30"), "2026-01-12 04:30:00.5");
        assert_eq!(show(oid::TIMESTAMPTZ, "2026-01-12 10:00:00-03"), "2026-01-12 13:00:00");
        assert_eq!(show(oid::TIMESTAMPTZ, "-infinity"), "-infinity");
        assert_eq!(show(oid::TIME, "13:45:30.123456"), "13:45:30.1234560");
        assert_eq!(show(oid::BYTEA, "\\x000aff"), "0x000AFF");
        let long = format!("\\x{}", "ab".repeat(100));
        assert_eq!(postgres_cell(oid::BYTEA, 0, &long), format!("0x{}", "AB".repeat(64)));
        assert_eq!(show(oid::FLOAT8, "1e+20"), "1E+20");
        assert_eq!(show(oid::FLOAT8, "Infinity"), "Infinity");
        assert_eq!(show(1700, "12.50"), "12.50");
        assert_eq!(show(25, &"x".repeat(5000)), "x".repeat(2000) + "...");
    }

    #[test]
    fn a_postgres_array_is_its_elements_joined() {
        let array = |element, text| postgres_cell(1009, element, text);
        assert_eq!(array(25, "{}"), "");
        assert_eq!(array(23, "{1,2,NULL}"), "1, 2, ");
        assert_eq!(array(25, r#"{"a,b","q\"u\\o",NULL,"NULL",plain}"#), r#"a,b, q"u\o, , NULL, plain"#);
        assert_eq!(array(23, "{{1,2},{3,4}}"), "1, 2, 3, 4");
        assert_eq!(array(23, "[0:1]={7,8}"), "7, 8");
        assert_eq!(array(oid::BOOL, "{t,f}"), "True, False");
        let long = format!("{{{}}}", vec!["abcdefgh"; 1000].join(","));
        let shown = array(25, &long);
        assert_eq!(shown.len(), 2003);
        assert!(shown.starts_with("abcdefgh, abcdefgh") && shown.ends_with("..."));
    }

    #[test]
    fn an_array_longer_than_a_cell_is_marked_cut_when_its_elements_join_to_less() {
        // What the server sends of 380 elements `a b`: the first 2,001 characters, which join to under 2,000.
        let literal = format!("{{{}}}", vec!["\"a b\""; 380].join(","));
        let shown = postgres_cell(1009, 25, &literal[..2001]);
        assert!(shown.starts_with("a b, a b") && shown.ends_with("..."), "{shown}");
        assert!(shown.len() < 2000);
        assert!(!postgres_cell(1009, 25, "{a,b}").ends_with("..."));
    }

    #[test]
    fn the_name_rule_comes_from_the_collation() {
        for (collation, sensitive) in [
            (Some("SQL_Latin1_General_CP1_CI_AS"), Some(false)),
            (Some("Latin1_General_100_CI_AI_SC_UTF8"), Some(false)),
            (Some("Latin1_General_CS_AS"), Some(true)),
            (Some("Latin1_General_BIN2"), Some(true)),
            (Some("Turkish_CI_AS"), Some(true)),
            (Some("Something_Else"), None),
            (None, None),
        ] {
            assert_eq!(case_rule(collation), sensitive, "{collation:?}");
        }
    }
}
