# dbsc-web: where each reference test went

Reference: tag `dotnet-final`, `tests/DbSchemaChat.Tests/`. Run: `cargo test -p dbsc-web --offline --locked`.
At commit `7688c7d` all web tests passed in the full integration run (no database, no model). In the integration run at `936a1ab` with both sample servers up: 254 passed, 31 of them in `ui_assets.rs`.
Every test runs the real router with a fake database, engine and computer (`tests/common/mod.rs`, from `TestApp.cs`).
"API" = the HTTP-level harness covers it; the Rust test is named.

## ApiAccessTests.cs (tests/api_access.rs)

| Old test | Rust test or reason |
|---|---|
| Serves_the_page_and_health | serves_the_page_and_health |
| Api_needs_sign_in_and_the_csrf_header | api_needs_sign_in_and_the_csrf_header |
| Register_rejects_short_password_bad_email_and_duplicate | register_rejects_short_password_bad_email_and_duplicate |
| Second_user_gets_404_on_first_users_workspace | second_user_gets_404_on_first_users_workspace |
| Writable_account_is_refused_and_nothing_is_saved | writable_account_is_refused_and_nothing_is_saved |
| Unreachable_database_is_a_readable_502 | unreachable_database_is_a_readable_502 |
| Password_never_comes_back_or_sits_in_clear_in_the_store | password_never_comes_back_or_sits_in_clear_in_the_store |
| The_provider_endpoints_are_gone | the_provider_endpoints_are_gone |
| Introspect_fills_knowledge_keeps_user_edits_and_refuses_stale_saves | introspect_fills_knowledge_keeps_user_edits_and_refuses_stale_saves |
| Settings_are_validated_and_saved | settings_are_validated_and_saved |
| A_data_folder_from_before_local_models_still_opens | a_data_folder_from_before_local_models_still_opens |

## AskFlowTests.cs (tests/ask_flow.rs)

| Old test | Rust test or reason |
|---|---|
| Sql_is_shown_but_blocked_without_a_guard_and_audited | sql_is_shown_but_blocked_without_a_guard_and_audited |
| Edited_sql_is_checked_again_and_blocked | edited_sql_is_checked_again_and_blocked |
| Runs_only_what_the_guard_allows | runs_only_what_the_guard_allows |
| Asks_back_then_uses_the_answer_and_stops_asking_after_two_rounds | dropped: the model is no longer asked for a question back; the_model_cannot_ask_back |
| Follow_up_carries_the_previous_sql | follow_up_carries_the_last_turn_that_has_sql |
| Bad_reply_is_retried_once_and_a_model_error_is_readable | an_unreadable_reply_is_retried_once_with_another_line, a_model_error_is_readable |
| Another_users_conversation_and_message_are_not_reachable | another_users_conversation_and_message_are_not_reachable |
| A_database_error_is_repaired_and_only_the_redacted_error_goes_back | a_database_error_is_repaired_and_only_the_redacted_error_goes_back |
| With_sharing_on_the_error_text_is_still_withheld_and_repairs_stop_at_two | with_sharing_on_the_error_text_is_still_withheld_and_repairs_stop_at_two |
| The_guard_gets_the_columns_and_the_name_rule_read_at_connect | the_guard_gets_the_columns_and_the_name_rule_read_at_connect |
| A_timeout_is_not_retried | a_timeout_is_not_retried |
| Result_rows_never_reach_the_model | result_rows_never_reach_the_model |
| Upload_reaches_the_knowledge_and_the_prompt | upload_reaches_the_knowledge_and_the_prompt |
| A_fixable_guard_rejection_gets_another_attempt_and_both_are_audited | a_fixable_guard_rejection_gets_another_attempt_and_both_are_audited |
| A_final_guard_rejection_is_not_retried | a_final_guard_rejection_is_not_retried |
| The_number_of_repairs_is_a_setting | the_number_of_repairs_is_a_setting |
| The_model_is_not_asked_to_add_the_row_cap | the_model_is_not_asked_to_add_the_row_cap |
| Each_answer_says_what_was_sent_and_how_long_it_took | each_answer_says_what_was_sent_and_how_long_it_took |
| Cancel_stops_the_model_and_frees_the_user | a_client_that_goes_away_stops_the_model_and_frees_the_user (tests/protections.rs, real socket) |
| An_older_store_gets_the_new_column | an_older_store_gets_the_new_column |
| Large_schema_keeps_the_tables_the_question_is_about_and_their_neighbours | ported in `dbsc-knowledge` (tests/prompts.rs): a_large_schema_is_narrowed_to_the_question_and_its_joins, excluded_tables_columns_and_joins_to_them_are_left_out |

## UiAssetTests.cs (tests/ui_assets.rs, over the files built into the binary)

| Old test | Rust test |
|---|---|
| Loads_nothing_from_the_internet | loads_nothing_from_the_internet |
| Page_has_no_inline_script_or_style_so_the_csp_holds | page_has_no_inline_script_or_style_so_the_csp_holds |
| Database_and_model_text_is_never_parsed_as_html | database_and_model_text_is_never_parsed_as_html |
| Theme_follows_the_system_and_can_be_overridden | theme_follows_the_system_and_can_be_overridden |
| Keyboard_focus_stays_visible_and_motion_can_be_reduced | keyboard_focus_stays_visible_and_motion_can_be_reduced |
| No_screen_has_a_provider_address_or_key_field | no_screen_has_a_provider_address_or_key_field |

## SecretBoxTests.cs (src/secrets.rs)

| Old test | Rust test |
|---|---|
| Round_trips_and_hides_the_value | round_trips_and_hides_the_value |
| Uses_a_new_nonce_every_time | uses_a_new_nonce_every_time |
| Wrong_key_or_changed_bytes_fail | wrong_key_or_changed_bytes_fail |
| Refuses_a_missing_or_short_key | refuses_a_missing_or_short_key, an_unusable_master_key_stops_the_start (tests/protections.rs) |

## AiTests.cs, the HTTP parts (tests/ai.rs; the states themselves are tested in `dbsc-ai`)

| Old test | Rust test or reason |
|---|---|
| A_fresh_data_folder_shows_both_models_with_their_state | a_fresh_data_folder_shows_both_models_with_their_state |
| Ai_needs_sign_in | ai_needs_sign_in |
| A_stopped_engine_says_not_running_and_nothing_starts | a_stopped_engine_says_not_running_and_nothing_starts |
| With_nothing_ready_a_question_asks_for_ai_setup | with_nothing_ready_a_question_asks_for_ai_setup |
| A_4_GB_computer_blocks_both_and_a_6_GB_computer_blocks_Standard | a_computer_with_too_little_memory_refuses_the_model |
| Too_little_disk_blocks_the_download_with_the_number_needed | too_little_disk_blocks_the_download |
| The_selected_model_is_used_by_the_next_question_and_is_prewarmed | the_selected_model_is_used_by_the_next_question_and_is_prewarmed |
| A_selected_model_that_went_away_is_not_silently_replaced | a_selected_model_that_went_away_is_not_silently_replaced |
| Only_catalog_ids_can_be_selected_or_downloaded | only_catalog_ids_can_be_selected_or_downloaded |
| Download_shows_progress_then_verifying_then_ready_and_goes_on_without_the_browser | download_is_accepted_goes_on_alone_and_can_be_stopped |
| A_stopped_download_goes_back_to_not_installed_and_a_failed_one_says_why | download_is_accepted_goes_on_alone_and_can_be_stopped (stop); the failed reason is `dbsc-ai`'s |
| A_different_digest_is_usable_and_noted | ported in `dbsc-ai` (tests/service.rs): a_different_digest_is_usable_and_noted; no HTTP test |
| Options_are_app_wide_validated_and_reach_the_next_question | options_are_app_wide_validated_and_reach_the_next_question |

## New here (no old test)

api_access.rs: the_cookie_signs_in_and_logout_ends_it, workspaces_are_named_listed_and_deleted,
connection_input_is_checked_and_trimmed, and (the sign-in key) adm_n4_the_cookie_alone_is_not_signed_in,
adm_n4_a_wrong_key_is_401, adm_n4_the_key_of_one_sign_in_does_not_open_another, adm_n4_a_renewed_cookie_keeps_its_key.
ask_flow.rs: the_model_cannot_ask_back,
only_the_first_1000_characters_of_the_earlier_sql_are_sent, the_reply_form_of_the_profile_is_what_the_engine_gets,
a_cannot_reply_is_cannot_answer, the_app_writes_what_was_read_and_assumes_nothing,
a_cut_reply_with_a_closed_block_is_used, a_cut_reply_is_saved_and_not_retried, messages_stored_in_the_old_reply_form_still_open.
The fake engine writes each queued answer in the form of the model's reply profile, so the file holds for both. ask_flow.rs also:
a_question_and_its_database_are_checked_first, an_upload_is_checked_before_it_is_read,
token_counts_are_null_where_the_engine_reports_none, the_prompt_follows_the_chosen_models_value,
nothing_matching_is_asked_back_with_the_engine_off. protections.rs: Host check, security headers, front-end files,
CSRF header, body limit, `.env`, a disconnect during a running query. secrets.rs: password hash of the reference form
(vector made with Python `hashlib`), cookie life and renewal.

catalog.rs (ADR 0004): h1_added_columns_in_knowledge_are_ignored, the_document_can_only_narrow_the_catalog,
m3_put_knowledge_drops_unknown_tables_and_columns, m3_upload_adds_none,
a_saved_connection_without_a_schema_read_says_so,
catalog_is_deleted_when_the_connection_changes, no_catalog_means_read_the_schema_again,
m1_account_is_checked_before_every_run, an_account_with_row_functions_is_refused_and_told_what_to_revoke. The fake
database checks the account in `execute` as the real ones do, so these show the HTTP side only; `dbsc-db/tests/walls.rs`
shows the checks themselves.

## ADR 0004, N1 (tests/ai.rs; no reference counterpart)

`n1_second_account_cannot_change_options_select_or_download`, `n1_owner_can_still_change_options`. The two tests of the engine port need the real engine client: `dbsc-app/tests/review3083.rs`.


## Limits and sessions (tests/limits.rs, ADR 0004, M2 and N3; no old counterpart)

`cargo test -p dbsc-web --offline --locked --test limits`. The sign-in limit is tested with the app's clock moved ahead (`TestApp::ahead`), not by waiting. Registration is allowed in `TestApp::new`, closed in `TestApp::closed`.

Combined re-check: `r3204_l3_*` (in `src/auth.rs`: a full table drops no failed email) and `r3204_l4_*` (a stalled upload blocks its own user only, four uploads in the app, a body is given up after 60 seconds on the app's clock). They replace `m2_second_upload_is_busy`.

Re-check A5: `r3216_l7_*` (an unknown email is limited like an account since a later change, 1,010 of them take no room from the accounts, every way of writing an account shares its count) and `r3216_l8_*` (one upload place is kept for the first account). `r3216_l7_*` replace `m2_unknown_email_is_counted_the_same` and the `limits.rs` form of the full-table test.

## Screen test (no old counterpart)

`uploads.rs`: D3, D4, D8 (the refusals of an upload). `ui_assets.rs`: D1, D3, D5, D6, D7 as checks on the text of `app.js`; the behaviour itself was checked in a browser.

## Screen regression (no old counterpart)

`catalog.rs`: N1 (the message and `schemaRead`). `ui_assets.rs`: N1, N2 and the sign-in tab title as checks on the text of `app.js`; the behaviour itself was checked in a browser.

ask_flow.rs (PLAN.md 11.3, step 4, task 2), with the fake guard: the_answer_names_the_view_and_shows_its_notes,
a_blocked_query_over_a_view_claims_nothing, view_sql_never_reaches_the_model, a_follow_up_sends_the_models_own_sql.

Step 4, 4c: no built-in model is sent views, so the view tests of ask_flow.rs and views.rs run with `Parts.offer_views` true (`TestApp::with_views`; the app passes `false`). ask_flow.rs: a_model_without_send_views_is_offered_none. views_off.rs: a_stored_view_leaves_every_sample_prompt_unchanged (every sample question, every built-in model, so both `sendTables` values are in use; no database).

## Admin part (tests/admin.rs, PLAN.md 12.3; no old counterpart)

Accounts (F2): adm_accounts_only_the_owner_reaches_them, adm_add_works_while_registration_is_closed,
adm_the_new_password_signs_in_and_is_shown_once, adm_turn_off_ends_sign_ins_and_blocks_new_ones,
adm_turn_on_keeps_the_workspaces, adm_the_owner_cannot_be_turned_off_or_reset,
adm_reset_ends_old_sign_ins_and_the_old_password, adm_a_waiting_question_of_a_turned_off_account_runs_nothing,
adm_an_old_store_gets_the_disabled_column. My password (F3): adm_change_password_needs_the_current_one,
adm_wrong_current_password_is_limited, adm_change_password_ends_other_sign_ins. Server settings (F6):
adm_server_info_is_the_owners_and_holds_no_secret.

## Delete, other servers, password command (PLAN.md 12.3; no old counterpart)

Delete and deleted workspaces (F4, F5; tests/admin.rs): adm_delete_removes_every_table_row_of_the_workspace, adm_delete_keeps_the_history_lines_and_the_name, adm_delete_is_refused_while_a_question_runs, adm_delete_of_another_accounts_workspace_is_404, adm_deleted_history_shows_own_lines_only, adm_deleted_history_of_a_live_workspace_is_empty, adm_deleted_history_covers_one_deleted_before_names_were_kept. Other accounts' servers (F7; tests/admin.rs): adm_n5_another_account_may_use_a_server_the_owner_uses, adm_n5_another_server_is_refused_before_any_connect, adm_n5_the_owner_is_not_limited, adm_n5_a_saved_connection_is_refused_once_the_owner_no_longer_uses_the_server. Password command (F3; dbsc-app/tests/reset_password.rs): adm_reset_command_sets_a_password_that_signs_in, adm_reset_command_refuses_an_unknown_email, adm_run_command_passes_its_arguments_on.

Screen (tests/ui_assets.rs):

- adm_the_admin_page_has_its_sections: the Admin page has its sections; another account's page has no People or Server section; a password is not stored in the browser.
- adm_the_delete_box_says_what_goes_and_what_stays: the delete box lists what goes and what stays, and its button stays off until the typed name matches.
- notes3292_run_this_sql_has_a_cancel: Run this SQL has the Cancel of a question: the call is dropped, the screen says Cancelled. and Cancel stays above the question box.
- notes3292_the_usual_line_hides_once_the_time_is_passed: The usual time line hides once the counted seconds pass it.
- notes3292_focus_goes_to_the_question_box_after_cancel: After Cancel of a question or of Run this SQL the keyboard is on the question box.
- e2e3387_the_server_section_fits_a_narrow_window: In a narrow window each value of the Server section stands under its label and the data folder path wraps.
- e2e3387_a_stopped_app_gets_a_plain_message: A call that gets no answer says the app is not running; a cancelled call is unchanged.
- e2e3387_a_person_stays_beside_their_button_in_a_narrow_window: In a narrow window each person is one block, so the email is beside Turn off.
- e2e3387_a_saved_answer_has_one_badge_and_no_assumed_heading: A saved answer that ran has the one badge Saved answer and no Assumed heading.

Run place and log (PLAN.md 11.9, B4; tests/run_place.rs): b4_k5_a_user_whose_statement_still_runs_is_busy, b4_k7_an_old_running_line_is_ended_at_start.

## After the security review of the admin part (tests/security.rs; no old counterpart)

A sign-in that ends (A-1, A-8): a1_a_run_started_before_turn_off_runs_nothing (run, save this answer, save view),
a1_a_waiting_question_after_a_new_password_runs_nothing, a1_a_waiting_question_after_sign_out_runs_nothing,
a1_a_slow_body_is_cut_off, a8_no_model_call_for_an_account_that_was_turned_off_while_waiting.
A body held back until the sign-in has ended (R-1): r1_a_held_json_body_changes_nothing_after_turn_off
(PUT connection), r1_a_held_upload_is_not_stored_after_sign_out, r1_a_held_body_of_an_active_account_still_works.
a2_an_unknown_email_is_limited_like_a_known_one (and in src/auth.rs
a2_the_table_of_unknown_emails_is_bounded_and_never_refuses_a_new_one). a4_localhost_is_redirected_and_gets_no_cookie,
a4_the_api_does_not_answer_to_localhost. a5_a_look_alike_letter_is_another_server.
a7_delete_waits_for_a_statement_that_still_runs. a10_api_answers_are_not_stored; in tests/ui_assets.rs
a10_the_key_goes_when_sign_out_fails_and_on_a_401. Rules that had no test: s5_no_answer_carries_a_cors_header,
s19_no_route_changes_or_deletes_a_line_of_a_deleted_workspace; in tests/ui_assets.rs
s4_the_page_never_puts_the_key_into_a_url. The account log lines (A-9) have no test: read in src/admin.rs, src/auth.rs
and dbsc-app/src/lib.rs.

## Cloud models on the server (T2, ADR 0002; no old counterpart)

`tests/cloud.rs`: rules 6 to 17 and 18 to 23 and the daily limit, with a fake cloud engine or the real client pointed at a listener on this computer; the names are in the file, by rule. `serve_a_fake_cloud_for_screen_checks` is ignored: it serves the app for screen checks. `src/cloud.rs`: `only_a_stored_false_lets_a_workspace_out`.
