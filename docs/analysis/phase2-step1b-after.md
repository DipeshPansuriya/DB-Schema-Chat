# Phase 2 step 1b: prompt corrections measured

2026-12-30 to 2026-12-31, database builder. Both small local models on the baseline, change A and change B. Plan: PLAN.md 11.2 and 11.3 step 1b. Before: [phase2-step1-after.md](phase2-step1-after.md). No code, `models.json` or PLAN change.

**Result:** A adds 2 right answers (15 to 17 of 68) and ends the stray dates of Standard. B gives them back (17 to 15). Against the run before it (A), B fails the keep rule. Against the baseline, B passes. **The step is not met:** Light has 9 of 34, 11 are needed. Repairs ended right in 2 of 97 tries.

## Commands, settings, machine

```
./model-test.command --check-references
# once per commit: a smoke (its two result files deleted), then the measured run
./model-test.command qwen25coder-15b --set shop --limit 1 --max-output 512 --commit <hash>
./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit <hash>
```

Commits: baseline `addd3d8`, A `4162564`, B `84436c9`. One run at a time. All runs and smokes exit 0. CPU only, GPU layers 0, 4 threads, context 8192, temperature 0, thinking off, max output 512, 1 repair, value sharing on, time limit 180 s. Ollama 0.40.26, the same two models (Standard `qwen3.5:2b-q4_K_M` `1e2d21a4f03a`, Light `qwen2.5-coder:1.5b` `d7372fd82851`). Nothing pulled. Databases not reseeded. `--check-references`: `shop` 11 of 11 and `bigshop-easy` 22 of 22 run through the app (`bigshop-hard` 32 of 36, recursive queries blocked, not measured here).

| Run | Time | `cargo`/`rustc` before, after | Load average before | Load average after |
|---|---|---|---|---|
| baseline `addd3d8` | 23:54:50 to 00:04:56 (10.1 min) | 0/0, 0/0 | 6.21, 9.97, 9.79 | 29.88, 22.92, 16.16 |
| A `4162564` | 00:08:34 to 00:17:38 (9.1 min) | 0/0, 0/0 | 3.87, 13.25, 13.55 | 9.72, 14.76, 14.98 |
| B `84436c9` | 00:18:03 to 00:26:23 (8.3 min) | 0/0, 0/0 | 13.51, 15.29, 15.17 | 8.88, 10.99, 13.17 |

- **The machine was not quiet.** Load was higher than in the step 1 runs (3 to 6). Before the first run a VS Code renderer, a virtual machine and another app's `dev-api` process were among the busiest. None of them is mine. Treat seconds as rough.
- **Midnight fell inside the baseline run.** The app sends the local date. Standard up to about `bigshop-easy` E14 and all Light `shop` got `2026-12-30`. Later questions got `2026-12-31`. A and B ran fully on `2026-12-31`, the last day of the year. No right or wrong result changed because of it, as far as the SQL shows.
- The sample database runs on UTC. Its `CURRENT_DATE` was still `2026-12-30` while the app said `2026-12-31`.

## Per commit, model and set

All 34 questions are `scope: promised`. "Not asked" is `no-clarify`: the app should have asked and returned rows (`shop` Q10, Q11; cannot pass before step 3). "Refused" is the guard. "Failed" is cut off, unreadable, timeout or too big.

| Run | Model | Set | Promised-correct | Wrong rows | Not asked | Asked | Cannot | Refused | Database error | Failed | Median s | Repairs used | Ended right |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| baseline | Standard | `shop` | 4 of 12 | 3 | 0 | 0 | 0 | 2 | 3 | 0 | 6.6 | 6 | 1 |
| baseline | Standard | `bigshop-easy` | 2 of 22 | 10 | 0 | 0 | 0 | 8 | 2 | 0 | 10.4 | 11 | 0 |
| baseline | Light | `shop` | 3 of 12 | 2 | 0 | 0 | 0 | 6 | 1 | 0 | 3.2 | 7 | 0 |
| baseline | Light | `bigshop-easy` | 6 of 22 | 10 | 0 | 0 | 0 | 4 | 2 | 0 | 4.9 | 7 | 0 |
| A | Standard | `shop` | 4 of 12 | 1 | 1 | 0 | 0 | 3 | 3 | 0 | 11.4 | 7 | 0 |
| A | Standard | `bigshop-easy` | 4 of 22 | 11 | 0 | 0 | 0 | 5 | 2 | 0 | 7.3 | 11 | 1 |
| A | Light | `shop` | 3 of 12 | 2 | 0 | 0 | 0 | 6 | 1 | 0 | 3.1 | 7 | 0 |
| A | Light | `bigshop-easy` | 6 of 22 | 8 | 0 | 0 | 0 | 6 | 2 | 0 | 2.8 | 8 | 0 |
| B | Standard | `shop` | 3 of 12 | 5 | 2 | 0 | 0 | 1 | 1 | 0 | 7.4 | 4 | 0 |
| B | Standard | `bigshop-easy` | 3 of 22 | 10 | 0 | 0 | 0 | 5 | 4 | 0 | 7.2 | 13 | 0 |
| B | Light | `shop` | 3 of 12 | 2 | 0 | 0 | 1 | 4 | 2 | 0 | 2.5 | 7 | 0 |
| B | Light | `bigshop-easy` | 6 of 22 | 7 | 0 | 0 | 0 | 6 | 3 | 0 | 2.3 | 9 | 0 |

## Baseline against step 1

Same numbers: Standard 4 of 12 and 2 of 22, Light 3 of 12 and 6 of 22. **The same questions are right. No question flipped** between right and not right. Compared with the step 1 runs of the kept forms (`e1e302b` Standard, `0fdee2e` Light), 62 of 68 outcomes are the same and 52 of 68 SQL texts are the same when today's date is ignored. So the wording of wrong answers moves from run to run, and the score did not.

## Today's date where the question needs none

Counted from the final SQL: today's date written out, a December 2026 filter, `CURRENT_DATE` or `NOW()`. Not counted: `shop` Q10 and `bigshop-easy` E2, E10, E11 (they ask about today or last month), and `2026-12-31` as the end of a 2026 range. The first attempt of a repaired answer is not stored.

| Run | Standard | Light | Both |
|---|---|---|---|
| step 1 (same rule) | 17: Q4, Q5, Q6, Q8, Q11, Q12, E5, E6, E7, E8, E9, E12, E13, E14, E15, E19, E20 | 14: Q2, Q4, Q5, Q6, Q8, Q9, Q11, Q12, E1, E13, E14, E15, E16, E22 | 31 |
| baseline | 16: Q4, Q5, Q6, Q8, Q11, Q12, E5, E6, E7, E8, E9, E12, E13, E14, E20, E22 | 12: Q2, Q4, Q5, Q6, Q8, Q9, Q11, Q12, E1, E6, E13, E15 | 28 |
| A | 0 | 8: Q4, Q5, Q6, Q7, Q8, Q11, Q12, E15 | 8 |
| B | 0 | 5: Q4, Q5, Q6, Q7, Q11 | 5 |

- The step 1 row matches the plan's 31.
- A removes the line "Today is ..." and Standard stops adding dates. Light writes `CURRENT_DATE` or `NOW()` itself, as the plan expected.
- L:E22 counts in step 1 (`<= '2026-12-30'`) and not in the baseline (`<= '2026-12-31'`). Only the day changed.

## Needed `is_del` missing

Counted: the final SQL of a `bigshop-easy` question whose reference SQL has `is_del` (15 questions) has no `is_del`. For E22, which needs two, one is also missing. `shop` has no such column.

| Run | Standard | Light | Both |
|---|---|---|---|
| step 1 (same rule) | 4: E7, E10, E12, E22 | 11: E3, E5, E6, E7, E10, E11, E12, E16, E17, E18, E22 | 15 |
| baseline | 3: E7, E10, E12 | 12: E3, E5, E6, E7, E10, E11, E12, E14, E16, E17, E18, E22 | 15 |
| A | 4: E5, E7, E14, E22 | 14: E1, E3, E5, E6, E7, E10, E11, E12, E14, E15, E16, E17, E18, E22 | 18 |
| B | 5: E3, E7, E12, E14, E22 (one of two) | 12: E1, E3, E5, E6, E7, E10, E11, E12, E16, E17, E18, E22 | 17 |

The plan says Light 10 and Standard 4 for step 1. I get Light 11 by this rule. L:E5 reads the wrong table (`inv_hdr`) and may be the one the plan left out (UNVERIFIED). B1 ("Apply the business rules") did not clearly help: 17 against 18 is small, and the baseline has 15.

## Questions that changed

Right or not right only. Everything not listed stayed the same.

| Question | Baseline | A | B | What the SQL shows |
|---|---|---|---|---|
| S `bigshop-easy` E8 | wrong | right | right | the baseline added `to_dt >= today`; without the date line the filter is gone |
| S `bigshop-easy` E21 | database error | right (repaired) | wrong (repaired) | baseline read `shp_ln`. A, after the repair with the table list, joined `grn_hdr` and `grn_ln` correctly. B joined on `ln_no` in a sub-query and grouped by `ln_no` (4 rows, 1 expected) |
| L `shop` Q9 | wrong | right | right | the baseline kept payments since last month only; A has no date filter |
| L `shop` Q7 | right | wrong | wrong | "in March 2026": A and B filter last month with `CURRENT_DATE`. No repair. The reply does not show why |
| S `shop` Q7 | right (repaired) | right | wrong | B added a `UNION` with orders shipped in March 2026, a filter nobody asked for (B2 did not stop it) |

- Baseline to A: +3 (S:E8, S:E21, L:Q9), -1 (L:Q7). Net +2.
- A to B: +0, -2 (S:Q7, S:E21).
- Right in all three runs: S:Q1, Q3, Q9, E2, E17 and L:Q1, Q3, E2, E4, E8, E9, E12, E19.

## Accept rule, PLAN 11.3 step 1b

| Check | A against baseline (and step 1, same numbers) | B against A (the run before) | B against baseline (and step 1) |
|---|---|---|---|
| No model on no set more than 1 below | pass (nothing lower) | pass (Standard 4 to 3 and 4 to 3) | pass (Standard `shop` 4 to 3) |
| Four numbers together do not fall | pass, 15 to 17 | **fail, 17 to 15** | pass, 15 to 15 |
| **Result** | **keep A** | **do not keep B** | keep B |

- The plan's words are "the run before". For B that is A, so my literal reading is: **keep A, revert B and report it.** Against the baseline alone B would stay. The coordinator decides.
- **Step met** (Light at least 11 of 34): **no.** Light has 9 after A and 9 after B. By the plan: kept commits stay, no further wording round, the coordinator gets the raw replies, step 2 starts.
- **`max_repairs` line** (fewer than 3 repairs right with at least 15 tried): **it applies.** Baseline 1 of 31, A 1 of 33, B 0 of 33. By the plan `max_repairs` becomes 0 by default. Not changed by me.
- Drops and their reason: A to B, Standard `shop` Q7 (extra `UNION`) and `bigshop-easy` E21 (different wrong join after the repair).
- `cargo test` and `cargo clippy` (PLAN 11.2): not run in this measurement (UNVERIFIED here).

One run per commit. Differences of 1 or 2 answers are small for 68 questions.

## Result files

- `local-models-run-20261230-235450-shop-bigshop-easy-o512.json` and `.md` (baseline `addd3d8`)
- `local-models-run-20261231-000834-shop-bigshop-easy-o512.json` and `.md` (A `4162564`)
- `local-models-run-20261231-001804-shop-bigshop-easy-o512.json` and `.md` (B `84436c9`)

The full SQL, reason and row counts of every answer are in the JSON files.

After the runs: no `dbsc-app` process, nothing listening on port 5092, no `dbsc-model-test-*` temp folder, one worktree, no copy of the project. The builds used the shared `target/` (7.5 GB, the same size as before the first run). Ollama keeps a model loaded for a few minutes (its own keep-alive).
