use dbsc_core::{GuardLimits, Nest, on_deep_stack, size_problem};

/// Stands in for the parser's lexer, which the guard and the importer supply.
fn words(sql: &str) -> impl Iterator<Item = Nest> + '_ {
    sql.split_whitespace().map(Nest::of)
}

fn problem(sql: &str, length: usize, tokens: usize, depth: usize) -> Option<String> {
    size_problem(sql, length, tokens, depth, words)
}

/// The reference's defaults, except `max_text_growth`: ADR 0004 lowers it from the reference's 1000 to 100.
#[test]
fn defaults_are_those_of_the_reference_except_text_growth() {
    let d = GuardLimits::from_lookup(|_| None).unwrap();
    assert_eq!(d, GuardLimits::default());
    assert_eq!(
        (d.max_sql_length, d.max_sql_tokens, d.max_sql_depth, d.max_text_length, d.max_text_growth, d.max_series_length),
        (20_000, 4_000, 40, 1_000, 100, 100_000)
    );
}

#[test]
fn each_setting_is_read_by_its_name() {
    let limits = GuardLimits::from_lookup(|name| {
        Some(
            match name {
                "MaxSqlLength" => "1000",
                "MaxSqlTokens" => "500",
                "MaxSqlDepth" => "10",
                "MaxTextLength" => "100",
                "MaxTextGrowth" => "10",
                "MaxSeriesLength" => "7",
                _ => return None,
            }
            .to_string(),
        )
    })
    .unwrap();
    assert_eq!(
        (
            limits.max_sql_length,
            limits.max_sql_tokens,
            limits.max_sql_depth,
            limits.max_text_length,
            limits.max_text_growth,
            limits.max_series_length
        ),
        (1000, 500, 10, 100, 10, 7)
    );
}

#[test]
fn a_setting_out_of_range_or_not_a_number_stops_the_start() {
    let read = |name: &str, value: &str| GuardLimits::from_lookup(|n| (n == name).then(|| value.to_string()));
    assert_eq!(read("MaxSqlDepth", "101").unwrap_err(), "MaxSqlDepth must be 10 to 100.");
    assert_eq!(read("MaxSqlLength", "999").unwrap_err(), "MaxSqlLength must be 1000 to 100000.");
    assert_eq!(read("MaxSqlTokens", "many").unwrap_err(), "MaxSqlTokens must be 500 to 20000.");
    assert!(read("MaxSeriesLength", "x").is_err());
}

#[test]
fn size_limits_give_the_reference_reasons() {
    assert_eq!(problem("select 1", 100, 100, 10), None);
    assert_eq!(problem("select 1", 7, 100, 10).unwrap(), "The SQL is longer than 7 characters.");
    assert_eq!(problem("a b c", 100, 2, 10).unwrap(), "The SQL has more than 2 words and signs.");
    assert_eq!(problem("( CASE Begin", 100, 100, 2).unwrap(), "The SQL is nested more than 2 levels deep.");
    assert_eq!(problem("( ) ( ) case END", 100, 100, 1), None);
}

#[test]
fn length_is_counted_in_utf16_units_and_checked_before_the_lexer_runs() {
    // One astral character is two UTF-16 units, as the reference counted it.
    assert!(problem("\u{1F600}", 1, 10, 10).is_some());
    let never = |_: &str| -> Vec<Nest> { panic!("the lexer must not see oversized text") };
    assert!(size_problem("abcdef", 3, 10, 10, never).is_some());
}

#[test]
fn deep_work_runs_on_a_big_stack_and_a_panic_is_caught() {
    #[inline(never)]
    fn recurse(n: u32) -> u64 {
        let pad = std::hint::black_box([1u8; 1024]);
        if n == 0 { 0 } else { u64::from(pad[0]) + recurse(n - 1) }
    }
    // About 20 MB of frames: far past a default thread's 2 MB.
    assert_eq!(on_deep_stack(|| recurse(20_000)).unwrap(), 20_000);
    assert!(on_deep_stack(|| -> u8 { panic!("parser bug") }).is_err());
}
