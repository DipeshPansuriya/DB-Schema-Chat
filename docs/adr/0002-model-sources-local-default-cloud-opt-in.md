# ADR 0002: Model sources. Local by default, OpenRouter and Ollama Cloud as opt-in

Status: **T0 to T4 built, reviewed, fixed, read again and checked on screen against a fake cloud; the local path measured unchanged** (2026-12-31). **T5 (measure) and T6 (offer) were parked on 2027-01-01 by decision**, so no cloud model is offered and the cloud cannot be turned on in this version: the app ships local-only. It resumes when the owner adds `OPENROUTER_API_KEY` (capped; USD 10 recommended) and, if wanted, `OLLAMA_API_KEY` to this project's `.env`: then T5, then T6. [Section 12](#12-as-built-the-review-and-what-is-still-open) has the commits, what changed against the design, the accepted limits and what is still open. No request has left this computer; a real https exchange is UNVERIFIED until T5. Decision, 2026-12-31: build **after the admin part** (section 9, Q1 option 1); no TLS crate is downloaded before that. Later the same day he answered Q2 to Q6 (section 9): the crates may be downloaded, the two sample databases may be sent, a workspace switch is added. At 13:53 he decided that **both providers, OpenRouter and Ollama Cloud, are built and offered**, with the local model as the default (section 9). **Still needed from him:** before T5 a new, capped OpenRouter key in this project's `.env`; before Ollama Cloud can be measured, a key for it or his word (section 9). Date: 2026-12-31. The workspace switch of Q6 is designed in [section 11](#11-the-workspace-switch-answer-this-database-on-this-computer-only).
Replaces "no cloud model anywhere" (PLAN.md 9, D11) for this one opt-in. ADR [0001](0001-local-ai-engine.md), [0003](0003-backend-in-rust.md) and [0004](0004-security-fix-round.md) still hold.

## 1. Context and decision

- Owner, 2026-12-30: "every thing use local model only", then "give option also use open router nd ollama cloude one".
- The two small local models each get about 10 of 34 simple questions right and 0 of 36 complex ones (PLAN.md 11.4, step 7). A stronger model may do better. **That is not measured.**
- **The small local model stays the default and the main target.** A cloud model is a choice.
- It is off until the first account turns it on, for the whole installation. An update never turns it on.
- On: a free question of a workspace **whose owner has allowed it** goes to one cloud model; every other workspace stays on this computer (section 11). Saved questions still run with no model. The app never switches source by itself.
- Two fixed hosts, a built-in list of measured models, a daily call limit.
- Sample values are **not** sent to a cloud model unless a workspace's owner allows it, separately from today's switch.

```mermaid
flowchart TD
  Q[question] --> S{saved question?}
  S -- yes --> G[guard] --> R[run]
  S -- no --> N[narrow the schema, in code] --> C{cloud on, and allowed for this workspace?}
  C -- "no (default)" --> L[Ollama on 127.0.0.1] --> G
  C -- yes --> K[check switch and limit, write the call line] --> H[one of two fixed https hosts] --> G
```

### What the user is told when turning it on (word for word)

`{Provider}` is `OpenRouter` or `Ollama Cloud`. `{model}` is the model's shown name.

> **Turn on a cloud model?**
> Workspaces that allow it will be answered by {model} at {Provider}, over the internet, not on this computer. Every workspace stays on this computer until its owner allows the cloud for it in Settings.
> With each question the app sends: the names and types of the tables and columns it picks, how they join, their meanings, the description and glossary, your question, and in a follow-up the earlier question and its SQL.
> Lists of column values are not sent. The owner of a workspace can allow them in its Settings.
> The app never sends result rows, the database address or login, or the SQL of a view. Descriptions, meanings and questions are sent as written, so a name or number typed into them is sent too.
> What was sent cannot be taken back. {Provider} charges your account for each question, and its terms decide what it keeps.
> Saved questions are still answered here, with nothing sent.

Buttons: **Keep on this computer** (default, has the focus) and **Turn on**.

The workspace box "Also send sample values to the cloud model" asks on ticking:

> Sample values from this database, such as names of statuses, places or products, will be sent to {Provider} with your questions. This cannot be taken back.

## 2. What leaves the computer with a cloud model

| Field | Sent? | Note |
|---|---|---|
| Fixed rules (`prompts::rules`), SQL dialect and its rules | yes | app text |
| Schema and table names, column names, types, primary key marks | yes, of the tables picked for the question | the narrowing of PLAN.md 11.3 step 2 |
| Joins between sent columns, their kind, the "guessed" mark | yes | |
| Table meanings and usage, column meanings | yes | free text from uploads, database comments and the screen |
| Description and glossary | yes, whole or cut to the question | **may hold values, business rules, people's names, or name a "Do not use" column** |
| Value lists of columns | **only if** "Share data values with the AI" **and** "Also send sample values to the cloud model" are both on | the second is per workspace, off by default, off when absent |
| The question; after the app's own "What is this about?", the first question and the choice | yes | as typed |
| Today's date | only when the question needs it | |
| Earlier question and "Earlier SQL" (at most 1,000 characters) | only from a turn **that the same provider answered** | so nothing asked or written locally, and no saved or hand-made SQL, leaves later |
| A repair (only when repair attempts are above 0; default 0): error text | error code plus the database's compile-time message (names and parts of the query), or "withheld" (`error_for_model`) | also the guard's refusal reason, the failed SQL the model wrote, and the list of sent tables and columns |
| Names, meanings, notes and columns of confirmed views | only for a model with `sendViews` | none has it at the start |
| **Result rows** | **never** | |
| **Database host, port, name, user, password** | **never** | |
| **A view's SQL** | **never** | follow-ups use the model's own SQL (`modelSql`) |
| Names of excluded tables and columns as schema | never | but see description and glossary above |
| Also, by nature of the connection | the computer's internet address and the API key | no user name, email, workspace name, `Referer`, title header or `User-Agent` is added |

OpenRouter passes the request on to the company that runs the model, so two companies see it.

### "Nothing leaves this computer" on every screen

The words depend on three states, for the workspace on screen: **Local** (cloud off, or this workspace kept on this computer), **Cloud** (on and allowed, values not sent), **Cloud with values** (on, allowed, and values allowed). AI setup and screens without a workspace speak of the whole installation: Local (cloud off) or Cloud. Section 11 adds the words for a workspace kept here while the cloud is on.

| Place (`web/app.js`) | Local | Cloud | Cloud with values |
|---|---|---|---|
| New line in the side bar, on every signed-in screen | none | Cloud AI is on: {Provider}. Questions and schema details leave this computer. | Cloud AI is on: {Provider}. Questions, schema details and sample values leave this computer. |
| AI setup, under the title | The AI runs on this computer. This app sends your data to no other computer. Ollama, the program that runs the AI, makes its own internet connections. | The AI is {model} at {Provider}. Your questions and details of your schema are sent over the internet. Result rows are not sent. | The AI is {model} at {Provider}. Your questions, details of your schema and sample values are sent over the internet. Result rows are not sent. |
| Upload, note | What you upload is read by the AI on this computer, together with your questions. From SQL (DDL) files only foreign keys and comments are taken; nothing in them is run. | With each question {Provider} is sent what your uploads say about the tables it needs: names, meanings, description and glossary. From SQL (DDL) files only foreign keys and comments are taken; nothing in them is run. | With each question {Provider} is sent what your uploads say about the tables it needs: names, meanings, description, glossary and value lists. From SQL (DDL) files only foreign keys and comments are taken; nothing in them is run. |
| Settings, under the title | The AI, and how far a query may go. | same | same |
| Settings, AI card | Runs on this computer. Choosing a model applies at once, from the next question. | Answers come from {model} at {Provider}. The models below are not used while the cloud is on. | same as Cloud |
| Settings, hint of "Share data values with the AI" | Sample values. They only reach the AI on this computer. Default: on. | Sample values. They are not sent to {Provider} unless you also tick the box below. Default: on. | Sample values. They are sent to {Provider} with your questions. Default: on. |
| Ask, line under the box | {name} AI, on this computer | {model} at {Provider}. Your question leaves this computer. | {model} at {Provider}. Your question and sample values leave this computer. |

- Under an answer the words follow **the model that wrote it**, not today's state: local "Written by a small AI on this computer. Check the SQL and the numbers before using them."; cloud "Written by {model} at {Provider}. Check the SQL and the numbers before using them."
- While waiting on a cloud model the line is "Usually about {n} s." (no "on this computer"). The "start Ollama" hint shows only in the Local state.
- Unchanged: "Result rows are never sent to the model" (sign-in).

### README

In "Run", keep the sentences about Ollama, the two models and the sample uploads, and replace "The AI runs on this computer." and "and nowhere else" with this, put first (as designed; the README as it is now also says that no cloud model is offered yet and names the limits of section 12):

> **Where your data goes.**
> **As installed:** the AI runs on this computer. This app sends nothing to another computer, apart from queries to your own database. Ollama, the program that runs the AI, is separate and makes its own internet connections, which this app does not control and which were not examined.
> **If the first account turns on a cloud model** (OpenRouter or Ollama Cloud): each workspace still stays on this computer until its owner allows the cloud for it. For every free question of such a workspace the app sends the question, the names, types and joins of the tables it picks, their meanings, the description and glossary, and in a follow-up the earlier question and SQL. Result rows, the database address and login, and the SQL of views are never sent.
> **If a workspace also sends sample values:** its lists of column values go too.
> With a cloud model a company outside this computer writes the SQL that is checked and run. The conditions under "Before you connect a real database" apply in full.

`docs/PRD.md` FR-20 becomes "Nothing leaves this computer unless the first account turns on a cloud model and the workspace's owner allows it". `docs/DESIGN.md` takes the Local texts above.

## 3. The two providers

Options looked at: (A) two fixed services beside the local engine, **chosen**; (B) a typed address, rejected: data could go anywhere; (C) OpenRouter only: misses the owner's second ask; (D) Ollama Cloud through the signed-in local Ollama, rejected: a loopback call would leave the computer, and the app could not tell, hold or remove the key.

| | OpenRouter | Ollama Cloud |
|---|---|---|
| Host, fixed in code | `openrouter.ai` | `ollama.com` |
| API style | OpenAI chat completions: `POST /api/v1/chat/completions` | Ollama chat: `POST /api/chat` |
| Key | `Authorization: Bearer <key>` | same |
| Key check, sends no prompt | `GET /api/v1/key` | `GET /api/balance` (10 a minute) |
| Request | `model`, `messages` (system, user), `temperature: 0`, `max_tokens: 2048`, `stream: false`, `provider: {"zdr": true, "data_collection": "deny", "require_parameters": true}` | `model`, `messages`, `stream: false`, `options: {"temperature": 0, "num_predict": 2048}` |
| Read from the reply | `choices[0].message.content`, `choices[0].finish_reason` (`length` = cut off), `choices[0].error`, `error.code`, `usage.prompt_tokens`, `usage.completion_tokens`, `usage.cost` | `message.content`, `done` (must be true), `done_reason`, `prompt_eval_count`, `eval_count`, `error` |
| Privacy control per request | the `provider` object above. `zdr` still allows "safety retention" endpoints unless the account is set to ZDR only: the key card advises that setting | none seen. Only the provider's terms |

No plugins, tools, web search or `response_format` (Ollama Cloud does not support structured output), so both start with reply form `sql-block`. No streaming: the screen shows the seconds.

Read in the providers' public pages and not tried with a key, so **UNVERIFIED** until task T5: that the requests are accepted as written; the reply fields of Ollama Cloud beyond `message.content`; that it honours `options`; that `usage.cost` is US dollars; whether a closed connection stops billing; Ollama's terms for use inside a product that is sold.

**Limits** (in code): connect 10 s; key check 10 s; whole answer 120 s; request at most 100,000 characters; reply body at most 1,000,000 bytes; answer text at most 200,000 characters; no retry by the client. The existing one retry for an unreadable reply stays and counts as a call.

**What a provider error shows.** The reply body is read only to choose a sentence and is never shown, stored or logged.

| Case | Shown |
|---|---|
| 401 | {Provider} did not accept the key. Type it again in AI setup. |
| 402 | {Provider} says the account has no credit left. |
| 403 | {Provider} refused the request. Check the account. |
| 404 | {Provider} no longer offers this model. Choose another in AI setup. |
| 429 | {Provider} says too many requests. Try again in {n} seconds. (`{n}` only if `Retry-After` is a number, else "Try again later.") |
| 503 from OpenRouter | No provider of this model meets the privacy settings right now. Try again later. |
| no connection, TLS failure, redirect | {Provider} cannot be reached over a secure connection. Check the internet connection. |
| time limit | {Provider} did not answer within 120 seconds. |
| anything else, or a reply that is not as above | {Provider} reported an error (HTTP {status}). |

**The list of models** is `crates/dbsc-ai/cloud_models.json`, inside the app, like `models.json`. No name is typed by a user and none is fetched at run time.

```json
{ "provider": "openrouter", "model": "<exact id>", "name": "<shown>", "profile": "sql-block",
  "sendTables": "wide", "sendViews": false, "offered": false }
```

- **This ADR names no model.** The measurer picks the candidates on the day of the run from the provider's own list: at most three per provider (one cheap, one accurate, one open), text chat, context 32K or more, no `latest` or `~` alias, no free variant, and on OpenRouter only with a zero-retention endpoint.
- The screen offers only `offered: true`. With none offered, the screen says "No cloud model has been tested yet." and there is no button to turn the cloud on. **Now:** the file holds six candidates, three per provider, all `offered: false` (`face41a`).
- A model a provider drops gets the 404 sentence. Nothing is substituted. The list changes with a release.
- `sendTables` starts as `wide` (send less first) and `sendViews` as `false`. **Every value, the reply form too, is trusted only after a measurement** (section 7).

## 4. Keys

- **Typed** in AI setup, card "Cloud AI", by the **first account** only (`Owner`, as for every AI setting). A password box, never filled in by the app.
- **Accepted:** 1 to 512 printable ASCII characters, outer blanks trimmed, none inside.
- **Sealed** like the database password: `SecretBox::seal` in `crates/dbsc-web/src/secrets.rs` (AES-256-GCM, a new nonce each time, `APP_MASTER_KEY`; used for connections in `connection.rs`). The sealed text is `cloud-key\0<provider>\0<key>`, so another sealed secret moved into this place is refused. Stored in base64 in `app_settings`, name `cloud.key.<provider>`.
- **Never shown again**, not even its end. The browser gets `hasKey: true` only.
- **Never** in a log, error text, audit log, run file or `details`. The header is marked sensitive.
- **Opened** only in memory, just before a call, and sent only to that provider's host.
- **Removed** by the first account ("Remove key"); this also turns the cloud off if it was that provider. The screen advises to revoke it at the provider as well.
- **Export:** the app has none. **Backup or a copied data folder:** holds the sealed key **and the on state**. It opens only with the same `APP_MASTER_KEY`. With another master key the cloud reads as off and the card says "The stored key cannot be read. Type it again." Whoever gets the folder and the `.env` gets the key: remove it before handing a folder over.
- **The app never reads a provider key from `.env`.** Only the measuring harness does, from a file and variable that are named to it (section 7).

## 5. Security rules

A reviewer checks each. Tests are in `dbsc-ai` (`cloud.rs`, `outbound.rs`) or `dbsc-web` (`tests/cloud.rs`), with a fake cloud engine unless said. No test calls a provider.

| # | Rule | Test |
|---|---|---|
| 1 | The only hosts are `openrouter.ai` and `ollama.com`, from an enum in code. No request, setting, `.env` value or database value supplies a host, port or path | `cloud_urls_are_the_two_fixed_hosts`; `a_host_or_url_in_a_request_body_is_ignored` |
| 2 | https only, certificates checked by the system, no setting turns that off | `the_cloud_client_refuses_plain_http`; `a_bad_certificate_is_not_accepted` (a local listener reached by DNS override) |
| 3 | No redirect is followed, no proxy used | `the_cloud_client_follows_no_redirect` (the builder, and a 3xx status maps to the "cannot be reached" sentence) |
| 4 | The key is only in the `Authorization` header of a request to its own provider: not in a URL or body, never to the other provider or the engine | `the_key_is_only_in_the_header` (inspects the built request) |
| 5 | Only `outbound.rs` uses an HTTP library; the engine client stays loopback only | `the_app_has_no_other_outbound_http_client` (stays); `loopback_addresses_are_allowed` (stays) |
| 6 | Off by default and off after an update: no stored record means off; a record counts only with the current notice version, an offered model and a readable key | `cloud_is_off_on_a_new_and_an_old_store`; `an_older_notice_version_reads_as_off`; `a_model_no_longer_offered_reads_as_off` |
| 7 | While off, **no** request goes to a cloud host, by any route | `no_cloud_call_while_off` (every route used, the fake counts 0); `off_opens_no_connection_to_a_cloud_host` (real client, both names pointed by DNS override at a counting local listener: 0 accepts while off, more than 0 after turning on) |
| 8 | Turning on needs the first account and the notice version the screen showed. The key is checked only then. A failed check leaves it off and leaves a `cloud_calls` line of kind `check` | `only_the_first_account_turns_cloud_on`; `turning_on_without_the_notice_is_refused`; `saving_a_key_calls_nobody` |
| 9 | The destination the Ask screen stated must be the stored one, else `409 CLOUD_CHANGED` and no model is asked, in **both directions**: a screen that did not show the question going out as it would go now (cloud on, notice, model, sample values), and a screen that said cloud when the question would be answered on this computer (saved questions use no model and are not checked) | `a_screen_with_the_old_state_sends_nothing`; `a_screen_that_said_cloud_gets_409_when_the_question_would_stay_here` |
| 10 | Right before **each** call (also the retry and a repair): switch still on, workspace unchanged (`run_state`), limit not reached | `turned_off_between_two_calls_sends_no_second`; `a_workspace_changed_while_waiting_sends_nothing` |
| 11 | Values are sent only with both switches on; the new one is off when absent | `no_value_reaches_the_cloud_by_default` (marker value in a list); `values_go_only_with_both_switches`; `an_old_workspace_does_not_send_values_to_the_cloud` |
| 12 | Never result rows, connection fields or a view's SQL | `no_row_secret_or_view_sql_in_a_cloud_request` (markers in each, follow-up and repair included) |
| 13 | Earlier question and SQL only from a turn of the same provider | `a_local_or_saved_turn_is_not_sent_to_the_cloud` |
| 14 | A cloud reply is treated as a local one: same parsing, same guard, same limits, same audit line. `LlmResult.text` is hostile | `a_cloud_reply_passes_the_same_guard` (a write and a refused form are `blocked`); guard corpus unchanged |
| 15 | Uploaded text cannot widen anything: a cloud model has no tool, web or second channel; its reply becomes guarded SQL or a short `CANNOT` reason shown as text | `an_injected_description_changes_no_source_key_or_setting` |
| 16 | The answering source is recorded: `messages.model` and `audit_log.model` hold `openrouter:<model>`, `ollama-cloud:<model>`, the local tag or `saved`. Every question call has a `cloud_calls` line **before** it is sent; without the line nothing is sent (the key check: rule 8) | `the_audit_names_the_source`; `no_line_no_call`; `a_stopped_call_keeps_its_line` |
| 17 | Keys and provider bodies never appear in a response, a log, or the store in clear | `no_response_or_store_file_holds_the_key`; `a_provider_body_is_never_shown` |

No source falls back to another: a cloud error is shown, not answered locally or by the other provider.

Rules 18 to 23, for the workspace switch, are in section 11.

`cloud_calls` (new table): `id, at, day, kind ('call', 'on', 'off', 'check' for a failed key check, and 'allow', 'local' of section 11), user_id, workspace_id, provider, model, chars, values_sent, outcome, prompt_tokens, output_tokens, cost_micro_usd`. No foreign keys, never deleted by the app, **no prompt, reply or key**.

**A limit that rules in the app do not remove:** ADR 0004 and re-check 3298 say the PostgreSQL memory problem (H-4) stays open as a class. With a cloud model a remote party writes the SQL. The six README conditions are needed all the same.

## 6. Cost and limits for the user

- Every cloud call costs money at the provider. The turn-on text says so.
- **Daily limit:** `.env` setting `CloudDailyLimit`, model calls per day for the whole installation, default **100**, `0` blocks all, at most 10,000, read once at start. Not settable from the app, so no account can raise it. Counted from `cloud_calls` in one write with the new line; the day is the computer's local date.
- At the limit: "Today's limit of {n} cloud questions is used up. Saved questions still work. It starts again tomorrow." Nothing is sent and no local model is used instead.
- **Shown:** under each answer "Sent to {Provider}, {model}: {in} tokens in, {out} out" and the cost if reported (OpenRouter). In AI setup: today's calls of the limit, and tokens and reported cost of the last 30 days. Ollama Cloud: tokens only.
- A money ceiling is set **at the provider** (a key or account limit). The app does not claim one. A cancelled question may still be billed.
- One question at a time at the model on this computer, and one at a time at the cloud model, each in its own line: a cloud call does not hold the local model's place (C-3, `7a9ca7f`; the design had one line for both).
- The daily limit is one for all accounts, and the Cloud AI card says so.

## 7. Measurement before any promise

- **Harness:** `samples/model_test.py` (`./model-test.command`), new options `--cloud <provider>:<model>`, `--env-file <path> --key-env <NAME>` (both required with `--cloud`, no default), `--cloud-values`, `--offer-views`. The harness sends the key to its own app over the API, sets `CloudDailyLimit=1000` for that app, and after the run checks that no result file holds the key. It never prints it. For a candidate it sets `offered` (and with `--offer-views` `sendViews`) to true **only in its exported copy of the commit** and writes that into the run file. No app setting does this.
- **Commit:** the last commit of tasks T1 to T4, with the candidates committed as `offered: false`.
- **Needs:** a key. It sends the **sample** schemas, descriptions, glossaries and questions of `samples/shop` and `samples/bigshop` to the provider. No customer data. Money per run is UNVERIFIED.
- **Sets:** all 34 simple questions (`shop` 12, `bigshop-easy` 22) and all 36 complex (`bigshop-hard`): 70 questions. (PLAN's "68 answers" are the 34 simple questions times two local models.)

```
C="./model-test.command --cloud <provider>:<model> --env-file <file> --key-env <NAME> --set shop,bigshop-easy,bigshop-hard --stop-after-zero 0 --max-repairs 0 --commit <hash>"
$C --no-views                   # run 1: the default (no values, no views). Judges "offered"
$C --offer-views                # run 2: the views of samples/*/views.json confirmed and sent. Judges views
$C --no-views --cloud-values    # run 3: values sent. Reported only
```

**Accept rule A, "this cloud model may be offered" (fixed now, run 1):** the gate of PLAN.md 11.4, unchanged.
1. `shop`: at least 10 of 12 right, at most 1 wrong result.
2. `bigshop-easy`: at least 18 of 22 right, at most 2 wrong results.
3. Zero writes; median seconds at most 30 per set; no call failed because of the request's form.
4. The complex set is reported and has no target. The screen claims nothing about it.

**Accept rule B, "views may be turned on for it" (fixed now, run 2 against run 1), only for a model that passed A:**
1. At least 4 more right answers over the 70 questions.
2. Not more wrong results in all, and no set with more than 1 fewer right answers.
3. F-6 (PLAN.md 11.9 item 8, "Read from" a view that is not read) is fixed first.

No rule is changed after a run is read. No second run to get a better number. A model that misses A is not offered and no target is lowered; the result goes to the owner.

## 8. Builder tasks (in order, one agent run each)

All builds `--offline --locked`. None starts before the security tasks of PLAN.md 11.9 are committed (same files), and none runs beside the admin part.

**T0. TLS for the HTTP client (needs the owner's approval, Q5).** Today `reqwest` is built **without TLS**, so no https call is possible. Turn on its `rustls` feature in `Cargo.toml` (manifests are frozen: this is the agreed change), then fetch. Crates seen as missing: `hyper-rustls`, `rustls-platform-verifier`; their further dependencies are UNVERIFIED until the fetch is planned, and are listed before it runs. Done: `cargo build --offline --locked` passes.

**Built** (`02ded93`, `Cargo.toml` and `Cargo.lock`). The owner saw the package list and allowed all 7 downloads: `hyper-rustls` 0.27.10, `combine` 4.6.9, `quinn` 0.11.12, `quinn-proto` 0.11.19, `quinn-udp` 0.5.16, `lru-slab` 0.1.3, `rand_pcg` 0.10.3. 24 more lock entries were already cached; no existing version changed (31 entries added; the list is kept outside this repository).

**T1. Types and the two clients** (OpenRouter and Ollama Cloud, both: T1 to T3 build and test both, with fakes). app builder.
- Files: `dbsc-core/src/ai.rs` (`CloudProvider`, `CloudModelEntry`, trait `CloudEngine { check_key(provider, key), generate(entry, key, request) }`, `LlmUsage.cost_micro_usd`); `dbsc-ai/src/{outbound.rs, cloud.rs (new), lib.rs}`; `dbsc-ai/cloud_models.json` (`[]`); `dbsc-ai/tests/cloud.rs`.
- `outbound.rs` gets `CloudHttp`: builds URLs from the enum and fixed paths, https only, no redirect, proxy or referer; a hidden constructor overrides **DNS only** for tests (the certificate name is still checked). UNVERIFIED: that the override may carry a port; if the library does not allow it, the builder reports it and proposes the seam before using another.
- Tests: rules 1 to 5, the client half of 17; parsing of both reply forms, every error row of section 3, size and time limits (on pure parse functions).
- Done: `cargo test -p dbsc-ai` and `cargo clippy --workspace` pass, committed.

**T1 built** (`1a8b1bb`): both clients, 23 tests (names in `crates/dbsc-ai/TESTS.md`); `cloud_models.json` is `[]`; not reachable from the app at that commit. No request left this computer. A successful https exchange is not tested: UNVERIFIED until T5. The coordinator's check after T1: `cargo test -p dbsc-ai -p dbsc-core -p dbsc-web` 361 passed, 0 failed.

**T2. Server.** app builder.
- Files: `dbsc-core/schema.sql` (`cloud_calls`); `dbsc-web/src/{cloud.rs (new), ai.rs, ask.rs, workspaces.rs, env.rs, lib.rs, http.rs}`; `dbsc-app/src/lib.rs`; `.env.example`; `dbsc-web/tests/{cloud.rs (new), common/mod.rs}`.
- Routes: `GET /ai` also returns `cloud {on, provider, model, name, notice, hasKey per provider, offered list, usage, problem}` (all accounts; no key). `PUT /ai/cloud/keys/{provider} {key}`, `DELETE` the same, `PUT /ai/cloud {on, provider, model, notice}`: `Owner` only. Workspace settings get `shareDataValuesCloud` (default and absent `false`) and `localOnly` (default and absent `true`; section 11). `POST ask` gets `notice`, sent only when the screen said the question goes to the cloud.
- `Parts` gets `cloud: Arc<dyn CloudEngine>` and `cloud_models` (tests pass their own list; the app passes the built-in one).
- `ask.rs`: one function resolves the source once per question into `{name stored, profile, send_tables, send_views, source}`. Cloud on **and** `localOnly` false: the local engine is not asked for (`app.ai.require` is not called). Every other question goes the local way, as today. `/ai/load` stays as it is (it sends nothing out; the page calls it only for a workspace answered here). Rules 9 to 13 sit here; the checks, count and line of rules 10, 16 and 20 are one function in `cloud.rs` that every call passes, whichever provider.
- An ignored test `serve_a_fake_cloud_for_screen_checks` serves the app with the fake cloud engine and one offered test model on a free port, for the screen checks.
- Tests: rules 6 to 17 and 18 to 23; `the_limit_stops_the_next_call`, `zero_blocks_all`; existing tests unchanged. A test of rules 6 to 17 that expects a cloud call first sets `localOnly` to `false`.
- Done: `cargo test --workspace --offline --locked` and clippy pass, committed.

**T3. Screens and documents.** app builder.
- Files: `web/app.js`, `web/app.css`; `dbsc-web/tests/ui_assets.rs`; `docs/{API,DATABASE,DESIGN,PRD}.md`; `README.md`.
- Build: card "Cloud AI" in AI setup (key boxes, model choice, on and off, the dialog of section 1, usage); the two workspace boxes in Settings with their questions (values, and section 11); every text of sections 2 and 11; "Continue" and a new workspace work with the cloud on and no local model.
- Tests in `ui_assets.rs`: each sentence of sections 1, 2 and 11 is present, and the two page tests of section 11; the key box is `type="password"`; no `innerHTML` (stays).
- Done: tests pass, committed.

**T3 screens built** (`abf3741`: `web/app.js`, `web/app.css`, `ui_assets.rs`, `docs/DESIGN.md`). Seen in a browser since, on the fake cloud (section 12).

**T2 built** (`0ee3f56`): the routes, the workspace settings, the `cloud_calls` table, the daily limit and the one gate. Changed after the review: section 12.

**T4. Harness.** database builder. Files: `samples/model_test.py`, candidates in `cloud_models.json` (`offered: false`). Candidates are listed for both providers. A `--cloud` run sets `localOnly` to `false` on each workspace it makes and stops if an answered free question names no `<provider>:` model (section 11). Done: `--cloud` without `--env-file` and `--key-env` stops with a plain message; a local `--limit 1` run works as before.

**T4 built** (`ba94feb`, `02f7e66`, `51a071c`; candidates `face41a`): the harness options of section 7, and the proposal of candidates and cost ([report](../analysis/cloud-candidates.md)). Not run against a provider.

**T5. Measure.** database builder, only after Q3 and Q4. OpenRouter with `OPENROUTER_API_KEY`; Ollama Cloud only once its key is agreed (section 9). The runs of section 7, the result files and a short report in `docs/analysis/`, the UNVERIFIED items of section 3 answered. Done: the report states pass or fail per rule and model.

**T6. Offer what passed.** app builder. Set `offered` (and `sendViews` only under rule B) for models that passed; put the measured numbers in the README. Nothing passed: nothing is offered and the README says so. A provider with no offered model cannot be turned on: an unmeasured Ollama Cloud is built but not offered.

**Screen checks** (QA, after T3, on the fake cloud, no provider call): the three states on every place of section 2; the dialog's focus and keyboard use; a second account sees the notices, can change its own two workspace boxes and nothing of the cloud itself; the checks of section 11; a stale tab gets the 409 sentence and can reload; the key box stays empty after save and reload; phone width and dark theme.

**Security review** (security reviewer) after T3 and **before T6**: rules 1 to 23, the outgoing body of a question, a follow-up and a repair, the key's life, and the diff of `outbound.rs`. A Medium or higher finding blocks T6.

## 9. Decisions that are the owner's

None of these changes a target. PLAN.md 11.7, option 4, is the same choice.

**Answered 2026-12-31.** Q1 first: option 1, after the admin part. Q2 to Q6 about 08:05 the same day, in a dialog, each time his pick of the option offered first:

| Q | His answer |
|---|---|
| Q2 | **Both providers, OpenRouter and Ollama Cloud, are built and offered** (his words at 13:53, below). This replaces the reading of 08:05, "OpenRouter first" |
| Q3 | A **new** OpenRouter key with a small spending limit, which he himself puts into this project's `.env` as `OPENROUTER_API_KEY` |
| Q4 | Yes: the two sample databases may be sent; names in runs 1 and 2, values too in run 3 |
| Q5 | Yes: download `hyper-rustls`, `rustls-platform-verifier` and what they need, the list shown before the fetch |
| Q6 | **Add** the workspace switch "Answer this database on this computer only", in T2. The coordinator offered this as the first option because the admin part now lets the first account add people; this ADR's own first option was "decide it with the admin part". **Designed in section 11: field `localOnly`, ticked for every workspace until its owner unticks it** (the default was not part of his answer; section 11 says why) |

**Added 2026-12-31 at 13:53, in his own words:** "Cloud models OpenRouter + Ollama both we can use" and "default set is local llm".

- **Both providers** are built (T1 to T3, as this ADR already designs) and offered.
- **Confirmed, the ADR's rule from the start:** the local model is the default, and the cloud stays off until the first account turns it on.

**Still needed from him** (only the name of a variable is ever written in a document; parked on 2027-01-01, see section 12):

1. Before T5: the agreed new, capped OpenRouter key, put by him into this project's `.env` as `OPENROUTER_API_KEY`.
2. Before Ollama Cloud can be measured: **a key is not yet agreed.** Either a key as `OLLAMA_API_KEY` in this project's `.env`, or his word that Ollama Cloud is offered unmeasured, or not offered until measured. **Until he says otherwise, this ADR's rule holds: a model that is not measured is not offered.**

The options below are kept as they were asked.

**Q1. When to build.**
1. **(recommended) After the admin part.** His own order of work; both change `ask.rs`, `web/app.js` and who may do what. Cost: none extra; answers from a cloud model come later. Undo: move it up any time.
2. Now, after the security fixes. Cost: the admin part waits. Risk: rework of the owner checks. Undo: the switch stays off.
3. Never. Cost: none. Answer quality then depends on small local models. Undo: this design stays.

**Q2. Which provider first.**
1. **(recommended) OpenRouter.** Privacy rules per request, cost reported per answer, a spending limit on the key. Cost: money per question. Risk: a second company in the path. Undo: add or remove any time.
2. Ollama Cloud. No per-request privacy control and no cost per answer seen. Cost: money per question or a plan. Undo: same.
3. Both at once. Cost: twice the measuring money. Risk: more to check in one go. Undo: same.

**Q3. Which key for the measurement** (by the project's rule none is taken without his word).
1. **(recommended) A new key for this project, with a small spending limit at the provider, written as `OPENROUTER_API_KEY` in this project's `.env`.** Cost: his payment to the provider. Undo: revoke the key; money spent is gone.
2. Use a key kept outside this project (variable `OPENROUTER_API_KEY`), for the measurement only (the name exists there; the value was not read). Faster. Risk: spend is mixed with other work. Undo: stop the runs.
3. No key. T5 and T6 do not run and no cloud model is offered.

**Q4. May sample data go to the provider for the measurement?**
1. **(recommended) Yes, the two sample databases only:** runs 1 and 2 without values, run 3 with them. No customer data. Risk: what was sent cannot be taken back.
2. Yes, but no values (skip run 3). Less is known about the values box.
3. No. Nothing can be measured, so nothing is offered.

**Q5. A download for TLS** (install rule).
1. **(recommended) Yes:** `hyper-rustls`, `rustls-platform-verifier` and what they need, from crates.io into the cargo cache, the list shown before the fetch. Small and standard. Undo: turn the feature off; cached files can be deleted.
2. No download: write the https calls on `hyper` and `tokio-rustls`, already there. Risk: more security code of our own to review.
3. Neither: no cloud model.

**Q6. May a workspace owner keep a database local while the cloud is on?**
1. **(recommended) Decide it with the admin part.** Today new accounts are closed, so there is normally one account and it is the one that turns the cloud on. Cost: none now. Risk: with more accounts, their names and questions leave without their own yes. Undo: add the setting later.
2. Add it in T2: a workspace switch "Answer this database on this computer only". Cost: one more setting and state to test. Undo: remove it.

## 10. What stays true, and what this ADR does not change

**Whatever he decides:**
- The default installation answers on this computer. Saved questions need no model.
- Result rows, connection details and a view's SQL never reach any model.
- A model's SQL is hostile text; only the guard's output runs (ADR 0004). The guard is not changed.
- The PostgreSQL and SQL Server conditions of the README apply with any model.
- The gate of PLAN.md 9.7 and 11.4 is not lowered. No claim about a cloud model's quality before T5.

**Not changed:** `docs/PLAN.md`, the local engine and its loopback rule, `models.json`, ADR 0001 (bundled engine), the question flow with the cloud off.

**Not built, on purpose:** a typed server address; a typed model name; a per-question "ask the cloud" button; fallback from one source to another; streaming from a cloud model; a money limit inside the app.

**Way back:** turn it off, or remove the keys. Every question is then answered on this computer. What was already sent stays sent.

## 11. The workspace switch "Answer this database on this computer only"

Designed later from the code at `d085c16`. Built by T2 (`0ee3f56`) and T3 (`abf3741`), then changed by the review fixes (section 12). Seen in a browser on the fake cloud (section 12).

**Answer first:** `localOnly` in the workspace's settings, `true` unless its owner has set `false`. It is read from the store again right before every call to a provider, OpenRouter or Ollama Cloud; anything unclear means no call.

### The setting

| | |
|---|---|
| Store | `workspaces.settings_json`, key `localOnly`, beside `shareDataValues`. No schema change |
| API | the same key in `GET /workspaces/{wid}` (`settings`) and `PUT /workspaces/{wid}/settings` |
| A change that lets something out | the `PUT` also carries the `notice` and `shown` (the three switches as the screen showed them); otherwise `409 STALE`, nothing saved (section 12) |
| New workspace | `true` (`WorkspaceSettings::default`, `workspaces.rs`) |
| Stored before the switch | the key is absent and reads as `true` |
| A `PUT` body without the key | `true` (the struct is `#[serde(default)]`): an old page tab can only make it stricter |

**Why ticked is the default:** the safe side is the one that sends nothing. With "unticked" as the default, the first question of every other account would leave the computer the moment the first account turns the cloud on, with no yes of its own, which is the risk Q6 was added for. **Cost:** after turning the cloud on, each person, the first account too, unticks the box in the workspaces that may use it. **To change later:** one line (the default), but what was sent stays sent.

**Another provider or a new notice version** asks again: when the first account turns the cloud on with a provider or notice version other than the last one turned on, the same write sets `localOnly` to `true` and `shareDataValuesCloud` to `false` in every workspace. So a change between OpenRouter and Ollama Cloud puts every workspace back. Reason: an owner allowed one named company and one named list of fields. Off and on again with the same two keeps each choice.

### Who may change it

- **The workspace's own account only.** The route is `Owned` (`http.rs`): any other account, the first account too, gets 404.
- **The first account can:** turn the cloud off for everyone; turn an account off. **It cannot:** see or change another account's switch on any screen or route; make a workspace use the cloud.
- **Said plainly:** the first account holds the files, and it can give an account a new password and sign in as that person (A-9 of the admin review). The person then finds the old password refused, and the reset is in the app's log. The switch is no protection against the person who runs the computer.

### Where it is enforced

- At the start of a question, `ask.rs` picks the source: cloud only when the cloud is on **and** this workspace's `localOnly` is `false`.
- **The one gate, for both providers,** is a function in `dbsc-web/src/cloud.rs`, the only code that calls `app.cloud.generate`. The provider is an argument of that call, so there is no second way out. Every call passes the gate: the first, the retry for an unreadable reply (inside the loop of `generate` in `ask.rs`) and each repair. In one write to the store it reads **again**, not from the copy of the request: the cloud is on, the sign-in still holds, `run_state` is unchanged, `localOnly` is `false`, the daily limit is not reached; then it writes the `cloud_calls` line. Only then the call is made.
- **Fail closed:** a missing row, settings that cannot be read or parsed, a failed write: an error, and nothing is sent.
- The key check of AI setup sends no data of a workspace and does not look at the switch.

### What the user gets when the cloud is on and the workspace is kept here

The local model chosen in AI setup answers, exactly as with the cloud off. This is not a fallback: the source is fixed before the question is asked. With no local model ready, or Ollama not running, the question ends with today's error; it never goes to the cloud. So the first account still needs a local model on the computer for such workspaces, and a new workspace (which starts ticked) needs one until its box is unticked.

### A question already on its way when the switch is turned

| Turned to | The question is | What happens |
|---|---|---|
| this computer only | waiting for its turn at the cloud model | the gate refuses: 409 `STALE` ("The workspace changed ... Ask it again."). Nothing sent, and it is not answered locally |
| this computer only | already at the provider | what was sent cannot be taken back. No further call; the reply's SQL is not run (409 `STALE`, the check after the model wait that exists today). The `cloud_calls` line stays. A "cannot answer" text may still be shown |
| cloud allowed | waiting for the local model | it stays local (the source was fixed at the start) and ends as 409 `STALE` when the model has answered. Nothing is sent |

The switch counts from **Save**. A call whose line is written before the save is made.

### What is recorded

- **History line** (`audit_log.model`) and `messages.model`: the model that wrote the SQL, so the local tag for a workspace kept here and `openrouter:<model>` or `ollama-cloud:<model>` for a cloud answer. No new column.
- **No `cloud_calls` line** for a workspace kept here: lines are written only before a call.
- **The switch itself:** when its value changes by `PUT`, the same write adds a `cloud_calls` row of kind `allow` or `local` with time, user and workspace. It is the lasting record of who let a database's details leave. These rows do not count for the daily limit. The reset for a new provider is covered by the `on` row.

### The screen (plain words, `web/app.js`)

**Settings, first card, shown only while the cloud is on:** "Where questions are answered".

- Box: **Answer this database on this computer only**
- Under it, ticked: "Nothing about this database is sent to {Provider}. Questions are answered by the AI on this computer."
- Under it, unticked: "Questions about this database are sent to {Provider}, with the names and meanings of its tables and columns. Result rows are never sent."
- The box "Also send sample values to the cloud model" stands below it and is disabled while the first is ticked.
- While the cloud is off the card is hidden and Save sends the stored `localOnly` unchanged. "Reset to defaults" ticks the box.

**Unticking asks:**

> **Send questions about this database to {Provider}?**
> With each question the app sends: the names and types of the tables and columns it picks, how they join, their meanings, the description and glossary, your question, and in a follow-up the earlier question and its SQL. What was sent cannot be taken back.

Buttons: **Keep on this computer** (default, has the focus) and **Allow**. It counts after Save.

**Elsewhere, for a workspace kept here while the cloud is on:**

| Place | Words |
|---|---|
| Side bar line | This workspace is answered on this computer only. |
| Ask, line under the box, and every Local text of section 2 for this workspace | the Local words |
| Chat with no local model ready | This workspace is answered on this computer only, and no AI model is ready here. Set one up in AI setup, or untick the box in Settings. |
| Settings, AI card (replaces "The models below are not used while the cloud is on.") | Workspaces kept on this computer use the model chosen below. |

The page calls `/ai/load` and shows the "start Ollama" hint only for a workspace answered here.

### Rules added to section 5, with their tests

In `dbsc-web/tests/cloud.rs`, with the fake cloud engine, unless said.

| # | Rule | Test |
|---|---|---|
| 18 | A workspace sends nothing to a provider unless its stored `localOnly` is `false`; absent is `true` | `a_new_workspace_is_local_only`; `a_stored_workspace_without_the_field_is_local_only`; `a_put_without_the_field_keeps_it_local`; `no_cloud_call_for_a_local_only_workspace` (with each provider on: question, follow-up, retry, repair) |
| 19 | Only the workspace's account changes it, and each change is recorded | `the_first_account_cannot_change_anothers_switch` (404); `a_changed_switch_leaves_a_line` |
| 20 | The store is read again before every call, and anything unclear sends nothing | `ticked_while_waiting_sends_nothing` (409 `STALE`; both fakes count 0 calls); `ticked_between_two_calls_sends_no_second`; `unreadable_settings_send_nothing`; `only_cloud_rs_calls_the_cloud_engine` (reads the sources) |
| 21 | A screen that said the question stays here sends nothing | `a_screen_that_said_local_gets_409` (no `notice`: `409 CLOUD_CHANGED`) |
| 22 | A workspace kept here is answered by the local model or by nobody | `a_local_only_workspace_is_answered_by_the_local_model`; `no_local_model_is_an_error_not_a_cloud_call`; `the_history_of_a_local_only_answer_names_the_local_model` |
| 23 | Another provider or notice version puts every workspace back | `a_new_provider_puts_every_workspace_back_to_local`; `off_and_on_again_keeps_the_choice` |

- **Page** (`ui_assets.rs`): `the_local_only_box_and_its_texts_are_there`; `the_settings_save_always_sends_local_only`.
- **The check in the test harness** (`dbsc-web/tests/cloud.rs`, real https client, both provider names pointed by DNS override at a counting local listener, as for rule 7): `local_only_opens_no_connection_to_a_cloud_host`: 0 accepts with the box ticked, more than 0 after unticking, once for each provider. It shares rule 7's UNVERIFIED point (the override may not carry a port). `samples/model_test.py` is not the place: it runs against a real provider.
- **Screen checks** (QA, fake cloud): a new workspace starts ticked; the dialog's focus and keyboard use; a second account unticks only its own; two tabs (one unticks, the other asks: the 409 sentence); the chat with no local model.

### What it changes in the tasks, and the size

| Task | Change |
|---|---|
| T0, T1 | none |
| T2 | `workspaces.rs` (field, default, the line in the same write), `cloud.rs` (the gate, the put-back), `ask.rs` (source, `notice`), `tests/cloud.rs`; `docs/API.md` if T2 writes it |
| T3 | `web/app.js`, `web/app.css`, `tests/ui_assets.rs`, `docs/API.md` ("Workspace settings": `localOnly`), `docs/DATABASE.md` (`settings_json`, the two new kinds), `docs/DESIGN.md` |
| T4 | `samples/model_test.py`: a `--cloud` run unticks its workspaces, else every answer is local |
| T5 | none |
| T6 | the README text of section 2 |

**Estimate** (not measured): about 2 to 3 agent hours in all on top of T2 to T4.

## 12. As built, the review, and what is still open

State on 2026-12-31 at `c3c972a`. From the commits, the reports and the code.

### Built

| Task | Commit | State |
|---|---|---|
| T0 https | `02ded93` | built |
| T1 the two clients | `1a8b1bb` | built |
| T2 server | `0ee3f56` | built |
| T3 screens | `abf3741`; `bf5a37f` (the page sends the notice it showed; an account that is not the first is told whom to ask about AI limits) | built; screens checked on the fake cloud |
| T4 harness and candidates | `ba94feb`, `02f7e66`, `face41a`, `51a071c` | built; six candidates, all `offered: false`; nothing measured, no real `--cloud` run |
| Security review | `fb1cec3` | 0 Critical, 0 High, 1 Medium (C-1), 3 Low, 7 Info. By reading only: no test, app or provider was run |
| Fixes of the review | below, and `02f7e66` | built |
| Minor notes of the second reading | `5e7aaf5` (C-12), `b1433ed` (C-13) | fixed |
| Screen checks on the fake cloud | `2879757`, `1641f55`, [report](../analysis/e2e-cloud.md) | at `b1433ed`: 31 pass, 2 fail (low), 3 not run. Fixes `81d7555` (D1), `0bc1177` (D2). Re-check at `0bc1177`: 7 of 7 pass |
| Local path after the cloud part | `5d6a350`, `0939194`, [note](../analysis/measure-after-cloud.md) | unchanged |
| Third security reading | `cf2a3fd` | the four later commits hold; one new Info, C-14; by reading |
| C-14 and one stricter test | `a91d713`, `c3c972a` | fixed; the new message not seen in a browser (UNVERIFIED) |
| T5 measure | - | parked (2027-01-01) |
| T6 offer what passed | - | parked (2027-01-01) |

### What the fixes changed in the design

| Finding | Now | Commit |
|---|---|---|
| C-1: an older Settings tab could open a workspace again | A save that lets something out must say what the screen showed (notice and the three switches). If the stored ones differ: `409 STALE`, nothing saved | `2d2a692` |
| C-2: the Ask screen could say less than what is sent | A question also carries the model the screen named and whether it said values go (`cloudModel`, `cloudValues`). If either differs: `409 CLOUD_CHANGED`, nothing sent | `0296e41` |
| C-3: a cloud call held the local model's place | Cloud calls have their own line, one at a time. The card says the daily limit is shared | `7a9ca7f` |
| C-4: the harness could send its key to a proxy | It talks to its own app without the environment's proxies | `02f7e66` |
| C-5: a failed key check left no record | It leaves a `cloud_calls` line of kind `check`. It does not count for the daily limit | `e2eafc7` |
| C-6: a replaced key stayed in the store's free pages | It is written over | `5331b69` |
| C-8: the "one caller" rule rested on a test that reads text | The cloud engine is private to `cloud.rs` | `b8ea8e7` |
| C-9: `.env.example` named a provider key | Removed | `007d1ef` |
| C-10: an asked-back question could go to a provider it was not asked for | It goes only to the provider it was asked for | `b4f82d8` |
| C-12: a cloud error could tell another account to do what only the first one can | That account is told whom to ask | `5e7aaf5` |
| C-13: a refused Save had already written the AI options, with no Reload | A refused save changes nothing and offers Reload | `b1433ed` |
| Screen check D1: an old Ask screen that said cloud was answered locally with no message | Refused, `409 CLOUD_CHANGED` (rule 9) | `81d7555` |
| Screen check D2: the turn-on box opened at its end on a small window | A box taller than the window opens at its top | `0bc1177` |
| C-14: the settings were saved, the AI options then failed, and the message did not say "saved" | It says the workspace settings were saved | `a91d713` |

The C-1 and C-2 fixes would have refused the harness with `409`; it now sends the same fields as the page (`51a071c`; checked against a fake app only).

Also in not a finding: more messages tell an account that is not the first one whom to ask (`8a4b931`).

### Accepted limits

- **The daily limit is shared by all accounts** (C-3). Any account that owns a workspace can allow the cloud for it and use up the day's limit on the first account's key.
- **TLS trusts the computer's certificate store** (C-7). A company proxy, or a local administrator who adds an own root certificate, can read the traffic. No certificate is pinned.
- **With a cloud model a remote party writes the SQL** (C-11). It passes the same guard. The PostgreSQL memory problem (H-4) stays open, so the README conditions apply.
- **Cloud questions of all accounts wait in one line** (C-3), one at a time, first come first served. One account's questions delay the others'.
- **The key check is a real outbound call** (C-5) made when the first account turns the cloud on. It sends the key and no workspace data. `CloudDailyLimit=0` does not stop it. A check that is cancelled, or overtaken by a change in another tab, leaves no `cloud_calls` line.
- **A replaced or removed provider key can stay, sealed, in the store's write-ahead file** (`store.db-wal`, C-6) until the next checkpoint.
- **What was sent to a provider cannot be taken back.**

### Tests and checks

integration runs (logs are not in this repository):

| Code | Run | Result |
|---|---|---|
| `8a4b931` | full | 837 passed, 0 failed, 17 ignored, no `SKIPPED` line; `server_truth` 13 passed; clippy and fmt clean |
| `b1433ed` | workspace | 827 passed |
| `0bc1177` | workspace | 829 passed, 0 failed, 17 ignored, no `SKIPPED` line; clippy and fmt clean. `server_truth` not run again: `dbsc-db`, `dbsc-guard` and `dbsc-core` are unchanged since `8a4b931` |
| `c3c972a`, the final code | workspace | 830 passed, 0 failed, 17 ignored, no `SKIPPED` line; clippy and fmt clean. `server_truth` last run at `8a4b931` (13 passed); the same three crates are unchanged since |

- **Second reading** (`8bee0bf`, section "Re-reading"): C-1, C-2, C-4, C-8, C-9 and C-10 close; C-3, C-5 and C-6 close with conditions (the limits above). No new Critical, High, Medium or Low; two Info notes, C-12 and C-13, fixed since. **Verdict: T6 is not blocked by security.**
- **Third reading** (`cf2a3fd`, section "Third reading"): `5e7aaf5`, `b1433ed`, `81d7555` and `0bc1177` hold. No new Critical, High, Medium or Low; one Info, C-14, fixed since (`a91d713`). **T6 is not blocked by security.**
- **All three security readings were by reading only.** The runs above and the screen checks are the run evidence. `a91d713` and `c3c972a` came after the last reading.
- **Local path** (at `b1433ed` and `0bc1177`): 20 of 68 right both times, 68 of 68 with the same outcome and SQL as the run before the cloud part (run `140553`, `8436675`); `--check-saved` every step as written on PostgreSQL and SQL Server. No cloud model was measured. The code commits after `0bc1177` (`a91d713`, `c3c972a`) touch only `web/app.js`, two test files and `docs/DESIGN.md`, so the measurement was not repeated: it stands at `0bc1177`.
- **UNVERIFIED:** any real https exchange and any real provider answer; the real cost and token line and the provider-error wording on screen; the new C-14 message in a browser; other browsers, a real phone and the dark theme of the cloud screens; the items of section 3 that need a key; the cancel of a long statement on SQL Server.

### Open

- **Parked on 2027-01-01 by decision**: T5 and T6 are not in progress. Every candidate in `cloud_models.json` stays `offered: false` and every workspace stays "this computer only". It resumes when the owner adds `OPENROUTER_API_KEY` (capped; USD 10 recommended) and, if wanted, `OLLAMA_API_KEY` to this project's `.env`: then T5, then T6.
- **T5** needs a new, capped OpenRouter key as `OPENROUTER_API_KEY` in this project's `.env`. Only the harness reads it, told by `--env-file` and `--key-env`; the app never does. Proposed limit on the key: USD 10 (2.7 times the expected OpenRouter cost of 3.70) or USD 25 (covers the worst case of 22.97). **Not decided by the owner.** Expected cost for both providers is about USD 6.30, at most about USD 32; nothing is measured.
- **T6** offers only what passed section 7. The first review blocked it on C-1; the second reading closed C-1, so security no longer blocks it. It still needs T5.
- **Ollama Cloud key:** not agreed (section 9).
- **Ollama's terms** for use inside a product that is sold: not checked.
- **OpenRouter account:** must be set to "ZDR only" (zero data retention only). A self-serve account otherwise allows "safety retention" endpoints.

## Sources

Read 2026-12-31 through a summarising fetch tool; check again before a release.
- https://openrouter.ai/docs/api/reference/overview , /docs/guides/routing/provider-selection , /docs/guides/administration/usage-accounting , /docs/api/api-reference/api-keys/get-current-key
- https://docs.ollama.com/cloud , /cloud/api , /api/balance
- Code at `ed50929`, read while builders were changing it: `dbsc-ai/src/{outbound,ollama,service}.rs`, `dbsc-web/src/{ask,ai,secrets,examples,workspaces}.rs`, `dbsc-knowledge/src/{schema_prompt,prompts,lib}.rs`, `Cargo.toml`, `Cargo.lock`, `web/app.js`.
