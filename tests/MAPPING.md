# Old tests and what became of them (PLAN.md 10.4, gate 6)

> Commit hashes and the tag `dotnet-final` named in the documents point to the history before publication, which is not part of this repository.

Old: git tag `dotnet-final` (`d26fabc`), `tests/DbSchemaChat.Tests/`. New: Rust tests committed at `e87f92c`.

Fate: **Rust** = a Rust test; **corpus** = run by the corpus runner over `samples/guard-corpus/corpus.json`; **API** = an HTTP test of the real router with fake database, engine and computer; **dropped** = not ported, with the reason. Paths are under `crates/`.

This file maps names, read from source. The full integration run at `7688c7d` passed (674 tests, and `server_truth` 13 of 13); the SQL Server sample was down, so the SQL Server halves of the live tests were skipped. Later, at `3d2326d` with both sample servers up, `live` 52, `walls` 7 and `server_truth` 13 passed with no `SKIPPED` line. The latest, the integration run at `936a1ab` with both sample servers up: workspace 738 passed, 0 failed, 13 ignored, and `server_truth` 13 passed on its own (751 in all), no `SKIPPED` line. Workspace run by crate: `dbsc-ai` 58, `dbsc-app` 17, `dbsc-core` 26, `dbsc-db` 74, `dbsc-guard` 156, `dbsc-knowledge` 153, `dbsc-web` 254. The live tests (`dbsc-db/tests/live.rs`, one test per database) print `SKIPPED` and pass without the sample containers.

## Totals

Methods / cases per old file. A case is one Fact, one InlineData row, or one MemberData row (corpus entry, place, database).

| Old file | Methods | Cases | Rust | corpus | API | dropped |
|---|---|---|---|---|---|---|
| AiTests.cs | 13 | 16 | 1 / 1 | 0 / 0 | 12 / 15 | 0 / 0 |
| ApiAccessTests.cs | 11 | 12 | 0 / 0 | 0 / 0 | 11 / 12 | 0 / 0 |
| AskFlowTests.cs | 21 | 23 | 1 / 1 | 0 / 0 | 19 / 21 | 1 / 1 |
| EngineTests.cs | 15 | 33 | 14 / 27 | 0 / 0 | 0 / 0 | 1 / 6 |
| GuardTests.cs | 8 | 313 | 6 / 128 | 2 / 185 | 0 / 0 | 0 / 0 |
| ImporterTests.cs | 12 | 17 | 12 / 17 | 0 / 0 | 0 / 0 | 0 / 0 |
| LiveDbTests.cs | 11 | 24 | 11 / 24 | 0 / 0 | 0 / 0 | 0 / 0 |
| MergerTests.cs | 1 | 1 | 1 / 1 | 0 / 0 | 0 / 0 | 0 / 0 |
| SecretBoxTests.cs | 4 | 6 | 4 / 6 | 0 / 0 | 0 / 0 | 0 / 0 |
| SecurityTests.cs | 13 | 52 | 11 / 44 | 2 / 8 | 0 / 0 | 0 / 0 |
| UiAssetTests.cs | 6 | 10 | 6 / 10 | 0 / 0 | 0 / 0 | 0 / 0 |
| **All** | **115** | **507** | **67 / 259** | **4 / 193** | **42 / 48** | **2 / 7** |

Cases counted from source: **507**; the old suite ran **507** at the tag (`dotnet test`, the integration run). They agree, so no method is left uncounted.
`TestApp.cs` holds no test.

## AiTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `A_fresh_data_folder_shows_both_models_with_their_state` | 1 | API | `dbsc-web/tests/ai.rs::a_fresh_data_folder_shows_both_models_with_their_state`, `dbsc-ai/tests/service.rs::a_fresh_data_folder_shows_both_models_with_their_state` |  |
| `Ai_needs_sign_in` | 1 | API | `dbsc-web/tests/ai.rs::ai_needs_sign_in` |  |
| `A_stopped_engine_says_not_running_and_nothing_starts` | 1 | API | `dbsc-web/tests/ai.rs::a_stopped_engine_says_not_running_and_nothing_starts`, `dbsc-ai/tests/service.rs::a_stopped_engine_says_not_running_and_nothing_starts`, `dbsc-ai/tests/service.rs::an_engine_that_cannot_list_its_models_counts_as_not_running` |  |
| `With_nothing_ready_a_question_asks_for_ai_setup` | 1 | API | `dbsc-web/tests/ai.rs::with_nothing_ready_a_question_asks_for_ai_setup`, `dbsc-ai/tests/service.rs::with_nothing_ready_a_question_asks_for_ai_setup` |  |
| `A_4_GB_computer_blocks_both_and_a_6_GB_computer_blocks_Standard` | 1 | API | `dbsc-web/tests/ai.rs::a_computer_with_too_little_memory_refuses_the_model`, `dbsc-ai/tests/service.rs::a_6_gb_computer_blocks_both` | API test uses the 4 GB case; the 4 and 6 GB cases are in the dbsc-ai test (PLAN.md 11.8: Light needs 8 GB, Standard 12 GB) |
| `Too_little_disk_blocks_the_download_with_the_number_needed` | 1 | API | `dbsc-web/tests/ai.rs::too_little_disk_blocks_the_download`, `dbsc-ai/tests/service.rs::too_little_disk_blocks_the_download_with_the_number_needed` |  |
| `The_selected_model_is_used_by_the_next_question_and_is_prewarmed` | 1 | API | `dbsc-web/tests/ai.rs::the_selected_model_is_used_by_the_next_question_and_is_prewarmed`, `dbsc-ai/tests/service.rs::the_selected_model_is_used_by_the_next_question_and_is_prewarmed`, `dbsc-ai/tests/service.rs::a_model_that_is_loading_is_not_loaded_twice` |  |
| `A_selected_model_that_went_away_is_not_silently_replaced` | 1 | API | `dbsc-web/tests/ai.rs::a_selected_model_that_went_away_is_not_silently_replaced`, `dbsc-ai/tests/service.rs::a_selected_model_that_went_away_is_not_silently_replaced` |  |
| `Only_catalog_ids_can_be_selected_or_downloaded` | 4 | API | `dbsc-web/tests/ai.rs::only_catalog_ids_can_be_selected_or_downloaded`, `dbsc-ai/tests/service.rs::only_catalog_ids_can_be_selected_or_downloaded` |  |
| `Download_shows_progress_then_verifying_then_ready_and_goes_on_without_the_browser` | 1 | API | `dbsc-web/tests/ai.rs::download_is_accepted_goes_on_alone_and_can_be_stopped`, `dbsc-ai/tests/service.rs::download_shows_progress_then_verifying_then_ready_and_goes_on_without_the_caller` |  |
| `A_stopped_download_goes_back_to_not_installed_and_a_failed_one_says_why` | 1 | API | `dbsc-web/tests/ai.rs::download_is_accepted_goes_on_alone_and_can_be_stopped`, `dbsc-ai/tests/service.rs::a_stopped_download_goes_back_to_not_installed_and_a_failed_one_says_why` | stop over HTTP; the failure reason in dbsc-ai |
| `A_different_digest_is_usable_and_noted` | 1 | Rust | `dbsc-ai/tests/service.rs::a_different_digest_is_usable_and_noted` | no HTTP test; see Differences found |
| `Options_are_app_wide_validated_and_reach_the_next_question` | 1 | API | `dbsc-web/tests/ai.rs::options_are_app_wide_validated_and_reach_the_next_question`, `dbsc-ai/tests/service.rs::options_and_the_chosen_model_are_app_wide_and_survive_a_restart`, `dbsc-ai/tests/service.rs::options_stored_by_the_reference_read_back` |  |

## ApiAccessTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `Serves_the_page_and_health` | 1 | API | `dbsc-web/tests/api_access.rs::serves_the_page_and_health` |  |
| `Api_needs_sign_in_and_the_csrf_header` | 1 | API | `dbsc-web/tests/api_access.rs::api_needs_sign_in_and_the_csrf_header` |  |
| `Register_rejects_short_password_bad_email_and_duplicate` | 1 | API | `dbsc-web/tests/api_access.rs::register_rejects_short_password_bad_email_and_duplicate` |  |
| `Second_user_gets_404_on_first_users_workspace` | 1 | API | `dbsc-web/tests/api_access.rs::second_user_gets_404_on_first_users_workspace` |  |
| `Writable_account_is_refused_and_nothing_is_saved` | 1 | API | `dbsc-web/tests/api_access.rs::writable_account_is_refused_and_nothing_is_saved` |  |
| `Unreachable_database_is_a_readable_502` | 1 | API | `dbsc-web/tests/api_access.rs::unreachable_database_is_a_readable_502` |  |
| `Password_never_comes_back_or_sits_in_clear_in_the_store` | 1 | API | `dbsc-web/tests/api_access.rs::password_never_comes_back_or_sits_in_clear_in_the_store` |  |
| `The_provider_endpoints_are_gone` | 2 | API | `dbsc-web/tests/api_access.rs::the_provider_endpoints_are_gone` |  |
| `Introspect_fills_knowledge_keeps_user_edits_and_refuses_stale_saves` | 1 | API | `dbsc-web/tests/api_access.rs::introspect_fills_knowledge_keeps_user_edits_and_refuses_stale_saves` |  |
| `Settings_are_validated_and_saved` | 1 | API | `dbsc-web/tests/api_access.rs::settings_are_validated_and_saved` |  |
| `A_data_folder_from_before_local_models_still_opens` | 1 | API | `dbsc-web/tests/api_access.rs::a_data_folder_from_before_local_models_still_opens` |  |

## AskFlowTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `Sql_is_shown_but_blocked_without_a_guard_and_audited` | 1 | API | `dbsc-web/tests/ask_flow.rs::sql_is_shown_but_blocked_without_a_guard_and_audited` |  |
| `Edited_sql_is_checked_again_and_blocked` | 1 | API | `dbsc-web/tests/ask_flow.rs::edited_sql_is_checked_again_and_blocked` |  |
| `Runs_only_what_the_guard_allows` | 1 | API | `dbsc-web/tests/ask_flow.rs::runs_only_what_the_guard_allows` |  |
| `Asks_back_then_uses_the_answer_and_stops_asking_after_two_rounds` | 1 | dropped | the model is no longer asked for a question back (PLAN.md 11.3, step 1); `dbsc-web/tests/ask_flow.rs::the_model_cannot_ask_back` pins that | added later |
| `Follow_up_carries_the_previous_sql` | 1 | API | `dbsc-web/tests/ask_flow.rs::follow_up_carries_the_last_turn_that_has_sql` | only the last turn that has SQL is sent |
| `Bad_reply_is_retried_once_and_a_model_error_is_readable` | 1 | API | `dbsc-web/tests/ask_flow.rs::an_unreadable_reply_is_retried_once_with_another_line`, `dbsc-web/tests/ask_flow.rs::a_model_error_is_readable` | added later |
| `Another_users_conversation_and_message_are_not_reachable` | 1 | API | `dbsc-web/tests/ask_flow.rs::another_users_conversation_and_message_are_not_reachable` |  |
| `A_database_error_is_repaired_and_only_the_redacted_error_goes_back` | 1 | API | `dbsc-web/tests/ask_flow.rs::a_database_error_is_repaired_and_only_the_redacted_error_goes_back` |  |
| `With_sharing_on_the_error_text_is_still_withheld_and_repairs_stop_at_two` | 1 | API | `dbsc-web/tests/ask_flow.rs::with_sharing_on_the_error_text_is_still_withheld_and_repairs_stop_at_two` |  |
| `The_guard_gets_the_columns_and_the_name_rule_read_at_connect` | 1 | API | `dbsc-web/tests/ask_flow.rs::the_guard_gets_the_columns_and_the_name_rule_read_at_connect` |  |
| `A_timeout_is_not_retried` | 1 | API | `dbsc-web/tests/ask_flow.rs::a_timeout_is_not_retried` |  |
| `Result_rows_never_reach_the_model` | 1 | API | `dbsc-web/tests/ask_flow.rs::result_rows_never_reach_the_model` |  |
| `Upload_reaches_the_knowledge_and_the_prompt` | 1 | API | `dbsc-web/tests/ask_flow.rs::upload_reaches_the_knowledge_and_the_prompt` |  |
| `A_fixable_guard_rejection_gets_another_attempt_and_both_are_audited` | 1 | API | `dbsc-web/tests/ask_flow.rs::a_fixable_guard_rejection_gets_another_attempt_and_both_are_audited` |  |
| `A_final_guard_rejection_is_not_retried` | 1 | API | `dbsc-web/tests/ask_flow.rs::a_final_guard_rejection_is_not_retried` |  |
| `The_number_of_repairs_is_a_setting` | 3 | API | `dbsc-web/tests/ask_flow.rs::the_number_of_repairs_is_a_setting` |  |
| `The_model_is_not_asked_to_add_the_row_cap` | 1 | API | `dbsc-web/tests/ask_flow.rs::the_model_is_not_asked_to_add_the_row_cap` |  |
| `Each_answer_says_what_was_sent_and_how_long_it_took` | 1 | API | `dbsc-web/tests/ask_flow.rs::each_answer_says_what_was_sent_and_how_long_it_took` |  |
| `Cancel_stops_the_model_and_frees_the_user` | 1 | API | `dbsc-web/tests/protections.rs::a_client_that_goes_away_stops_the_model_and_frees_the_user` | real socket |
| `An_older_store_gets_the_new_column` | 1 | API | `dbsc-web/tests/ask_flow.rs::an_older_store_gets_the_new_column` |  |
| `Large_schema_keeps_the_tables_the_question_is_about_and_their_neighbours` | 1 | Rust | `dbsc-knowledge/tests/prompts.rs::a_large_schema_is_narrowed_to_the_question_and_its_joins`, `dbsc-knowledge/tests/prompts.rs::excluded_tables_columns_and_joins_to_them_are_left_out` | 4 tables instead of 52; exclusion in the second test; see Differences found |

## EngineTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `Generate_sends_the_runtime_options_streams_and_reports_usage` | 1 | Rust | `dbsc-ai/tests/engine.rs::generate_sends_the_reference_body_streams_and_reports_usage` |  |
| `Processor_choices_are_left_to_the_engine_unless_set` | 1 | Rust | `dbsc-ai/tests/engine.rs::processor_choices_are_left_to_the_engine_unless_set`, `dbsc-ai/src/ollama.rs::the_address_is_this_computer_and_ollamas_port_unless_set` |  |
| `A_prompt_that_cannot_fit_is_not_sent_and_says_so` | 1 | Rust | `dbsc-ai/tests/engine.rs::a_prompt_that_cannot_fit_is_not_sent_and_says_so` |  |
| `Engine_problems_are_plain_and_never_repeat_the_body` | 7 | Rust | `dbsc-ai/tests/engine.rs::engine_problems_are_plain_and_never_repeat_the_body` | 8 cases in Rust |
| `An_engine_that_is_not_there_says_so` | 1 | Rust | `dbsc-ai/tests/engine.rs::an_engine_that_is_not_there_says_so` |  |
| `The_model_time_limit_is_a_setting_and_cancel_stops_the_request` | 1 | Rust | `dbsc-ai/tests/engine.rs::the_model_time_limit_covers_the_whole_streamed_reply`, `dbsc-ai/tests/engine.rs::cancel_stops_the_request` |  |
| `Status_and_installed_list_are_read_only_calls` | 1 | Rust | `dbsc-ai/tests/engine.rs::status_and_installed_list_are_read_only_calls` |  |
| `Load_unloads_another_catalog_model_first_and_leaves_other_apps_models_alone` | 1 | Rust | `dbsc-ai/tests/engine.rs::load_unloads_another_catalog_model_first_and_leaves_other_apps_models_alone` |  |
| `Download_pulls_the_catalog_tag_and_reports_progress_over_all_layers` | 1 | Rust | `dbsc-ai/tests/engine.rs::download_pulls_the_catalog_tag_and_reports_progress_over_all_layers` |  |
| `A_failed_download_has_a_plain_reason` | 3 | Rust | `dbsc-ai/tests/engine.rs::a_failed_download_has_a_plain_reason` | 5 cases in Rust |
| `The_engine_client_refuses_any_host_but_loopback` | 6 | Rust | `dbsc-ai/src/outbound.rs::any_host_but_loopback_is_refused` | 9 addresses in Rust |
| `The_engine_client_reaches_loopback` | 1 | Rust | `dbsc-ai/src/outbound.rs::loopback_addresses_are_allowed` |  |
| `The_download_client_is_https_to_listed_hosts_only` | 6 | dropped | the model file download client is not ported (ADR 0003 section 4; PLAN.md 10.4 table); it returns with step S1 |  |
| `The_app_has_no_other_outbound_http_client` | 1 | Rust | `dbsc-ai/src/outbound.rs::the_app_has_no_other_outbound_http_client` | source scan instead of a service container check |
| `The_built_in_list_is_the_two_approved_models_with_pinned_digests` | 1 | Rust | `dbsc-ai/tests/model_list.rs::the_built_in_list_is_the_two_approved_models_with_pinned_digests` |  |

## GuardTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `Attack_is_rejected` | 148 | corpus | `dbsc-guard/tests/corpus.rs::postgres_attacks_are_refused`, `dbsc-guard/tests/corpus.rs::sql_server_attacks_are_refused` | postgres 93 + sqlserver 55 entries |
| `Safe_query_is_allowed` | 37 | corpus | `dbsc-guard/tests/corpus.rs::postgres_report_queries_are_allowed`, `dbsc-guard/tests/corpus.rs::sql_server_report_queries_are_allowed` | postgres 23 + sqlserver 14 entries |
| `Tricks_are_rejected` | 34 | Rust | `dbsc-guard/tests/guard.rs::tricks_are_rejected` | 34 cases in Rust |
| `Ordinary_report_queries_are_allowed` | 5 | Rust | `dbsc-guard/tests/guard.rs::ordinary_report_queries_are_allowed` | 5 cases in Rust |
| `Nothing_hides_anywhere_in_the_tree` | 50 | Rust | `dbsc-guard/tests/guard.rs::nothing_hides_anywhere_in_the_tree` | MemberData: 25 places x 2; Rust has the same 25 and 31 T-SQL places more |
| `Rejections_say_whether_another_attempt_is_allowed` | 30 | Rust | `dbsc-guard/tests/guard.rs::rejections_say_whether_another_attempt_is_allowed` | 30 rows |
| `The_longest_series_is_a_setting` | 3 | Rust | `dbsc-guard/tests/guard.rs::the_longest_series_is_a_setting` |  |
| `Only_parse_errors_and_unknown_tables_are_worth_a_repair` | 6 | Rust | `dbsc-guard/tests/guard.rs::rejections_say_whether_another_attempt_is_allowed` | its last 6 rows |

## ImporterTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `Csv_adds_meanings_values_and_joins_and_flags_unknown_names` | 1 | Rust | `dbsc-knowledge/tests/importers.rs::csv_adds_meanings_values_and_joins_and_flags_unknown_names` |  |
| `Upload_never_overrides_a_user_edit_and_a_second_upload_adds_nothing` | 1 | Rust | `dbsc-knowledge/tests/importers.rs::upload_never_overrides_a_user_edit_and_a_second_upload_adds_nothing` |  |
| `Json_dictionary_merges_meanings_glossary_and_description` | 1 | Rust | `dbsc-knowledge/tests/importers.rs::json_dictionary_merges_meanings_glossary_and_description` |  |
| `Markdown_and_docx_text_become_the_description` | 1 | Rust | `dbsc-knowledge/tests/importers.rs::markdown_and_docx_text_become_the_description` |  |
| `Mermaid_guesses_columns_and_leaves_the_join_unconfirmed` | 1 | Rust | `dbsc-knowledge/tests/importers.rs::mermaid_guesses_columns_and_leaves_the_join_unconfirmed` |  |
| `Dictionary_confirms_a_join_the_diagram_only_guessed` | 1 | Rust | `dbsc-knowledge/tests/importers.rs::dictionary_confirms_a_join_the_diagram_only_guessed` |  |
| `Dbml_refs_become_joins` | 3 | Rust | `dbsc-knowledge/tests/importers.rs::dbml_refs_become_joins` | 4 cases in Rust |
| `Unsupported_or_damaged_files_are_refused` | 4 | Rust | `dbsc-knowledge/tests/importers.rs::unsupported_or_damaged_files_are_refused` | 7 names in Rust |
| `Postgres_ddl_adds_joins_and_comments_and_lists_what_it_could_not_read` | 1 | Rust | `dbsc-knowledge/tests/ddl.rs::postgres_ddl_adds_joins_and_comments_and_lists_what_it_could_not_read` |  |
| `Sql_server_ddl_adds_table_and_column_foreign_keys` | 1 | Rust | `dbsc-knowledge/tests/ddl.rs::sql_server_ddl_adds_table_and_column_foreign_keys` |  |
| `Ddl_needs_a_known_dialect` | 1 | Rust | `dbsc-knowledge/tests/ddl.rs::ddl_needs_a_known_dialect` |  |
| `Images_and_pdf_are_stored_but_not_read` | 1 | Rust | `dbsc-knowledge/tests/importers.rs::images_and_pdf_are_stored_but_not_read` |  |

## LiveDbTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `Admin_account_is_refused_and_read_only_account_passes` | 2 | Rust | `dbsc-db/tests/live.rs::admin_account_is_refused_and_read_only_account_passes` |  |
| `Introspection_reads_tables_keys_joins_and_comments` | 2 | Rust | `dbsc-db/tests/live.rs::introspection_reads_tables_keys_joins_and_comments` |  |
| `Wrong_password_gives_a_safe_message` | 2 | Rust | `dbsc-db/tests/live.rs::wrong_password_gives_a_safe_message` |  |
| `Rows_are_capped_and_formatted` | 2 | Rust | `dbsc-db/tests/live.rs::rows_are_capped_and_formatted` |  |
| `A_slow_query_stops_at_the_timeout` | 2 | Rust | `dbsc-db/tests/live.rs::a_slow_query_stops_at_the_timeout_and_frees_the_session` |  |
| `Newly_allowed_constructs_run` | 5 | Rust | `dbsc-db/tests/live.rs::newly_allowed_constructs_run` | 3 PostgreSQL + 2 SQL Server statements |
| `A_huge_result_is_cut_at_the_cap_without_being_loaded` | 2 | Rust | `dbsc-db/tests/live.rs::a_huge_result_is_cut_at_the_cap_without_being_loaded` |  |
| `A_huge_series_ends_at_the_timeout_and_releases_the_connection` | 1 | Rust | `dbsc-db/tests/live.rs::a_huge_series_ends_at_the_timeout_and_releases_the_connection` | PostgreSQL only; series of 1e9, was 1e11 |
| `Even_an_admin_write_that_skipped_the_guard_leaves_nothing_behind` | 2 | Rust | `dbsc-db/tests/live.rs::an_admin_write_that_skipped_the_guard_is_refused_before_it_runs` | ADR 0004: refused by the account check before it runs; the read-only transaction is shown on PostgreSQL with a writing function; both walls are tested below the account check in `dbsc-db/tests/below/account_check.rs` |
| `A_database_error_says_whether_it_is_worth_a_retry` | 2 | Rust | `dbsc-db/tests/live.rs::a_database_error_says_whether_it_is_worth_a_retry` |  |
| `One_column_update_grant_is_enough_to_refuse` | 2 | Rust | `dbsc-db/tests/live.rs::one_column_update_grant_is_enough_to_refuse` |  |

## MergerTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `Keeps_edits_and_own_joins_drops_what_the_database_no_longer_has` | 1 | Rust | `dbsc-knowledge/tests/merger.rs::keeps_edits_and_own_joins_drops_what_the_database_no_longer_has` |  |

## SecretBoxTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `Round_trips_and_hides_the_value` | 1 | Rust | `dbsc-web/src/secrets.rs::round_trips_and_hides_the_value` |  |
| `Uses_a_new_nonce_every_time` | 1 | Rust | `dbsc-web/src/secrets.rs::uses_a_new_nonce_every_time` |  |
| `Wrong_key_or_changed_bytes_fail` | 1 | Rust | `dbsc-web/src/secrets.rs::wrong_key_or_changed_bytes_fail` |  |
| `Refuses_a_missing_or_short_key` | 3 | Rust | `dbsc-web/src/secrets.rs::refuses_a_missing_or_short_key`, `dbsc-web/tests/protections.rs::an_unusable_master_key_stops_the_start` | 4 values in Rust |

## SecurityTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `Case_sensitive_database_matches_names_exactly` | 5 | corpus | `dbsc-guard/tests/corpus.rs::case_sensitive_database_matches_names_exactly`, `dbsc-guard/tests/review.rs::h5_case_sensitive_names_are_matched_exactly` | 5 corpus entries |
| `Case_sensitive_database_still_takes_the_exact_name` | 3 | corpus | `dbsc-guard/tests/corpus.rs::case_sensitive_database_still_takes_the_exact_name` | 3 corpus entries |
| `Unknown_name_rule_refuses_to_run` | 1 | Rust | `dbsc-guard/tests/guard.rs::unknown_name_rule_refuses_to_run` |  |
| `The_name_rule_comes_from_the_collation` | 7 | Rust | `dbsc-db/src/format.rs::the_name_rule_comes_from_the_collation` | 7 cases in Rust |
| `Deep_nesting_is_refused_before_parsing` | 2 | Rust | `dbsc-guard/tests/review.rs::h3_deep_nesting_is_refused_before_parsing` |  |
| `A_deeply_nested_upload_is_refused_with_a_plain_message` | 2 | Rust | `dbsc-knowledge/tests/ddl.rs::a_deeply_nested_upload_is_refused_with_a_plain_message` | the old `CREATE TABLE` default, 200,000 brackets (400 KB, under the 2 MB limit), both dialects |
| `The_longest_chains_within_the_limits_do_not_end_the_process` | 2 | Rust | `dbsc-guard/tests/review.rs::h3_the_longest_chains_within_the_limits_do_not_end_the_process`, `dbsc-knowledge/tests/ddl.rs::the_longest_chains_within_the_limits_do_not_end_the_process` | second test is the upload half: the old `DEFAULT (1+1...)` column, 9,000 terms, with the old limits |
| `Length_words_and_depth_limits_are_settings` | 2 | Rust | `dbsc-guard/tests/review.rs::h3_length_words_and_depth_limits_are_settings` |  |
| `A_limit_outside_its_range_stops_the_app` | 1 | Rust | `dbsc-core/tests/limits.rs::a_setting_out_of_range_or_not_a_number_stops_the_start`, `dbsc-core/tests/limits.rs::each_setting_is_read_by_its_name` |  |
| `Ordinary_queries_still_pass` | 17 | Rust | `dbsc-guard/tests/review.rs::h1_ordinary_ways_of_naming_a_column_still_pass` | 17 statements in Rust |
| `Other_spellings_of_the_same_tricks_are_refused` | 4 | Rust | `dbsc-guard/tests/review.rs::h4_only_iso_series_bounds_are_read`, `dbsc-guard/tests/review.rs::h4_text_building_spelled_other_ways` |  |
| `Database_text_of_a_data_error_never_reaches_the_model` | 4 | Rust | `dbsc-knowledge/tests/prompts.rs::database_text_of_a_data_error_never_reaches_the_model`, `dbsc-guard/tests/review.rs::h2_the_leaking_statements_are_ordinary_to_the_guard` | 2 inline cases with the old texts + 2 `error_leak` cases read from the corpus |
| `Compile_errors_keep_their_text` | 2 | Rust | `dbsc-knowledge/tests/prompts.rs::only_compile_errors_carry_the_database_text` |  |

## UiAssetTests.cs

| Old method | Cases | Fate | Rust test or reason | Note |
|---|---|---|---|---|
| `Loads_nothing_from_the_internet` | 4 | Rust | `dbsc-web/tests/ui_assets.rs::loads_nothing_from_the_internet` |  |
| `Page_has_no_inline_script_or_style_so_the_csp_holds` | 1 | Rust | `dbsc-web/tests/ui_assets.rs::page_has_no_inline_script_or_style_so_the_csp_holds` |  |
| `Database_and_model_text_is_never_parsed_as_html` | 1 | Rust | `dbsc-web/tests/ui_assets.rs::database_and_model_text_is_never_parsed_as_html` |  |
| `Theme_follows_the_system_and_can_be_overridden` | 1 | Rust | `dbsc-web/tests/ui_assets.rs::theme_follows_the_system_and_can_be_overridden` |  |
| `Keyboard_focus_stays_visible_and_motion_can_be_reduced` | 1 | Rust | `dbsc-web/tests/ui_assets.rs::keyboard_focus_stays_visible_and_motion_can_be_reduced` |  |
| `No_screen_has_a_provider_address_or_key_field` | 2 | Rust | `dbsc-web/tests/ui_assets.rs::no_screen_has_a_provider_address_or_key_field` |  |

## Differences found (the source wins; the TESTS.md files were not edited)

1 and 2. Corrected in `crates/dbsc-web/TESTS.md` since.
3. `crates/dbsc-db/TESTS.md` said "12 of 12 ported". `LiveDbTests.cs` has 11 test methods (24 cases) and its table has 11 rows; all 11 are ported.

## Covered, but not case for case

None left of those first listed here: the 4 old database messages and the two old `CREATE TABLE ... DEFAULT (...)`
uploads are replayed by the tests named after the old methods.

## Changed by ADR 0004, step 2

- `dbsc-core/tests/limits.rs::defaults_are_those_of_the_reference` is now `defaults_are_those_of_the_reference_except_text_growth`: `MaxTextGrowth` is 100 by decision, 1000 in the reference.
- A run through `TargetDatabase::execute` checks the account and the columns first, so the live tests no longer run statements as the administrator through it.
- New tests with no old counterpart: `dbsc-web/tests/catalog.rs`, `dbsc-db/tests/walls.rs`, `dbsc-app/tests/review3083.rs`, `dbsc-guard/tests/review3172.rs`, `dbsc-db/tests/below/account_check.rs`, `dbsc-guard/tests/review3083.rs::safe_sql_carries_the_tables_it_reads`, and in `dbsc-core` one test of the refusal text and one of the catalog table in an older store.

## Changed by ADR 0004, step 4

- The engine port is the setting `EnginePort`, not an AI option: `dbsc-core/tests/types.rs::ai_options_out_of_range_say_why` no longer checks it, `dbsc-web/tests/ai.rs::options_are_app_wide_validated_and_reach_the_next_question` no longer sends it, and `dbsc-ai/tests/service.rs::options_stored_by_the_reference_read_back` writes the stored options back without it.
- The app tests (`dbsc-app/tests/end_to_end.rs`, `review3083.rs`) name their stub engine with `EnginePort`.
- New tests with no old counterpart: `dbsc-web/tests/ai.rs::n1_second_account_cannot_change_options_select_or_download` and `::n1_owner_can_still_change_options`, `dbsc-app/tests/review3083.rs::n1_engine_port_in_the_body_is_ignored` and `::n1_port_comes_from_env`, and `dbsc-app/src/lib.rs::the_engine_port_is_11434_unless_set`.

## Changed by ADR 0004, step 5

- Only the first account can register unless `AllowRegistration=true`, so `dbsc-web/tests/common/mod.rs::TestApp::new` allows it (as the reference did) and `TestApp::closed` does not.
- The cookie carries a session number: `dbsc-web/src/secrets.rs::a_cookie_lives_14_days_and_is_renewed_after_half` passes one.
- New tests with no old counterpart: `dbsc-web/tests/limits.rs` (the `m2_` and `n3_` tests), `dbsc-web/src/auth.rs::at_most_1000_emails_are_tracked_and_those_that_wait_are_kept`, and `dbsc-core/tests/store.rs::data_folder_is_0700_and_db_0600` and `::an_older_store_gets_the_session_number`.

## Changed by ADR 0004, step 3

- A table with hidden columns is printed as a sub-query of its visible columns, so these guard tests changed what they expect: `dbsc-guard/tests/review3192.rs` (exact printed text of `things`; its three-part names are refused; the hidden column is refused instead of sized; 77 stars instead of 72 reach the row cap, 13 visible columns) and `review3196.rs::r3196_h2_a_star_over_an_excluded_column_proves_no_number` (the sub-query has no `qty`, so the integer column of the outer table is read and proven).
- New tests with no old counterpart: `dbsc-guard/tests/m3_excluded.rs`, `corpus.rs::an_excluded_column_is_never_read`, `src/reparse.rs::a_cut_table_reads_back_the_same`, `dbsc-web/tests/ask_flow.rs::n2_values_are_left_out_when_sharing_is_off`, `ui_assets.rs::the_schema_screen_says_what_do_not_use_covers`, a unit test of the grouping hint in `dbsc-web/src/ask.rs`, `dbsc-db/tests/live.rs::m3_select_star_omits_the_column` and `server_truth.rs` `j_*`.

## Changed by ADR 0004, step 6

- No old test changed what it expects. Cell values are as before, with the differences listed in `crates/dbsc-db/TESTS.md`.
- New tests with no old counterpart: the `m4_*` tests of `dbsc-db/tests/live.rs`, `server_truth.rs::a2_the_wrapped_text_of_a_run_answers_as_written`, `dbsc-guard/tests/m4_wrapper.rs`, `src/reparse.rs::the_wrapper_keeps_every_written_text_typed`, and a unit test of the cut mark of an array in `dbsc-db/src/format.rs`.

## Changed by Phase 2 step 1

- The model now writes SQL and nothing else (PLAN.md 11.3, step 1), so the prompts are no longer those of the reference. `dbsc-knowledge/tests/prompt_parity.rs` (the 55 recorded prompts of `samples/prompt-parity/d26fabc.json`, string for string, and the reference's repair text) is removed; the recording stays. The rules are pinned by `dbsc-knowledge/tests/prompts.rs::rules_name_the_refused_forms_per_dialect` and `::rules_stay_under_1100_characters`; what of a database error goes to the model is still pinned by `::only_compile_errors_carry_the_database_text`.
- The harness modes `--http-parity` and `--compare-prompts` are no longer gates against `dotnet-final`: they print the differences, say so, and do not fail.
- New tests: `dbsc-ai/tests/reply.rs` (the two reply forms), `dbsc-app/tests/prompt_rules.rs` (every form the dialect rules teach passes the guard, every form they forbid is refused), and the reply, explanation and old-history tests of `dbsc-web/tests/ask_flow.rs`. `a_third_question_from_the_model_becomes_cannot_answer` is gone with the questions back.
- An engine reply at the length limit is returned and marked cut off instead of being an error: `dbsc-ai/tests/engine.rs::a_reply_that_ran_to_the_length_limit_is_returned_and_marked_cut_off`.

## Changed by the sign-in key

- The cookie alone is no longer a sign-in (PLAN.md 12.3, F1). The test clients of `dbsc-web` and `dbsc-app` keep the `key` of the sign-in answer and send it as `X-Dbsc-Key`.
- `dbsc-web/tests/api_access.rs::the_cookie_signs_in_and_logout_ends_it` expects `key` in the sign-in answer, and gives the other installation the key too, so that the cookie is still what is refused. `limits.rs::n3_old_cookie_is_401_after_logout` replays the key with the old cookie for the same reason. `protections.rs` sends the header on its hand-written request. `dbsc-web/src/secrets.rs::a_cookie_lives_14_days_and_is_renewed_after_half` takes the key from `issue`.
- New tests with no old counterpart: the four `adm_n4_*` tests of `dbsc-web/tests/api_access.rs`.

## After the security review of the admin part

- New, in `dbsc-web/tests/security.rs` (no old counterpart): `a1_a_run_started_before_turn_off_runs_nothing`, `a1_a_waiting_question_after_a_new_password_runs_nothing`, `a1_a_waiting_question_after_sign_out_runs_nothing`, `a1_a_slow_body_is_cut_off`, `r1_a_held_json_body_changes_nothing_after_turn_off`, `r1_a_held_upload_is_not_stored_after_sign_out`, `r1_a_held_body_of_an_active_account_still_works`, `a2_an_unknown_email_is_limited_like_a_known_one`, `a4_localhost_is_redirected_and_gets_no_cookie`, `a4_the_api_does_not_answer_to_localhost`, `a5_a_look_alike_letter_is_another_server`, `a7_delete_waits_for_a_statement_that_still_runs`, `a8_no_model_call_for_an_account_that_was_turned_off_while_waiting`, `a10_api_answers_are_not_stored`, `s5_no_answer_carries_a_cors_header`, `s19_no_route_changes_or_deletes_a_line_of_a_deleted_workspace`.
- New in `dbsc-web/tests/ui_assets.rs`: `a10_the_key_goes_when_sign_out_fails_and_on_a_401`, `s4_the_page_never_puts_the_key_into_a_url`. New in `dbsc-web/src/auth.rs`: `a2_the_table_of_unknown_emails_is_bounded_and_never_refuses_a_new_one`.
- Changed: `admin.rs::adm_a_waiting_question_of_a_turned_off_account_runs_nothing` expects 401, was 404. `limits.rs::r3216_l7_an_unknown_email_is_never_tracked_and_is_always_401` is now `r3216_l7_an_unknown_email_is_limited_like_an_account`. `protections.rs::only_localhost_and_the_loopback_address_are_served` is now `only_the_loopback_address_with_the_port_is_served`. The test clients send `Host: 127.0.0.1:5080`.

## Admin part, A2

- New tests with no old counterpart, in `dbsc-web/tests/admin.rs`: `adm_accounts_only_the_owner_reaches_them`, `adm_add_works_while_registration_is_closed`, `adm_the_new_password_signs_in_and_is_shown_once`, `adm_turn_off_ends_sign_ins_and_blocks_new_ones`, `adm_turn_on_keeps_the_workspaces`, `adm_the_owner_cannot_be_turned_off_or_reset`, `adm_reset_ends_old_sign_ins_and_the_old_password`, `adm_a_waiting_question_of_a_turned_off_account_runs_nothing`, `adm_an_old_store_gets_the_disabled_column`, `adm_change_password_needs_the_current_one`, `adm_wrong_current_password_is_limited`, `adm_change_password_ends_other_sign_ins`, `adm_server_info_is_the_owners_and_holds_no_secret`.
- `dbsc-web/tests/api_access.rs::the_cookie_signs_in_and_logout_ends_it`: `GET /auth/me` now also answers `isOwner`.

## Admin part, A3, A7, A5 and the screen

- New tests with no old counterpart, in `dbsc-web/tests/admin.rs`. Delete and deleted workspaces: `adm_delete_removes_every_table_row_of_the_workspace`, `adm_delete_keeps_the_history_lines_and_the_name`, `adm_delete_is_refused_while_a_question_runs`, `adm_delete_of_another_accounts_workspace_is_404`, `adm_deleted_history_shows_own_lines_only`, `adm_deleted_history_of_a_live_workspace_is_empty`, `adm_deleted_history_covers_one_deleted_before_names_were_kept`. Other accounts' servers: `adm_n5_another_account_may_use_a_server_the_owner_uses`, `adm_n5_another_server_is_refused_before_any_connect`, `adm_n5_the_owner_is_not_limited`, `adm_n5_a_saved_connection_is_refused_once_the_owner_no_longer_uses_the_server`.
- New in `dbsc-app/tests/reset_password.rs`: `adm_reset_command_sets_a_password_that_signs_in`, `adm_reset_command_refuses_an_unknown_email`, `adm_run_command_passes_its_arguments_on`.
- A workspace can no longer be deleted while its user's question, run or save goes on (409 `BUSY`). `queue.rs::a_workspace_deleted_while_the_ai_writes_runs_nothing`, `ask_flow.rs::a_late_answer_is_not_stored_in_another_workspace` and `examples.rs::a_late_save_is_not_stored` now remove it in the store (`common::vanish`) and expect the same as before.
- Another account reaches only the first account's servers, so `admin.rs::adm_turn_on_keeps_the_workspaces` and `ask_flow.rs::a_late_answer_is_not_stored_in_another_workspace` now give the first account that connection.
- `dbsc-core/tests/store.rs` lists the new table `deleted_workspaces`.

Screen tests (`dbsc-web/tests/ui_assets.rs`, no old counterpart):

- adm_the_admin_page_has_its_sections: the Admin page has its sections; another account's page has no People or Server section; a password is not stored in the browser.
- adm_the_delete_box_says_what_goes_and_what_stays: the delete box lists what goes and what stays, and its button stays off until the typed name matches.
- notes3292_run_this_sql_has_a_cancel: Run this SQL has the Cancel of a question: the call is dropped, the screen says Cancelled. and Cancel stays above the question box.
- notes3292_the_usual_line_hides_once_the_time_is_passed: The usual time line hides once the counted seconds pass it.
- notes3292_focus_goes_to_the_question_box_after_cancel: After Cancel of a question or of Run this SQL the keyboard is on the question box.
- e2e3387_the_server_section_fits_a_narrow_window: In a narrow window each value of the Server section stands under its label and the data folder path wraps.
- e2e3387_a_stopped_app_gets_a_plain_message: A call that gets no answer says the app is not running; a cancelled call is unchanged.
- e2e3387_a_person_stays_beside_their_button_in_a_narrow_window: In a narrow window each person is one block, so the email is beside Turn off.
- e2e3387_a_saved_answer_has_one_badge_and_no_assumed_heading: A saved answer that ran has the one badge Saved answer and no Assumed heading.

Run place and log (PLAN.md 11.9, B4; no old counterpart):

- `dbsc-web/tests/run_place.rs`: `b4_k5_a_user_whose_statement_still_runs_is_busy`, `b4_k7_an_old_running_line_is_ended_at_start`.
- `dbsc-db/src/sqlserver.rs`: `b4_k6_an_unconfirmed_stop_holds_the_place_longer` (time calculation only, no server).

Note 3292 (no old counterpart): `dbsc-ai/tests/engine.rs`: `notes3292_no_light_advice_when_light_is_chosen_time_limit`, `notes3292_no_light_advice_when_light_is_chosen_memory`.

T1 (ADR 0002, no old counterpart): 23 tests of the two cloud clients in `dbsc-ai/src/outbound.rs`, `dbsc-ai/src/cloud.rs` and `dbsc-ai/tests/cloud.rs`; names in `crates/dbsc-ai/TESTS.md`.

No old counterpart: 3 ignored tests in `dbsc-db/tests/throwaway_cancel.rs`, for the cancel and the time limit of a long statement on a throw-away PostgreSQL; names in `crates/dbsc-db/TESTS.md`.

T2 (ADR 0002, no old counterpart): the cloud part of the server.

- New: `dbsc-web/tests/cloud.rs` (rules 6 to 17 and 18 to 23, the daily limit; 46 tests and the ignored `serve_a_fake_cloud_for_screen_checks`), `only_a_stored_false_lets_a_workspace_out` in `dbsc-web/src/cloud.rs`, `the_cloud_daily_limit_is_100_unless_set` in `dbsc-app/src/lib.rs`.
- Changed because ADR 0002 changes the behaviour: `api_access.rs::settings_are_validated_and_saved` and `a_data_folder_from_before_local_models_still_opens` (two new settings), `ai.rs::a_fresh_data_folder_shows_both_models_with_their_state` (`cloud` in `GET /ai`), `dbsc-core/tests/store.rs` (table `cloud_calls`).
- Only the new fields of `Parts`: `common/mod.rs` (also the fake cloud engine), `protections.rs`, `run_place.rs`, `dbsc-app/tests/saved_queries.rs`.
