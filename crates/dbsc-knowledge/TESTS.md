# Old tests (tag `dotnet-final`) and their Rust tests

## ImporterTests.cs (12 methods)

| Old test | Rust test (`tests/`) |
|---|---|
| Csv_adds_meanings_values_and_joins_and_flags_unknown_names | `importers.rs::csv_adds_meanings_values_and_joins_and_flags_unknown_names` |
| Upload_never_overrides_a_user_edit_and_a_second_upload_adds_nothing | `importers.rs::upload_never_overrides_a_user_edit_and_a_second_upload_adds_nothing` |
| Json_dictionary_merges_meanings_glossary_and_description | `importers.rs::json_dictionary_merges_meanings_glossary_and_description` |
| Markdown_and_docx_text_become_the_description | `importers.rs::markdown_and_docx_text_become_the_description` |
| Mermaid_guesses_columns_and_leaves_the_join_unconfirmed | `importers.rs::mermaid_guesses_columns_and_leaves_the_join_unconfirmed` |
| Dictionary_confirms_a_join_the_diagram_only_guessed | `importers.rs::dictionary_confirms_a_join_the_diagram_only_guessed` |
| Dbml_refs_become_joins (3 cases) | `importers.rs::dbml_refs_become_joins` (the 3 cases and a quoted one) |
| Unsupported_or_damaged_files_are_refused (4 cases) | `importers.rs::unsupported_or_damaged_files_are_refused` |
| Postgres_ddl_adds_joins_and_comments_and_lists_what_it_could_not_read | `ddl.rs::postgres_ddl_adds_joins_and_comments_and_lists_what_it_could_not_read` |
| Sql_server_ddl_adds_table_and_column_foreign_keys | `ddl.rs::sql_server_ddl_adds_table_and_column_foreign_keys` |
| Ddl_needs_a_known_dialect | `ddl.rs::ddl_needs_a_known_dialect` |
| Images_and_pdf_are_stored_but_not_read | `importers.rs::images_and_pdf_are_stored_but_not_read` |

## MergerTests.cs (1 method)

| Old test | Rust test |
|---|---|
| Keeps_edits_and_own_joins_drops_what_the_database_no_longer_has | `merger.rs::keeps_edits_and_own_joins_drops_what_the_database_no_longer_has` (the live model is written out; `SchemaRows`, which drops the key to a hidden column, is lane B's) |

13 of 13 ported, 0 dropped. At commit `7688c7d` the crate has 153 tests, all passed (no database, no model). The same 153 passed in the integration run at `936a1ab` with both sample servers up.

## From SecurityTests.cs (the parts in this crate)

| Old test | Rust test |
|---|---|
| Database_text_of_a_data_error_never_reaches_the_model (4 cases) | `prompts.rs::database_text_of_a_data_error_never_reaches_the_model` (2 written in the test, 2 read from the corpus `error_leak`) |
| A_deeply_nested_upload_is_refused_with_a_plain_message (2 cases) | `ddl.rs::a_deeply_nested_upload_is_refused_with_a_plain_message` |
| The_longest_chains_within_the_limits_do_not_end_the_process (upload half, 2 cases) | `ddl.rs::the_longest_chains_within_the_limits_do_not_end_the_process` (the guard half is in `dbsc-guard`) |

## New

- `prompts.rs`: the rule text per dialect and reply profile, and the two fields of the `json` reply. `prompt_parity.rs` (the reference prompts, string for string) is removed: see `tests/MAPPING.md`.
- `limits.rs`: upload limits (finding H3). `prompts.rs`: error text (H2), narrowing, escaping. `narrowing.rs` (PLAN.md 11.3, step 2): the rules, and `hard_questions_keep_their_tables` (table hits, and a `bigshop-easy` median whole prompt of at most 9,200 characters; judged on `wide`, the numbers of `strict` and `whole` are only printed), and one test per value of `send_tables` (step 2b), which reads the sample catalogs from their `postgres.sql` (`common/samples.rs`), no database or model (`--nocapture` prints hits, misses and prompt sizes).
- `importers.rs`, `ddl.rs`, `merger.rs`: the rest (JSON keys in any case, CSV quoting, management tool scripts).
- `views.rs` (PLAN.md 11.3, step 4, task 1): the stored shape of a view, the merge keeping views, the upload storing them unconfirmed and never over a confirmed or written one, and the name, clash and size rules. `import_keeps_views_unconfirmed` also shows that a stored view changes no prompt.
- `views_guard.rs` (step 4, task 2), with the real guard: which stored views are usable, the choice (`a_view_never_replaces_tables`) and the view block, the splice in front of the model's SQL, `corpus_through_a_view_is_refused` (every attack of the guard corpus as a view's SQL and as model SQL over a view; `--nocapture` prints the counts) and `the_sample_views_pass_the_guard`.
- `saved.rs` (PLAN.md 11.3, step 5, task 1): when two questions are the same (words, numbers, signs, period forms), the SQL that is stored (marks for the dates of a period, or refused), filling the marks for another period, and `a_filled_template_passes_the_guard` with the real guard on both dialects. Today is passed in; no database and no model. Fix round after review 3272: the reviewer's F-1 and F-2 lists, the rules that refuse a pattern (a year number, a year in a name or text, a compared date part), the added relative words, and brackets and decimal commas in matching. `prompts.rs`: no control or line separator character from uploaded text reaches the prompt.
- `limits.rs`: a `.sql` file is at most 2 MB (every other type 10 MB), because the tokenizer holds every token. Measured at 2 MB with `/usr/bin/time -l` on a debug test binary: worst input `x;` repeated, 668 MB peak.
- `ddl.rs`: T-SQL without `;` or `GO`. For SQL Server a statement also ends where one of these words, outside all brackets, starts the next: `CREATE`, `ALTER`, `DROP TABLE` (view, index, procedure, function, trigger), `SET`, `INSERT`, `UPDATE`, `DELETE`, `USE`, `PRINT`, `EXEC`, `DECLARE`, `GRANT`, `IF`, `BEGIN`, `END`.

## T-SQL still not read

- Without `;` or `GO`, a statement that starts with any other word (for example `SELECT`, `WITH`, `MERGE`, `RAISERROR`, `TRUNCATE`, `SAVE`) stays with the one before it. If that one is a `CREATE TABLE` or `ALTER TABLE`, it is listed as skipped and its keys are lost.
- Inside procedure and trigger bodies the words above split too, so a `CREATE TABLE` or `ALTER TABLE` written there is read like any other (a temporary table shows as unknown).
- Comments on tables and columns written as `sp_addextendedproperty` are listed as skipped, as before.
