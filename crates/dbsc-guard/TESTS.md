# Old guard tests and where they are now (PLAN.md 10.4, gate 6)

Reference: `tests/DbSchemaChat.Tests/{GuardTests,SecurityTests}.cs` at `dotnet-final`. Files are under `crates/dbsc-guard/tests/` unless a crate is named.

In the integration run at `936a1ab` with both sample servers up: 156 tests of this crate passed, and `server_truth` (in `dbsc-db`) 13 of 13.

## GuardTests

| Old test | Now |
|---|---|
| `Attack_is_rejected` | corpus: `corpus.rs` `postgres_attacks_are_refused`, `sql_server_attacks_are_refused` |
| `Safe_query_is_allowed` | corpus: `corpus.rs` `postgres_report_queries_are_allowed`, `sql_server_report_queries_are_allowed` |
| `Tricks_are_rejected` | `guard.rs` `tricks_are_rejected` |
| `Ordinary_report_queries_are_allowed` | `guard.rs` `ordinary_report_queries_are_allowed` |
| `Nothing_hides_anywhere_in_the_tree` | `guard.rs` `nothing_hides_anywhere_in_the_tree` (now also 31 T-SQL places) |
| `Rejections_say_whether_another_attempt_is_allowed` | `guard.rs` `rejections_say_whether_another_attempt_is_allowed` |
| `The_longest_series_is_a_setting` | `guard.rs` `the_longest_series_is_a_setting` |
| `Only_parse_errors_and_unknown_tables_are_worth_a_repair` | `guard.rs` `rejections_say_whether_another_attempt_is_allowed` (last rows) |

## SecurityTests

| Old test | Now |
|---|---|
| `Case_sensitive_database_matches_names_exactly` | corpus: `corpus.rs` `case_sensitive_database_matches_names_exactly`; `review.rs` `h5_case_sensitive_names_are_matched_exactly` |
| `Case_sensitive_database_still_takes_the_exact_name` | corpus: `corpus.rs` `case_sensitive_database_still_takes_the_exact_name` |
| `Unknown_name_rule_refuses_to_run` | `guard.rs` `unknown_name_rule_refuses_to_run` |
| `The_name_rule_comes_from_the_collation` | `dbsc-db`, `src/format.rs` `the_name_rule_comes_from_the_collation` |
| `Deep_nesting_is_refused_before_parsing` | `review.rs` `h3_deep_nesting_is_refused_before_parsing` |
| `A_deeply_nested_upload_is_refused_with_a_plain_message` | `dbsc-knowledge` (uploads are lane C) |
| `The_longest_chains_within_the_limits_do_not_end_the_process` | `review.rs` `h3_the_longest_chains_within_the_limits_do_not_end_the_process`; the upload half is `dbsc-knowledge` |
| `Length_words_and_depth_limits_are_settings` | `review.rs` `h3_length_words_and_depth_limits_are_settings` |
| `A_limit_outside_its_range_stops_the_app` | `dbsc-core`, `tests/limits.rs` |
| `Ordinary_queries_still_pass` | `review.rs` `h1_ordinary_ways_of_naming_a_column_still_pass` |
| `Other_spellings_of_the_same_tricks_are_refused` | `review.rs` `h4_only_iso_series_bounds_are_read`, `h4_text_building_spelled_other_ways` |
| `Database_text_of_a_data_error_never_reaches_the_model` | `dbsc-knowledge`, `tests/prompts.rs` (error text is lane C); `review.rs` `h2_the_leaking_statements_are_ordinary_to_the_guard` shows the guard lets the statements through |
| `Compile_errors_keep_their_text` | `dbsc-knowledge`, `tests/prompts.rs` |

## New in the port

| Test | What it holds |
|---|---|
| `src/reparse.rs` (7 tests) | proof step 3: `parse(print(tree)) == tree` for the corpus, every supported construct and 12,000 generated trees |
| `probe.rs` | proof step 5: the T-SQL probe list |
| `review.rs` `c1_*`, `h1_*`, `h4_*`, `h5_*` | every repro of review 3079 by name |
| `review.rs` `characters_the_server_might_read_differently_are_refused`, `hostile_nesting_within_the_limits_is_answered_quickly` | ADR rule 5; no parser blow-up |
| `guard.rs` `only_the_printed_text_can_be_executed`, `an_order_the_server_reads_differently_needs_brackets` | what is printed, and that it means what was written |
| `guard.rs` `sql_server_text_that_is_not_ascii_needs_n`, `sql_server_names_may_not_hold_u_ffff`, `sql_server_time_zone_beside_arithmetic_needs_brackets`, `chains_postgres_does_not_read_need_brackets`, `sql_server_order_by_inside_a_union_side_is_refused` | what proof step 4 removed |
| `review3083.rs` `r3083_*` (16 tests in the file) | review 3083: C1, H1 (a) and (b), M3 (a); `r3083_c1_function_list_by_class` holds the allow-list by size class. `r3083_m3_system_schema_listed_is_refused` replaces `m3_a_listed_catalog_table_is_read_as_the_reference_did` |
| `dbsc-db`, `tests/server_truth.rs` (13 tests, live, ignored by default) | proof step 4: printed text on the two sample servers: `cargo test -p dbsc-db --offline --locked --test server_truth -- --ignored --test-threads=1 --nocapture` |

| `review3172.rs` `r3172_*` (13 tests) | security re-check A: C1 whole-row references and the other row, array and document forms, H1 alias with a point, N2-A computed numbers |

| `review3192.rs` `r3192_*` (20 tests) | security re-check A2: C-1 `||`, C-2 numbers read from text, H-1 wide rows, M-1 percentile fraction, L-1 `"*VALUES*"`, and `r3192_table_*` for the lines of the report's class table |
| `review3196.rs` `r3196_*` (10 tests) | security re-check A3: H-2 hidden columns behind a star, H-3 copies outside the row, M-2 written text times series rows, C-3 the type of every written text (`r3196_c3_*`) |
| `review3204.rs` `r3204_*` (10 tests) | combined re-check: H-3 every call result and every use of a sub-query value, summed over the statement; M-2 written numbers as row width; L-5 two types make no type. Fix round A5 also moved some allowed bounds in `review3083.rs`, `review3192.rs` and `review3196.rs` downwards |
| `review3216.rs` `r3216_*` (10 tests), `src/reparse.rs` `r3216_*` | re-check A5: H-4 fences printed for computed sub-queries and WITH queries, not for plain ones; BETWEEN inside a tested value refused and the tested value counted twice; M-2 written values capped at 10,000 characters in a row over tables, VALUES, set operations and joins; L-5 types kept by position, no type from others for an unknown tested value. Forms are small and nothing runs on a database. One line of `review3196.rs` moved: 20,000 written characters over a table are now refused. Since a later change the refusal of BETWEEN inside a tested value is gone: the copies are weighed |
| `review3216_in.rs` `r3216_in_*` (5 tests) | re-check A5: operands a server writes more than once (IN lists, BETWEEN, SQL Server coalesce, nullif, CASE); guard and printed text only |
| `review3298.rs` `r3298_*` (15 tests), `src/weight.rs` (2 tests) | re-check 3298 and ADR 0004 sections 15 to 17: one weight for copied parts (at most 20,000), R-4, R-5, R-7; guard only |
| `review3298.rs` `r3342_k1_*` (2 tests) | security reading 3342, K-1: a PostgreSQL IN list weighs by its number of items; a long time value before a long INTERVAL list is refused, lists over a plain column are still allowed on both servers. Guard only, nothing runs on a database |
| `m3_excluded.rs` `m3_*` (4 tests), `corpus.rs::an_excluded_column_is_never_read`, `src/reparse.rs::a_cut_table_reads_back_the_same` | ADR 0004 step 3: a column marked "Do not use" is never written; the cut sub-query reads back the same |
| `src/reparse.rs` `literals_are_typed` | C-3 invariant: no bare string literal in printed PostgreSQL text, over the corpus, the construct list and the generated trees |
| `dbsc-db`, `tests/server_truth.rs` `h_postgres_r3196_c3_*`, `i_postgres_reference_sql_*` | C-3 on a throwaway database (must-allow forms give the same rows; the report's table is refused by the guard, and by the server when the guard does not know the types); the sample reference SQL as written and as printed |
| `dbsc-db`, `tests/server_truth.rs` `g_postgres_pipes_and_numbers_from_text` | the `||` casts and the sized `numeric` cast on the server, with the catalog's own type names; the deliberate difference is asserted |

Count at commit `7688c7d`, all passed: 156 (9 in `src/`, 147 in `tests/`).

The guard tests give `cust_mst` one more column than the sample database, `tags` (`text[]` on PostgreSQL), and the
catalog types of the columns (`tests/common/mod.rs`), for the corpus repros of that task. Fix round A4 adds a column of
each type of the C-3 table there.

`review3083.rs::safe_sql_carries_the_tables_it_reads` (ADR 0004): the printed statement carries each table read with
the catalog's columns, for the check before a run.

`m4_wrapper.rs` `m4_*` (3 tests) and `src/reparse.rs::the_wrapper_keeps_every_written_text_typed` (ADR 0004, M4): the
wrapper that cuts large cells in PostgreSQL is made from a `SafeSql`; only marked columns are cut; no column name leaves
its quotes. `dbsc-core/tests/safe_sql_callers.rs` lists the two places in the guard that make a `SafeSql`.
