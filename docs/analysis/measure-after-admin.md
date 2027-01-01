# Measurement after the admin part and the security fixes

2026-12-31. Measurement and report only. No code, `models.json`, PLAN or harness file was changed. All runs built commit `8436675`.

**Result:** **20 of 68** right, and **68 of 68** questions have the same outcome and the same SQL as run `074054` (`7688c7d`). One run was enough. PLAN 12.6 holds for this comparison. Both checks are as expected.

## Commands

| Command | Time | Load averages before / after | Exit |
|---|---|---|---|
| `./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit 8436675` | 14:05 to 14:13:25 | 1.25 2.21 3.25 (read just before) / 5.54 4.83 4.20 | 0 |
| `./model-test.command --check-references --commit 8436675` | 14:13:36 to 14:13:52 | 4.84 4.70 4.16 / 4.51 4.64 4.15 | 0 |
| `./model-test.command --check-saved --commit 8436675` | 14:13:56 to 14:14:08 | 4.51 4.64 4.15 / 5.01 4.74 4.19 | 0 |

The harness signed in and reached the app without any change (it already sends the sign-in key).

Run files: `local-models-run-20261231-140553-shop-bigshop-easy-o512.md` and `.json`. The two checks write no result file; their lines are quoted below.

## The two built-in models

| Model | Set | Right | Wrong rows | Refused | Database error | Failed | Should have asked, did not | Median s |
|---|---|---|---|---|---|---|---|---|
| Standard | `shop`, 12 | 4 | 0 | 3 | 4 | 0 | 1 | 4.1 |
| Standard | `bigshop-easy`, 22 | 6 | 5 | 3 | 8 | 0 | 0 | 6.2 |
| Light | `shop`, 12 | 3 | 2 | 6 | 1 | 0 | 0 | 0.9 |
| Light | `bigshop-easy`, 22 | 7 | 9 | 5 | 1 | 0 | 0 | 10.7 |

Total right: **20 of 68** (Standard 10 of 34, Light 10 of 34).

## Against run `074054`

- Outcome: 68 of 68 the same. SQL text: 68 of 68 the same.
- Also the same for every question: returned row counts, reason text, explanation, assumptions, views sent, prompt tokens per call, asked back, repairs.
- Same model digests (`1e2d21a4f03a`, `d7372fd82851`), Ollama 0.40.26, settings and view files (sha256).
- Differences: start time, commit, seconds, and one run note: `qwen2.5-coder:1.5b` was already loaded in Ollama at the start (1.4 GB, 100% GPU, not loaded by this task). During the sets `ollama ps` shows 100% CPU for both models.

## `--check-references`

`shop` 11 of 11, `bigshop-easy` 22 of 22, `bigshop-hard` 32 of 36, `shop` on SQL Server 11 of 11. Refused: R1, R2, R3, S2 only, all "Recursive queries are not allowed. Write it without recursion, for a calendar with generate_series."

## `--check-saved`

"Saved questions check: every step as written on PostgreSQL and SQL Server." Steps 1 to 11 are `ok` on both. Saved answers made 0 stub calls; rows equal the reference (82, 87, 71). With the engine off a new question gives 502 `ENGINE_NOT_RUNNING`. Audit: 13 lines for 13 statements, none running, on both.

## Not done

- `cargo test` and `cargo clippy` were not run: UNVERIFIED.
- `bigshop-hard` was not run with a model.
- Speed is not compared: load on this Mac differed.
- No statement of my own was sent to the sample servers, and no container was started, stopped or changed.
- No `dbsc-model-test-*` folder is left in the temp folder.
