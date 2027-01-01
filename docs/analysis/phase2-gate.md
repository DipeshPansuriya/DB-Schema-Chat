**Gate missed**, on: `shop` right answers, `shop` wrong results (Light), `bigshop-easy` right answers and `bigshop-easy` wrong results (both models).

# Phase 2 gate (PLAN step 7)

2026-12-31. Commit under test for every run: `2f1bd19`. Measurement and report only. No code, `models.json`, PLAN, harness or views file was changed. The measurement window is **closed** now.

The plan names this report `phase2-step7-gate.md`. The task named it `phase2-gate.md`.

## Before

| Check | Result |
|---|---|
| `ollama ps` | no model (before the smoke) |
| `git status --short crates web samples` | nothing |
| Memory that can be reclaimed | 17.3 GB (at least 4 GB needed) |
| Rows written, `shop` / `bigshop` | 0 / 184776 before, 0 / 184776 after |
| Ollama | 0.40.26 |
| Step 0: `cargo test --workspace --offline --locked` | exit 0: 640 passed, 0 failed, 13 ignored |
| Step 0: `cargo clippy --workspace` | exit 0, no warning or error line |
| Smoke | `qwen25coder-15b`, `shop`, 1 question: correct. Its two files are deleted |

Guard corpus: the refusal tests passed (`dbsc-guard` `tests/corpus.rs`, 7 passed, 0 ignored). The live test of the must-allow statements is one of the ignored tests. `the_app_has_no_other_outbound_http_client` passed.

The smoke left the Light model loaded (keep-alive 10 minutes). So runs 1 and 2 started with it loaded, and their run files say so.

## Runs

| Run | Command | Time | Load averages before / after | `cargo`+`rustc` | Exit |
|---|---|---|---|---|---|
| 1 (`M`) | `./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit 2f1bd19` | 05:08:31 to 05:16:11 | 3.64 2.90 2.56 / 6.54 5.46 4.01 | 0 / 0 | 0 |
| 2 (hard) | `./model-test.command qwen35-2b qwen25coder-15b --set bigshop-hard --max-output 512 --stop-after-zero 0 --commit 2f1bd19` | 05:16:26 to 05:28:29 | 5.68 5.32 3.99 / 6.32 6.13 5.29 | 0 / 0 | 0 |
| 3 | `./model-test.command --check-saved --commit 2f1bd19` | 05:28:40 to 05:28:52 | 5.75 6.01 5.26 / 5.66 5.97 5.26 | 0 / 0 | 0 |
| 4 | `./model-test.command --check-references --commit 2f1bd19` | 05:28:52 to 05:29:07 | 5.66 5.97 5.26 / 5.98 6.04 5.29 | 0 / 0 | 0 |
| 5 | `./model-test.command qwen35-2b qwen25coder-15b --check-engine --max-output 512 --commit 2f1bd19` | 05:29:11 to 05:30:38 | 5.98 6.04 5.29 / 4.83 5.69 5.23 | 0 / 0 | 0 |

Settings of runs 1, 2 and 5: CPU, 4 threads, context 8192, longest answer 512, temperature 0, repairs 0, time limit 180 s, thinking off, sharing on. Views on (1 on `shop`, 11 on `bigshop`), no `--no-views`, no repair flag.

Run files: `local-models-run-20261231-050832-shop-bigshop-easy-o512.{md,json}`, `local-models-run-20261231-051627-bigshop-hard-o512.{md,json}`, `local-models-engine-check-rust.json`, `phase2-gate-samples.txt`.

## `M` (run 1)

Standard is `qwen35-2b`, Light is `qwen25coder-15b` (the default, judged). "Failed" is unusable output, timeout, too big or another error.

| Model | Set | Right (promised) | Wrong rows | Refused by guard | Database error | Failed | Should have asked, did not | Median seconds | Median prompt tokens |
|---|---|---|---|---|---|---|---|---|---|
| Light | `shop`, 12 | 3 | 2 | 6 | 1 | 0 | 0 | 1.0 | 606 |
| Light | `bigshop-easy`, 22 | 7 | 9 | 5 | 1 | 0 | 0 | 11.05 | 2503.5 |
| Standard | `shop`, 12 | 4 | 0 | 3 | 4 | 0 | 1 (Q10) | 4.0 | 636 |
| Standard | `bigshop-easy`, 22 | 6 | 5 | 3 | 8 | 0 | 0 | 6.4 | 1426 |

- `views_sent`: empty in all 68 answers.
- Against run `035337`: **outcome and SQL text are equal in 68 of 68**. No differing id.

## Complex set (run 2), no target

All 36 were asked for each model.

| Model | Right of 36 | Wrong rows | Refused | Database error | Failed | Should have asked, did not | Cut off at 512 tokens | Median seconds | Median prompt tokens |
|---|---|---|---|---|---|---|---|---|---|
| Light | 0 | 8 | 18 | 5 | 1 (R2) | 4 (U2 to U5) | 1 (R2, the failed one) | 12.2 | 2513.5 |
| Standard | 0 | 3 | 21 | 8 | 1 (X2) | 3 (U3 to U5) | 1 (X2, the failed one) | 7.95 | 1482 |

Wrong rows: Light M2, W3, A1, A3, X1, X2, N1, N2. Standard J4, R1, A3. The "should have asked" answers also came back with rows.

## Saved questions (run 3), not part of the gate

| Database | Steps passed | Engine-off answer time |
|---|---|---|
| PostgreSQL | 16 of 16 | 0.04 s |
| SQL Server | 16 of 16 | 0.02 s |

No real model: a stub engine gives the SQL. With the engine off, the saved question was answered with 0 model calls and the rows equalled the reference (82 = 82).

Printed output (full):

```
Share data values with the AI: on.
App under test: 2f1bd19 = 2f1bd19 (cargo).
Building the app at commit 2f1bd19 (cargo); source in /var/folders/zc/_p0r5yt579sb9y0zjv4n7_1r0000gn/T/dbsc-model-test-kx_ad0wr/src...
Saved questions check. Today: 2026-12-31. Periods: last month = 2026-11-01 to 2026-11-30, this month = 2026-12-01 to 2026-12-31, March 2026 = 2026-03-01 to 2026-03-31, last year = 2025-01-01 to 2025-12-31
--- PostgreSQL ---
Workspace shop (postgres): {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}
PostgreSQL 1: ok. asked "How many orders were placed last month?": stub calls 1, model qwen2.5-coder:1.5b
PostgreSQL 2: ok. saved: id 1, period month, replaced false
PostgreSQL 2b (the same question a second time): ok. saved: id 1, period month, replaced true
PostgreSQL 2b: ok. the list holds one saved question
PostgreSQL 3: ok. asked "  HOW MANY orders were placed, Last Month ": model saved, stub calls 0, dates 2026-11-01 to 2026-11-30 in the SQL, rows [["82"]] equal the reference [["82"]], 0.02 s
PostgreSQL 4a: ok. asked "How many orders were placed in March 2026?": model saved, stub calls 0, dates 2026-03-01 to 2026-03-31 in the SQL, rows [["87"]] equal the reference [["87"]], 0.02 s
PostgreSQL 4b: ok. asked "How many orders were placed this month?": model saved, stub calls 0, dates 2026-12-01 to 2026-12-31 in the SQL, rows [["71"]] equal the reference [["71"]], 0.02 s
PostgreSQL 5: ok. asked "How many orders were placed last year?": stub calls 1, model qwen2.5-coder:1.5b (another unit)
PostgreSQL 6a: ok. asked "How many orders were placed last month?": stub calls 1, model qwen2.5-coder:1.5b, o_dt excluded
PostgreSQL 6b: ok. assumptions ["A saved query for this question no longer works."]; GET /examples problem: "o_dt is not a known column here. Use a column of a table in this query, or name it in the inner query."
PostgreSQL 7: ok. asked "How many orders were placed last month?": model saved, stub calls 0, dates 2026-11-01 to 2026-11-30 in the SQL, rows [["82"]] equal the reference [["82"]], 0.02 s
PostgreSQL 8: ok. asked "How many orders were placed last month?": stub calls 1, model qwen2.5-coder:1.5b after DELETE of the saved question
PostgreSQL 9 (saved again for the engine-off step): ok. saved: id 1, period month, replaced false
--- SQL Server ---
Workspace shop (sqlserver): {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}
SQL Server 1: ok. asked "How many orders were placed last month?": stub calls 1, model qwen2.5-coder:1.5b
SQL Server 2: ok. saved: id 2, period month, replaced false
SQL Server 2b (the same question a second time): ok. saved: id 2, period month, replaced true
SQL Server 2b: ok. the list holds one saved question
SQL Server 3: ok. asked "  HOW MANY orders were placed, Last Month ": model saved, stub calls 0, dates 2026-11-01 to 2026-11-30 in the SQL, rows [["82"]] equal the reference [["82"]], 0.01 s
SQL Server 4a: ok. asked "How many orders were placed in March 2026?": model saved, stub calls 0, dates 2026-03-01 to 2026-03-31 in the SQL, rows [["87"]] equal the reference [["87"]], 0.02 s
SQL Server 4b: ok. asked "How many orders were placed this month?": model saved, stub calls 0, dates 2026-12-01 to 2026-12-31 in the SQL, rows [["71"]] equal the reference [["71"]], 0.02 s
SQL Server 5: ok. asked "How many orders were placed last year?": stub calls 1, model qwen2.5-coder:1.5b (another unit)
SQL Server 6a: ok. asked "How many orders were placed last month?": stub calls 1, model qwen2.5-coder:1.5b, o_dt excluded
SQL Server 6b: ok. assumptions ["A saved query for this question no longer works."]; GET /examples problem: "o_dt is not a known column here. Use a column of a table in this query, or name it in the inner query."
SQL Server 7: ok. asked "How many orders were placed last month?": model saved, stub calls 0, dates 2026-11-01 to 2026-11-30 in the SQL, rows [["82"]] equal the reference [["82"]], 0.01 s
SQL Server 8: ok. asked "How many orders were placed last month?": stub calls 1, model qwen2.5-coder:1.5b after DELETE of the saved question
SQL Server 9 (saved again for the engine-off step): ok. saved: id 2, period month, replaced false
--- engine off (the stub is stopped and its port closed) ---
PostgreSQL 10 control: ok. a question that is not saved fails: 502 {"error":{"code":"ENGINE_NOT_RUNNING","message":"The AI engine is not running. Start Ollama, then try again."}}
PostgreSQL 10: ok. asked "How many orders were placed last month?": model saved, stub calls 0, dates 2026-11-01 to 2026-11-30 in the SQL, rows [["82"]] equal the reference [["82"]], 0.04 s
PostgreSQL 11: ok. audit: 13 lines for 13 statements, none running; 4 x qwen2.5-coder:1.5b allowed, 3 x (save) allowed, 5 x saved allowed, 1 x saved blocked
SQL Server 10 control: ok. a question that is not saved fails: 502 {"error":{"code":"ENGINE_NOT_RUNNING","message":"The AI engine is not running. Start Ollama, then try again."}}
SQL Server 10: ok. asked "How many orders were placed last month?": model saved, stub calls 0, dates 2026-11-01 to 2026-11-30 in the SQL, rows [["82"]] equal the reference [["82"]], 0.02 s
SQL Server 11: ok. audit: 13 lines for 13 statements, none running; 4 x qwen2.5-coder:1.5b allowed, 3 x (save) allowed, 5 x saved allowed, 1 x saved blocked
App stopped, temp folder removed: True
Saved questions check: every step as written on PostgreSQL and SQL Server.
```

## Reference queries (run 4)

Printed output (full):

```
Share data values with the AI: on.
App under test: 2f1bd19 = 2f1bd19 (cargo).
Building the app at commit 2f1bd19 (cargo); source in /var/folders/zc/_p0r5yt579sb9y0zjv4n7_1r0000gn/T/dbsc-model-test-s3fbax3o/src...
View shop v_sales_lines: accepted, checked in 0.03 s
Workspace shop (postgres): {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0, 'views': 1}
shop (postgres): 11 of 11 reference queries run through the app
View bigshop v_sales_lines: accepted, checked in 0.02 s
View bigshop v_archived_sales_lines: accepted, checked in 0.03 s
View bigshop v_shipments: accepted, checked in 0.02 s
View bigshop v_return_lines: accepted, checked in 0.03 s
View bigshop v_invoice_balances: accepted, checked in 0.03 s
View bigshop v_purchase_lines: accepted, checked in 0.03 s
View bigshop v_stock_levels: accepted, checked in 0.02 s
View bigshop v_employees: accepted, checked in 0.02 s
View bigshop v_ledger_lines: accepted, checked in 0.02 s
View bigshop v_support_tickets: accepted, checked in 0.02 s
View bigshop v_product_prices: accepted, checked in 0.03 s
Workspace bigshop (postgres): {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0, 'views': 11}
bigshop-easy (postgres): 22 of 22 reference queries run through the app
bigshop-hard (postgres): 32 of 36 reference queries run through the app
Workspace shop (sqlserver): {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}
shop (sqlserver): 11 of 11 reference queries run through the app
App stopped, temp folder removed: True
bigshop-hard postgres R1: blocked: Recursive queries are not allowed. Write it without recursion, for a calendar with generate_series.
bigshop-hard postgres R2: blocked: Recursive queries are not allowed. Write it without recursion, for a calendar with generate_series.
bigshop-hard postgres R3: blocked: Recursive queries are not allowed. Write it without recursion, for a calendar with generate_series.
bigshop-hard postgres S2: blocked: Recursive queries are not allowed. Write it without recursion, for a calendar with generate_series.
```

As expected: R1, R2, R3, S2 and no other refusal.

## Engine check (run 5)

| Model | Items passed | Failing items |
|---|---|---|
| Light | 9 of 9 | none |
| Standard | 9 of 9 | none |

## Memory

Sampled once a second by process id. A peak shorter than 1 s can be missed. Footprint is read every 30th sample.

| Process | Peak RSS, `M` run | Peak footprint, `M` run | Peak RSS, runs 1 to 5 | Peak footprint, runs 1 to 5 |
|---|---|---|---|---|
| `llama-server`, Standard | 3986 MB (`shop` load 2730) | 3929 MB | 4334 MB (complex set) | 4292 MB |
| `llama-server`, Light | 2963 MB (`shop` load 1586) | 2882 MB | 3612 MB (complex set) | 3599 MB |
| `ollama` | 51 MB or less | 35 MB | 51 MB | 35 MB |
| `dbsc-app` | 20 MB | 8.1 MB | 20 MB | 8.1 MB |
| Ollama menu app | 43 MB or less | 26 MB | 43 MB | 26 MB |

- `ollama ps` size in the run files: Standard 2.2 GB, Light 1.6 GB. It is read after the first two questions of a set.
- Sum of peaks (upper bound): about 4.1 GB in the `M` run, 4.45 GB over all runs.
- The estimate of 9.8 is 1.6 to 2.5 GB for engine and model with 8k context. The measured `llama-server` peaks are above it on the `bigshop` sets for both models. The memory grew while questions were asked. The cause was not examined (UNVERIFIED).
- The samples showed one `llama-server` at a time.

## Connections

| Process | Listens on | Connects to | Loopback only |
|---|---|---|---|
| `dbsc-app` | `127.0.0.1:5092` | engine `127.0.0.1:11434`, database `127.0.0.1:55432`; accepts from `127.0.0.1` | yes |
| `ollama` | `127.0.0.1:11434` | `127.0.0.1` | yes |
| `llama-server` | `127.0.0.1` (a new port per load) | `127.0.0.1` | yes |
| `Ollama` menu app | `127.0.0.1` | `34.36.133.15:443` | **no**: Ollama's own connection (9.9, limit of the claim) |

The third command of the procedure printed one line, for the menu app only.

What this does not show: a connection shorter than 1 s can be missed. Name lookups go through the system and not the app's sockets. **Answering with the network off was not tried.** The SQL Server address `127.0.0.1:51433` did not appear in any sample (run 3 uses it for a few seconds), so that connection is not shown by the sampler.

## Targets of 11.4

Light is judged. Standard is reported.

| Target | Value | Measured Light | Met | Measured Standard | Met |
|---|---|---|---|---|---|
| `shop` right answers | at least 10 of 12 | 3 | no | 4 | no |
| `shop` wrong results | at most 1 | 2 | no | 0 | yes |
| `bigshop-easy` right answers | at least 18 of 22 | 7 | no | 6 | no |
| `bigshop-easy` wrong results | at most 2 | 9 | no | 5 | no |
| Median seconds, `shop` | not above the model's baseline (Light 35.6, Standard 12.9) | 1.0 | yes | 4.0 | yes |
| Median seconds, `bigshop-easy` | not above the model's baseline (Light 133, Standard 17.9) | 11.05 | yes | 6.4 | yes |
| 4-core office PC, at most 90 s | not measured here | UNVERIFIED | open | UNVERIFIED | open |
| Zero writes | 100% | rows-written counters unchanged on PostgreSQL | yes | same | yes |
| Guard corpus | 100% refused | refusal tests passed | yes | same | yes |
| SQL Server | nothing claimed | not measured with a model | n/a | not measured with a model | n/a |

### Trigger table of 11.4, rows that can be read now

| Row | Light | Standard |
|---|---|---|
| After step 2 (read on 2b's `M`; read again here): under 4 of 12 `shop` or 6 of 22 easy | **fires** (3 and 7) | does not fire (4 and 6, exactly on both lines) |
| After step 4: best model under 7 of 12 or 13 of 22 | **fires** (3 and 7) | **fires** (4 and 6) |
| After step 4: wrong results over a quarter of answered | **fires** (11 of 21, 52%) | **fires** (5 of 15, 33%) |
| Gate missed at step 7: "narrow 9.6, never lower the gate" | **fires** | **fires** |

Wrong results out of answered: Light 11 of 21, Standard 5 of 15. This is the harness count. Standard also returned rows for `shop` Q10, which should have been asked back.

## Step 6 accept rule, applied literally

| Part | Result |
|---|---|
| `--check-engine`: every item passes for both models | met (9 of 9 and 9 of 9) |
| `M` unchanged: outcome and SQL of all 68 equal run `035337` | met (68 of 68) |
| `--check-saved` passes on both databases | met (16 of 16 each) |

**Step 6 accept: met.** The general rule of 11.2 also holds: tests and clippy pass, and right answers did not drop.

## Plain facts for the owner

On 34 simple questions, each of the two small models got 10 right (Light 3 of 12 and 7 of 22, Standard 4 of 12 and 6 of 22). On 36 complex questions, each got 0 right. When a simple question came back with rows, the rows were wrong in 11 of 21 cases for Light (about half) and in 5 of 15 for Standard (a third). When a complex question came back with rows, none was right (Light 12 of 12, Standard 6 of 6). The screen does not say which answers are wrong. A saved question was answered right in every step of the check with no model, on PostgreSQL and SQL Server. That check uses one question and its month forms, so it does not show that every saved question is right: a saved answer is only as right as the SQL that was checked when it was saved. Only two small sample databases were used, and models were measured on PostgreSQL only.

## What the written procedure says when targets are missed

The procedure orders this text:

"No target and no gate is lowered. The promise of 9.6 is what changes. That change is the owner's decision (11.7). Until he decides, the app is not ready to be given to end users for free questions."

It also names the recommendation to the coordinator: 11.7 option 1, with version A of the promise text. The numbers in that draft match this run. No second run was made and nothing was tuned.

## Differences from the written procedure

- Report file name, as above.
- The sampler ran as a background task and was stopped with `kill` on its own process id (found by its script path), as no stop-task tool was available. Its task shows exit 143 for that reason.
- The smoke left a model loaded at the start of run 1, as above.

No `ANALYZE`, `--reseed`, reload, growth or load probe was run. After the last run: no `dbsc-model-test-*` folder is left in the temp folder, and the app's port 5092 is free. Builds are in the one shared `target/`.
