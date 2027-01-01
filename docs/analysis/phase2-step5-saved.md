# Phase 2 step 5: saved queries, proof and measurement

2026-12-31, app at commit `36a84f7`. Both parts of the step's accept rule that were measured here are met.

## Harness change

`samples/model_test.py` only, commit `82b1540`. New mode `./model-test.command --check-saved`. No real model: the stub engine of `--record-prompts` gives the SQL, and "no model call" means the stub got 0 requests during the ask. It runs on a fresh `shop` workspace on PostgreSQL and on SQL Server, with its own data folder, and stops at the first step that is not as written. Dates are counted by the harness from today. Reference rows are read straight in the database as `dbsc_ro` (`psql`; `sqlcmd` for SQL Server, password passed by environment). `--check-references` and the question runs are not changed. No new dependency.

Added to the plan's list: after the delete step the question is saved again, then both workspaces are asked with the stub stopped and its port closed. A question that is not saved is asked first, to show that the engine is really off.

The comment at the top of `model-test.command` does not list the new mode (not a file of this task).

## `--check-saved` output

Today 2026-12-31. Last month 2026-11-01 to 2026-11-30, this month 2026-12-01 to 2026-12-31, March 2026 = 2026-03-01 to 2026-03-31, last year 2025-01-01 to 2025-12-31.

Q = "How many orders were placed last month?". For every saved answer: model `saved`, the dates are in the shown SQL, the rows equal the reference query.

| Step | What | PostgreSQL | SQL Server |
|---|---|---|---|
| 1 | ask Q | ok, 1 stub call | ok, 1 stub call |
| 2 | save it | ok, id 1, period month | ok, id 2, period month |
| 3 | `  HOW MANY orders were placed, Last Month ` | ok, 0 calls, 2026-11, rows 82 = 82, 0.02 s | ok, 0 calls, 2026-11, rows 82 = 82, 0.01 s |
| 4a | "... in March 2026?" | ok, 0 calls, 2026-03, rows 87 = 87, 0.02 s | ok, 0 calls, 2026-03, rows 87 = 87, 0.02 s |
| 4b | "... this month?" | ok, 0 calls, 2026-12, rows 71 = 71, 0.02 s | ok, 0 calls, 2026-12, rows 71 = 71, 0.02 s |
| 5 | "... last year?" | ok, 1 call (another unit) | ok, 1 call (another unit) |
| 6a | exclude `o_dt`, ask Q | ok, 1 call | ok, 1 call |
| 6b | assumption and list | ok, see below | ok, see below |
| 7 | include `o_dt` again, ask Q | ok, `problem` null, 0 calls, rows 82 = 82, 0.02 s | ok, `problem` null, 0 calls, rows 82 = 82, 0.01 s |
| 8 | delete, ask Q | ok, 1 call | ok, 1 call |
| 9 | save again | ok, id 1, period month | ok, id 2, period month |
| 10 control | engine off, a question not saved | 502 `ENGINE_NOT_RUNNING` | 502 `ENGINE_NOT_RUNNING` |
| 10 | engine off, ask Q | ok, 0 calls, rows 82 = 82, **0.03 s** | ok, 0 calls, rows 82 = 82, **0.02 s** |

Step 6b, both databases: assumptions `["A saved query for this question no longer works."]`; `GET /examples` `problem`: "o_dt is not a known column here. Use a column of a table in this query, or name it in the inner query."

Last lines: `App stopped, temp folder removed: True`, `Saved questions check: every step as written on PostgreSQL and SQL Server.`

## Model run

`./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit 36a84f7`

- Settings: CPU, 4 threads, context 8192, temperature 0, repairs 0, sharing on, views on (1 on `shop`, 11 on `bigshop`, saved and confirmed). Ollama 0.40.26.
- One smoke before it (`qwen25coder-15b`, `shop`, 1 question: correct); its result files are deleted.
- Time: 03:53:36 to 04:01:21. Exit code 0.
- Load averages: before 4.25 2.97 2.70, after 5.09 5.36 4.17. `cargo` and `rustc` processes: 0 and 0 before, 0 and 0 after.
- Files: `local-models-run-20261231-035337-shop-bigshop-easy-o512.md` and `.json`.

| Model | `shop` right of 12 | `bigshop-easy` right of 22 |
|---|---|---|
| Standard (`qwen35-2b`) | 4 | 6 |
| Light (`qwen25coder-15b`) | 3 | 7 |

- `views_sent`: empty in all 68 answers.
- Against run `031025`: outcome and SQL text are the same in 68 of 68. No differing id. The one settings difference is views: off there, on here.

## Accept rule of step 5

| Part | Result |
|---|---|
| `M` without `--no-views`: `views_sent` empty everywhere, outcome and SQL equal run `031025` | met |
| `--check-saved` passes every step on both databases | met |

Not run here: `cargo test` and `cargo clippy` (11.2), the screen checks, and the security review.

## After the fix round

2026-12-31, commit checked: `b6b8acb`. Command: `./model-test.command --check-saved --commit b6b8acb`. No real model; stub engine only.

Changed in the check: the new explanation and assumption texts of a saved answer, `replaced` on every save, step 2b (the same question saved a second time) and step 11 (the audit list equals, line by line, the statements the check ran; none `running`). The steps and texts above are those of `36a84f7`.

| Step | What | PostgreSQL | SQL Server |
|---|---|---|---|
| 1 | ask Q | ok, 1 stub call | ok, 1 stub call |
| 2 | save it | ok, id 1, month, `replaced` false | ok, id 2, month, `replaced` false |
| 2b | save the same question again | ok, `replaced` true, one row in the list | ok, `replaced` true, one row in the list |
| 3 | Q in other case and punctuation | ok, 0 calls, rows 82 = 82, 0.03 s | ok, 0 calls, rows 82 = 82, 0.02 s |
| 4a | "... in March 2026?" | ok, 0 calls, rows 87 = 87, 0.03 s | ok, 0 calls, rows 87 = 87, 0.02 s |
| 4b | "... this month?" | ok, 0 calls, rows 71 = 71, 0.03 s | ok, 0 calls, rows 71 = 71, 0.02 s |
| 5 | "... last year?" | ok, 1 call | ok, 1 call |
| 6a, 6b | exclude `o_dt`, ask Q | ok, 1 call, assumption and problem as above | ok, 1 call, assumption and problem as above |
| 7 | include `o_dt` again, ask Q | ok, 0 calls, rows 82 = 82, 0.02 s | ok, 0 calls, rows 82 = 82, 0.01 s |
| 8 | delete, ask Q | ok, 1 call | ok, 1 call |
| 9 | save again | ok, `replaced` false | ok, `replaced` false |
| 10 control | engine off, a question not saved | 502 `ENGINE_NOT_RUNNING` | 502 `ENGINE_NOT_RUNNING` |
| 10 | engine off, ask Q | ok, 0 calls, rows 82 = 82, **0.04 s** | ok, 0 calls, rows 82 = 82, **0.02 s** |
| 11 | audit list | ok, 13 lines for 13 statements, none `running` | ok, 13 lines for 13 statements, none `running` |

Every saved answer (steps 3, 4a, 4b, 7, 10) had the explanation `Saved answer from 31 Dec 2026. The question then was: How many orders were placed last month?` and the one assumption `Dates filled in: <first> to <last>. Nothing else in the query was updated.`

The 13 lines, per database: 4 model runs `allowed`, 3 save runs `allowed` (empty model), 5 saved runs `allowed`, 1 saved run `blocked` (step 6a).

Last lines: `App stopped, temp folder removed: True`, `Saved questions check: every step as written on PostgreSQL and SQL Server.`

Not covered by this check: the exact-words assumption (every saved row here is a month pattern) and the `cancelled` and `error` audit verdicts.

## After the later change

2026-12-31, commit checked: `b62c10e`. Command: `./model-test.command --check-saved --commit b62c10e`. Stub engine only, no real model.

- Changed in the check: the assumption of a pattern answer is now `Dates filled in: <first> to <last>. Nothing else in the query was updated. Check the SQL. Any other date value in it is as it was on 31 Dec 2026.` (`docs/API.md`, Asking).
- PostgreSQL: every step (1 to 11) ok. SQL Server: every step (1 to 11) ok. The step that hides `o_dt` behaved as before.
- Engine off, ask the saved question: 0 stub calls, rows 82 = 82, 0.04 s on PostgreSQL, 0.02 s on SQL Server.
- Not covered by this check: 409 `STALE` for a workspace changed during a waiting question, and the new "to date" phrases.
