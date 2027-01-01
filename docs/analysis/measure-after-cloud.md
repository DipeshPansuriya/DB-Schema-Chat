# Local measurement after the cloud part

2026-12-31. Measurement and report only. No code, `models.json`, PLAN or harness file was changed. Both runs built commit `b1433ed`.

**Result:** the local path did not change. **20 of 68** right, and **68 of 68** questions have the same outcome class and the same SQL as run `140553` (commit `8436675`). There is no difference to list. No cloud model was measured.

## Commands

| Command | Time | Load averages before / after | Exit |
|---|---|---|---|
| `./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit b1433ed` | 15:21 to 15:30:13 | 5.43 6.54 7.23 / 7.54 7.25 7.32 | 0 |
| `./model-test.command --check-saved --commit b1433ed` | 15:30 to 15:30:36 | 7.24 7.19 7.30 / 7.18 7.18 7.29 | 0 |

Run files: `local-models-run-20261231-152133-shop-bigshop-easy-o512.md` and `.json`. The saved-questions check writes no result file.

## Numbers

| Model | `shop`, 12 | `bigshop-easy`, 22 | Total, 34 |
|---|---|---|---|
| Standard (`qwen35-2b`) | 4 | 6 | 10 |
| Light (`qwen25coder-15b`) | 3 | 7 | 10 |

Total right: **20 of 68**.

## Against run `140553`

Compared question by question (model, set, question id) from the two JSON files.

- Same 68 questions. Outcome class: 68 of 68 the same. SQL text: 68 of 68 the same.
- Every other field of each question record is the same, except `seconds` (66 questions) and the timing values inside `details` (`modelMs`, `promptMs`, `outputMs`, `dbMs`, `loadMs`).
- Same model digests (`1e2d21a4f03a`, `d7372fd82851`), Ollama 0.40.26, settings and view files (sha256).
- Other differences: start time, commit, and the old run's note that one model was already loaded at its start (the new run has no note).

## `--check-saved`

"Saved questions check: every step as written on PostgreSQL and SQL Server." Steps 1 to 11 are `ok` on both, against the stub engine. Saved answers made 0 stub calls; rows equal the reference (82, 87, 71). With the engine off a new question gives 502 `ENGINE_NOT_RUNNING`. Audit: 13 lines for 13 statements, none running, on both.

## Not measured, not done

- No cloud model: no `--cloud` run, no key, no provider call.
- `bigshop-hard` was not run.
- `--check-references`, `cargo test` and `cargo clippy` were not run: UNVERIFIED.
- Speed is not compared: the load on this Mac differed, and another agent was running screen checks against a fake app.
- `bigshop` was not reseeded. No statement of my own was sent to the sample servers, and no container was started, stopped or changed.
- No `dbsc-model-test-*` folder is left in the temp folder. The builds used the project's own `target/`, as the harness always does.

## Repeated at 0bc1177

Reason: `81d7555` (`crates/dbsc-web/src/ask.rs`) and `0bc1177` (`web/app.js`) landed after the run above. Both sample containers were healthy. Local models only.

| Command | Time | Load averages before / after | Exit |
|---|---|---|---|
| `./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit 0bc1177` | 15:52:48 to 16:01:08 | 3.19 3.57 4.35 / 16.35 8.72 6.39 | 0 |
| `./model-test.command --check-saved --commit 0bc1177` | 16:01:21 to 16:01:37 | 15.04 8.69 6.41 / 13.72 8.81 6.50 | 0 |

Run files: `local-models-run-20261231-155248-shop-bigshop-easy-o512.md` and `.json`.

| Model | `shop`, 12 | `bigshop-easy`, 22 | Total, 34 |
|---|---|---|---|
| Standard (`qwen35-2b`) | 4 | 6 | 10 |
| Light (`qwen25coder-15b`) | 3 | 7 | 10 |

Total right: **20 of 68**. Outcomes: correct 20, blocked 17, wrong 16, db_error 14, no-clarify 1.

Against run `152133`, question by question (model, set, question id):

- Same 68 questions. Outcome 68 of 68 the same. SQL text 68 of 68 the same. Every other field of each question record is the same apart from the timing values.
- The only other differences: start time, commit, and view check times (`v_invoice_balances`, 0.04 s before, 0.03 s now).

`--check-saved`: "Saved questions check: every step as written on PostgreSQL and SQL Server." Same as above: every step `ok` on both, 13 audit lines for 13 statements.

Not done: no cloud model, no key, no provider call. `bigshop-hard`, `--check-references`, `cargo test` and `cargo clippy` were not run (UNVERIFIED). Speed is not compared. No container was started, stopped or changed, and no statement of my own was sent to the sample servers.
