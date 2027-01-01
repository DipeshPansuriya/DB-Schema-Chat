# Phase 2 step 1: before run on `bigshop-easy`

2026-12-30, database builder. Both small local models on the current code, before any change (PLAN.md 11.3 step 1, "Before").

**Result:** `bigshop-easy` before is Standard 0 of 22, Light 3 of 22. All 22 questions are `scope: promised`. 35 of the 44 answers gave no SQL at all.

## Command and settings

```
./model-test.command --seed-only
./model-test.command qwen35-2b qwen25coder-15b --set bigshop-easy --max-output 512 --commit HEAD
```

Both exit 0. HEAD was `a70882a` (code as `dd88aae`). CPU only, GPU layers 0, 4 threads, context 8192, temperature 0, thinking off, max output 512, 1 repair, value sharing on, time limit 180 s, no question limit. Ollama 0.40.26; digests `1e2d21a4f03a` (Standard) and `d7372fd82851` (Light). Workspace: 69 tables, 103 joins.

## Machine state and data

| Item | Before | After |
|---|---|---|
| `cargo` / `rustc` processes | 0 / 0 | 0 / 0 |
| Load average (1, 5, 15 min) | 1.92, 2.30, 3.16 (22:31) | 5.75, 5.28, 4.42 (22:40, the run itself) |
| Ollama models loaded | none | `qwen2.5-coder:1.5b` (10 min keep-alive) |

Not fully idle: a VS Code renderer process (not mine) used about one core just before the run.

| Database | Tables | Rows | Note |
|---|---|---|---|
| `shop` | 5 | 3,780 | no reseed |
| `bigshop` | 69 | 170,177 | matches `samples/bigshop/counts.tsv`; no reseed |

The seed step prints no counts. They were read with the harness's own `counts()` function, the same query the seed check sends.

Run time: 22:31:09 to 22:40:06, about 9 minutes, build included.

## Per model

`shop` numbers are from `rust-port-after-fix-round.md` (same code, same settings), not run again.

| Model | Set | Promised-correct | Wrong | Asked back | Cannot | Failed (cut off or unusable) | Median seconds |
|---|---|---|---|---|---|---|---|
| Standard `qwen3.5:2b` | `bigshop-easy` | 0 of 22 | 0 | 16 | 1 (E15) | 5 | 11.2 |
| Standard `qwen3.5:2b` | `shop` | 0 of 12 | 0 | 11 | 1 | 0 | 6.6 |
| Light `qwen2.5-coder:1.5b` | `bigshop-easy` | 3 of 22 (E4, E8, E17) | 6 | 0 | 0 | 13 | 11.9 |
| Light `qwen2.5-coder:1.5b` | `shop` | 2 of 12 | 0 | 0 | 0 | 10 | 6.7 |

On `bigshop-easy`: no guard refusal, no database error, no timeout, no prompt too big, no repair used. Prompt tokens per finished call: median 5,345 (Standard) and 5,169 (Light) of 8,192.

## Per question

"Would step 1 change it" means only: no SQL was produced, so a SQL-only reply form could change the outcome. It does not mean the answer would be right. The full question, options and SQL are in the result file.

| Q | Standard | Would step 1 change it | Light | Would step 1 change it |
|---|---|---|---|---|
| E1 | Asked back: "Which date column should I use to determine if a customer is currently active? Please choose one of the ..." (32.7 s) | Yes, plausibly (no SQL) | Wrong: no `is_del='N'` filter; 4 rows as expected, values differ (33.5 s) | No (SQL produced, wrong) |
| E2 | Asked back: "Please confirm the exact date format used for employee termination dates in your database. Are you looking ..." (11.4 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (11.9 s) | Yes, plausibly (no SQL) |
| E3 | Asked back: "Are you sure you want to ignore any brands that have no products assigned to them? Or do you want to include ..." (9.2 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (11.8 s) | Yes, plausibly (no SQL) |
| E4 | Asked back: "Are you asking for warehouses that have no active status (is_actv != 'Y'), or do you also want to see the ..." (11.3 s) | Yes, plausibly (no SQL) | Correct (4.0 s) | Already right |
| E5 | Asked back: "Are you looking for a count of all active orders (status C or S) in 2026, or only those with status ..." (10.9 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (12.0 s) | Yes, plausibly (no SQL) |
| E6 | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (15.3 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (11.9 s) | Yes, plausibly (no SQL) |
| E7 | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (15.3 s) | Yes, plausibly (no SQL) | Wrong: selects channel names only, no order count (7.0 s) | No (SQL produced, wrong) |
| E8 | Asked back: "Are the 'from' and 'to' dates in the leave requests meant to be the request period (start to end), or is ..." (12.0 s) | Yes, plausibly (no SQL) | Correct (3.9 s) | Already right |
| E9 | Asked back: "Could you please confirm which date column (frm_dt or to_dt) marks the start of the leave, and whether the ..." (10.8 s) | Yes, plausibly (no SQL) | Wrong: filters `frm_dt <= '2026-12-30'`, not leave starting in 2026 (5.5 s) | No (SQL produced, wrong) |
| E10 | Asked back: "Which date column in the `emp_sal_hist` table represents 'today' (2026-12-30), and should we include ..." (10.9 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (11.9 s) | Yes, plausibly (no SQL) |
| E11 | Asked back: "Do you know the exact date of today's report? If so, please provide it. Otherwise, I will assume today's date ..." (11.0 s) | Yes, plausibly (no SQL) | Wrong: no `is_del='N'`, adds `hire_dt <= today`; 14 rows as expected, values differ (6.9 s) | No (SQL produced, wrong) |
| E12 | Asked back: "Which date column should be used to determine the current stock levels for the warehouse product table? ..." (9.8 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (12.1 s) | Yes, plausibly (no SQL) |
| E13 | Asked back: "Do you want the total number of stock movements in 2026 regardless of type, or do you need separate counts ..." (11.3 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (12.1 s) | Yes, plausibly (no SQL) |
| E14 | Asked back: "Are you looking for the total count of all support tickets opened in 2026, or do you need a breakdown by ..." (11.2 s) | Yes, plausibly (no SQL) | Wrong: joins `sla_pol` (not needed), no `is_del='N'`, upper date 2026-12-30 (11.7 s) | No (SQL produced, wrong) |
| E15 | Said cannot (wrongly): "The query cannot be generated because the `tkt_sts_hist` table contains only change history (timestamps and ..." (10.5 s) | Yes, plausibly (no SQL) | Wrong: joins `tkt_sts_hist`, `chg_at > '2026-12-30'`, no status name; 0 rows, 2 expected (6.7 s) | No (SQL produced, wrong) |
| E16 | Asked back: "Should I include customers with an empty credit limit (`cr_lmt` = '') in the average calculation, or should I ..." (10.5 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (12.1 s) | Yes, plausibly (no SQL) |
| E17 | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (14.8 s) | Yes, plausibly (no SQL) | Correct (5.6 s) | Already right |
| E18 | Asked back: "Should I count only the suppliers marked as 'active' in the system, or include all suppliers regardless of ..." (10.3 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (11.8 s) | Yes, plausibly (no SQL) |
| E19 | Asked back: "Which column should I use to determine if a purchase order is dated in 2026? Is it the `po_dt` field, or ..." (11.2 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (12.1 s) | Yes, plausibly (no SQL) |
| E20 | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (15.2 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (12.2 s) | Yes, plausibly (no SQL) |
| E21 | Asked back: "Do you want to include both received ('rcv_qty') and rejected ('rej_qty') quantities, or only received ..." (10.2 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (12.0 s) | Yes, plausibly (no SQL) |
| E22 | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (15.2 s) | Yes, plausibly (no SQL) | Cut off at the 512-token limit (HTTP 502 `MODEL_ERROR`) (12.4 s) | Yes, plausibly (no SQL) |

The notes on wrong answers compare the model's SQL with the reference SQL in `samples/bigshop/questions-easy.md`. No statement was run to check which difference causes the wrong rows.

| Totals (44 answers) | Standard | Light | Step 1 |
|---|---|---|---|
| No SQL: asked back | 16 | 0 | plausibly changes |
| No SQL: cut off | 5 | 13 | plausibly changes |
| No SQL: said cannot | 1 | 0 | plausibly changes |
| SQL, wrong result | 0 | 6 | does not by itself |
| Correct | 0 | 3 | already right |

## Not known from these files (UNVERIFIED)

- What a cut-off reply contained, and in which field it looped: the result file keeps only the error message.
- The older `bigshop-easy` run (`local-models-run-20261230-140926-bigshop-easy`) used 6 questions, max output 2048 and sharing off. It is not comparable.
- `bigshop-hard` and SQL Server: not run.

## Result files

- `docs/analysis/local-models-run-20261230-223109-bigshop-easy-o512.json`
- `docs/analysis/local-models-run-20261230-223109-bigshop-easy-o512.md`

`samples/model_test.py` was not changed. The harness stopped its app and removed its temp folder.
