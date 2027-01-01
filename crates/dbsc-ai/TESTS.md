# dbsc-ai: where each reference test went

Reference: tag `dotnet-final`, `tests/DbSchemaChat.Tests/`. Run: `cargo test -p dbsc-ai --offline --locked`. At commit `7688c7d`: 56 tests, all passed (no engine is needed). In the integration run at `936a1ab` with both sample servers up: 58 passed.
"web lane" = the HTTP part of the test (route, status code, error code, sign-in, ask flow) belongs to `dbsc-web`.

## EngineTests.cs

| Old test | Rust test (file) or reason |
|---|---|
| Generate_sends_the_runtime_options_streams_and_reports_usage | generate_sends_the_reference_body_streams_and_reports_usage (engine.rs) |
| Processor_choices_are_left_to_the_engine_unless_set | processor_choices_are_left_to_the_engine_unless_set (engine.rs); default address: the_address_is_this_computer_and_ollamas_port_unless_set (src/ollama.rs) |
| A_prompt_that_cannot_fit_is_not_sent_and_says_so | a_prompt_that_cannot_fit_is_not_sent_and_says_so (engine.rs) |
| Engine_problems_are_plain_and_never_repeat_the_body | engine_problems_are_plain_and_never_repeat_the_body (engine.rs) |
| An_engine_that_is_not_there_says_so | an_engine_that_is_not_there_says_so (engine.rs) |
| The_model_time_limit_is_a_setting_and_cancel_stops_the_request | the_model_time_limit_covers_the_whole_streamed_reply, cancel_stops_the_request (engine.rs) |
| Status_and_installed_list_are_read_only_calls | status_and_installed_list_are_read_only_calls (engine.rs) |
| Load_unloads_another_catalog_model_first_and_leaves_other_apps_models_alone | load_unloads_another_catalog_model_first_and_leaves_other_apps_models_alone (engine.rs) |
| Download_pulls_the_catalog_tag_and_reports_progress_over_all_layers | download_pulls_the_catalog_tag_and_reports_progress_over_all_layers (engine.rs) |
| A_failed_download_has_a_plain_reason | a_failed_download_has_a_plain_reason (engine.rs) |
| The_engine_client_refuses_any_host_but_loopback | any_host_but_loopback_is_refused (src/outbound.rs) |
| The_engine_client_reaches_loopback | loopback_addresses_are_allowed (src/outbound.rs); every engine.rs test reaches loopback |
| The_download_client_is_https_to_listed_hosts_only | dropped: the model file download client is not ported (ADR 0003 section 4); returns with step S1 |
| The_app_has_no_other_outbound_http_client | the_app_has_no_other_outbound_http_client (src/outbound.rs): scans every crate's `src` for `reqwest::` |
| The_built_in_list_is_the_two_approved_models_with_pinned_digests | the_built_in_list_is_the_two_approved_models_with_pinned_digests (model_list.rs) |

model_list.rs also (PLAN.md 11.3, step 2b): the_built_in_models_name_how_tables_are_sent, an_absent_send_tables_is_wide.

PLAN.md 11.8, "Memory": model_list.rs: the_model_list_states_the_measured_memory; service.rs:
the_machine_line_warns_below_16_gb.

Step 4, 4c: no_built_in_model_sends_views, an_absent_send_views_is_false.

## AiTests.cs (behaviour here through `AiService`; endpoints: web lane)

| Old test | Rust test (service.rs) | Left for the web lane |
|---|---|---|
| A_fresh_data_folder_shows_both_models_with_their_state | a_fresh_data_folder_shows_both_models_with_their_state | GET /api/ai |
| Ai_needs_sign_in | none: web lane | whole test |
| A_stopped_engine_says_not_running_and_nothing_starts | a_stopped_engine_says_not_running_and_nothing_starts, an_engine_that_cannot_list_its_models_counts_as_not_running | 502 ENGINE_NOT_RUNNING on download, load, ask |
| With_nothing_ready_a_question_asks_for_ai_setup | with_nothing_ready_a_question_asks_for_ai_setup | 422 NO_MODEL from ask |
| A_4_GB_computer_blocks_both_and_a_6_GB_computer_blocks_Standard | a_6_gb_computer_blocks_both (PLAN.md 11.8: Light needs 8 GB, Standard 12 GB) | MODEL_NOT_READY, 422, NO_MODEL |
| Too_little_disk_blocks_the_download_with_the_number_needed | too_little_disk_blocks_the_download_with_the_number_needed | 422 on download |
| The_selected_model_is_used_by_the_next_question_and_is_prewarmed | the_selected_model_is_used_by_the_next_question_and_is_prewarmed, a_model_that_is_loading_is_not_loaded_twice | 204, the two questions |
| A_selected_model_that_went_away_is_not_silently_replaced | a_selected_model_that_went_away_is_not_silently_replaced | NO_MODEL from ask |
| Only_catalog_ids_can_be_selected_or_downloaded | only_catalog_ids_can_be_selected_or_downloaded | 422 codes, URL escaping of the id |
| Download_shows_progress_then_verifying_then_ready_and_goes_on_without_the_browser | download_shows_progress_then_verifying_then_ready_and_goes_on_without_the_caller | 202 |
| A_stopped_download_goes_back_to_not_installed_and_a_failed_one_says_why | a_stopped_download_goes_back_to_not_installed_and_a_failed_one_says_why | DELETE 204 |
| A_different_digest_is_usable_and_noted | a_different_digest_is_usable_and_noted | none |
| Options_are_app_wide_validated_and_reach_the_next_question | options_and_the_chosen_model_are_app_wide_and_survive_a_restart, options_stored_by_the_reference_read_back | GET/PUT /api/ai/options, 400 on bad values (`AiOptions::problem`, dbsc-core), options reaching ask |

## New here (no old test)

engine.rs: the_context_estimate_allows_exactly_what_fits, an_answer_longer_than_the_output_limit_is_cut_off,
a_line_without_end_is_not_collected_for_ever, a_silent_download_fails_after_the_model_time_limit_and_a_stopped_one_lets_go,
a_redirect_is_not_followed, no_proxy_is_used. service.rs: a_download_that_breaks_inside_the_app_does_not_hang_as_downloading,
this_computer_is_read. reply.rs: 3 tests for `parse_reply` (the reference covered it only through the ask flow).
reply.rs: sql_block_takes_the_first_fenced_block, sql_block_accepts_a_bare_select, cannot_line_is_cannot_answer,
a_cut_reply_counts_only_a_closed_block, json_reply_has_two_fields; engine.rs:
a_reply_that_ran_to_the_length_limit_is_returned_and_marked_cut_off (the length limit is no longer an engine error).

## ADR 0004, N1

The engine port is given to `OllamaEngine::new` (from the setting `EnginePort`) and is no longer part of `AiOptions`; the stored options are written back without it.


Note 3292: engine.rs: notes3292_no_light_advice_when_light_is_chosen_time_limit, notes3292_no_light_advice_when_light_is_chosen_memory.

## T1: the cloud clients (ADR 0002, rules 1 to 5 and the client half of 17)

No old counterpart. No test leaves this computer; the keys are fakes. 23 new tests; `cargo test -p dbsc-ai` ran 81, all passed.

src/outbound.rs: cloud_urls_are_the_two_fixed_hosts, the_key_is_only_in_the_header, a_key_that_cannot_be_a_key_builds_no_request,
the_cloud_client_refuses_plain_http, the_cloud_client_follows_no_redirect, a_dns_override_can_only_point_at_this_computer.

src/cloud.rs: the_openrouter_request_is_the_adrs, the_ollama_cloud_request_is_the_adrs, a_request_over_the_size_limit_is_not_built,
an_openrouter_reply_is_read_with_its_usage_and_cost, an_ollama_cloud_reply_is_read_with_its_usage,
a_reply_that_is_not_as_expected_is_a_plain_error, an_error_code_inside_a_200_reply_is_read,
every_provider_status_has_its_sentence, retry_after_is_shown_only_as_a_number, a_provider_body_is_never_shown,
a_reply_over_the_size_limits_is_an_error, the_time_limit_has_its_sentence.

tests/cloud.rs: the_cloud_client_speaks_tls_to_the_named_host, a_bad_certificate_is_not_accepted,
a_key_that_cannot_be_a_key_is_not_sent, the_built_in_cloud_list_offers_nothing_yet,
a_cloud_list_line_is_the_adrs_form_and_takes_no_host.

Not tested here: a successful exchange over https (no trusted certificate can be made on this computer for these names);
the reply readers are tested on their own. Task T5 is the first real call.
