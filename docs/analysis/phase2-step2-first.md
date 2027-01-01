# Phase 2 step 2, first commit: send fewer tables, measured

2026-12-31, database builder. Both small local models on a fresh baseline and on the first step 2 commit. Plan: PLAN.md 11.2 and 11.3 step 2. Before: [phase2-step1b-after.md](phase2-step1b-after.md). No Rust, `models.json` or PLAN change.

**Result:** right answers go from 15 to 19 of 68. All 4 new right answers are Standard on `bigshop-easy` (2 to 6 of 22). Light stays at 6 of 22. No right answer was lost. The median prompt on `bigshop-easy` falls from about 5,100 to about 1,400 tokens. The step 2 accept rule passes. The 11.2 test rule does not: one unit test of this commit fails.

## Harness change

Commit `877242e`, `samples/model_test.py` only. The app reports its defaults: `GET /ai/options` returns `defaults.maxRepairs`. Without a flag the harness now sends that value. `--max-repairs N` (0 to 3) overrides it. The run file and the engine check report record the value sent. No fixed number is left. The engine check now builds its report after the app starts. The engine check and the flag override were not run (UNVERIFIED). `--help` lists the flag.

## Commands, settings, machine

```
./model-test.command --check-references
# once per commit: a smoke (its two result files deleted), then the measured run
./model-test.command qwen25coder-15b --set shop --limit 1 --max-output 512 --commit <hash>
./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit <hash>
```

Commits: baseline `a9368fd` (step 1b A kept, B reverted, whole schema sent), step 2 `dc2ce3d` (strict narrowing). One run at a time. No repair flag was given. Both run files say `max_repairs` 0, and no answer used a repair.

CPU only, GPU layers 0, 4 threads, context 8192, temperature 0, thinking off, max output 512, **0 repairs**, value sharing on, time limit 180 s. Ollama 0.40.26, the same two models (Standard `qwen3.5:2b-q4_K_M` `1e2d21a4f03a`, Light `qwen2.5-coder:1.5b` `d7372fd82851`). Nothing pulled. Databases not reseeded. `--check-references` (run at `877242e`, exit 0): `shop` 11 of 11 and `bigshop-easy` 22 of 22 run through the app. `bigshop-hard` 32 of 36 (recursive queries blocked, not measured here).

| Run | Time | Exit (smoke, run) | `cargo`/`rustc` before, after | Load average before | Load average after |
|---|---|---|---|---|---|
| baseline `a9368fd` | 00:52:51 to 00:58:11 (5.3 min) | 0, 0 | 0/0, 0/0 | 3.96, 3.88, 6.16 | 6.34, 5.75, 6.37 |
| step 2 `dc2ce3d` | 00:58:29 to 01:04:04 (5.6 min) | 0, 0 | 0/0, 0/0 | 6.37, 5.78, 6.36 | 6.66, 6.30, 6.42 |

No other build ran. The machine was much quieter than in the step 1b runs, so seconds are not comparable with that report. Both runs are on the same date (2026-12-31).

## Per commit, model and set

All 34 questions are `scope: promised`. "Not asked" is `no-clarify`: the app should have asked and returned rows (`shop` Q10, Q11; cannot pass before step 3). "Refused" is the guard. "Failed" is cut off, unreadable, timeout or too big. Tokens are `details.promptTokens`. Tables is the median `details.tableCount`.

| Commit | Model | Set | Promised-correct | Wrong rows | Not asked | Asked or clarify | Cannot | Refused | Database error | Failed | Median s | Median tokens | Largest tokens | Median tables |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `a9368fd` | Standard | `shop` | 4 of 12 | 0 | 1 | 0 | 0 | 3 | 4 | 0 | 4.1 | 636 | 650 | 6 |
| `a9368fd` | Standard | `bigshop-easy` | 2 of 22 | 8 | 0 | 0 | 0 | 8 | 4 | 0 | 6.6 | 5,228 | 5,245 | 69 |
| `a9368fd` | Light | `shop` | 3 of 12 | 2 | 0 | 0 | 0 | 6 | 1 | 0 | 1.1 | 606 | 620 | 6 |
| `a9368fd` | Light | `bigshop-easy` | 6 of 22 | 8 | 0 | 0 | 0 | 6 | 2 | 0 | 2.0 | 5,057 | 5,074 | 69 |
| `dc2ce3d` | Standard | `shop` | 4 of 12 | 0 | 1 | 0 | 0 | 3 | 4 | 0 | 4.1 | 636 | 650 | 6 |
| `dc2ce3d` | Standard | `bigshop-easy` | 6 of 22 | 5 | 0 | 0 | 0 | 3 | 8 | 0 | 6.5 | 1,426 | 1,880 | 9.5 |
| `dc2ce3d` | Light | `shop` | 3 of 12 | 2 | 0 | 0 | 0 | 6 | 1 | 0 | 1.0 | 606 | 620 | 6 |
| `dc2ce3d` | Light | `bigshop-easy` | 6 of 22 | 12 | 0 | 0 | 0 | 4 | 0 | 0 | 5.2 | 1,373 | 1,816 | 9.5 |

- `shop` is sent whole, as the plan says. All 24 SQL texts are the same in both commits.
- `bigshop-easy` sends 3 to 15 tables per question. The SQL text changed in 22 of 22 (Standard) and 19 of 22 (Light) answers.
- **The app never asked "What is this about?"** No answer of either run has status `clarify`.
- **Light got slower on `bigshop-easy`** (2.0 to 5.2 s) with a smaller prompt. Median prompt time rose from 0.4 s to 4.3 s. Likely reason: with the whole schema, the model reuses the same prompt start from one question to the next. A narrowed schema differs per question, so it is read again. This reason is not proven. Standard reads the whole prompt each time in both commits (5.2 and 5.5 s).
- Light has more wrong rows (8 to 12) and no database errors (2 to 0). A wrong result is harder for a user to notice than an error.

## Baseline against the expected numbers

Expected (not measured): Standard 4 of 12 and 3 of 22, Light 3 of 12 and 6 of 22. **Three of the four match. Standard `bigshop-easy` is 2, not 3.**

The question that differs is Standard E2. In the step 1b A run it was right without a repair (`... term_dt IS NULL AND is_del = 'N'`). Here the model left out `is_del = 'N'`.

The prompt was the same size (5,233 tokens, 17,358 characters), and between the two commits the only source change outside tests is the repair default. So this looks like run-to-run variation, although temperature is 0. Of 35 answers that had no repair in run A, 29 have the same SQL here. A likely cause is that the repair calls of run A changed what the model had cached (UNVERIFIED).

This matters for reading small differences: 1 or 2 answers can move without any change.

## Questions that changed between the commits

Right to not right: **none.** Light: no change in either direction. Not right to right (all Standard `bigshop-easy`):

| Question | `a9368fd` | `dc2ce3d` | Reason, from the raw SQL and error |
|---|---|---|---|
| E4 warehouses not active | wrong (`is_actv = 'Y'`) | right | the flag filter was reversed before; now `is_actv = 'N'` (10 tables) |
| E13 stock movements in 2026 by kind | refused (`DATE()` is not allowed) | right | now compares the date column directly. It has no upper date bound, which the data does not punish (9 tables) |
| E21 received and rejected in 2026 | database error (`rcv_qty` read from `grn_hdr`) | right | now joins `grn_hdr` to `grn_ln` (10 tables) |
| E22 top 5 customers by orders | database error (`cust_nm` with no join) | right | now joins `cust_mst` to `ord_hdr` (10 tables) |

The run files keep the table count, not the table names, so which tables were sent per question is not shown here. The commit message of `dc2ce3d` says every needed table is sent for all 22 easy and 12 `shop` questions (not re-run here).

## Accept rules, applied literally

| Check | Result |
|---|---|
| Step 2: `bigshop-easy` promised-correct not lower than the baseline, either model | **pass** (Standard 2 to 6, Light 6 to 6) |
| Step 2: median prompt tokens at most 3,000 | **pass** (1,426 and 1,373) |
| 11.2: no model on no set more than 1 below the baseline | **pass** (nothing lower) |
| 11.2: `cargo test` and `cargo clippy` pass | **not met.** The `dc2ce3d` commit message says 488 tests pass and 1 fails (`hard_questions_keep_their_tables`, hard 15 of 36, 34 needed). Neither command was run here |

So the measured rules of step 2 pass, and the commit is not accepted as a whole while that test fails. `bigshop-hard` was not measured.

## 11.4 trigger, "after step 2"

The rule: a model under 4 of 12 on `shop` or under 6 of 22 on `bigshop-easy`.

| Model | `shop` baseline, step 2 | easy baseline, step 2 | At `dc2ce3d` |
|---|---|---|---|
| Standard | 4, 4 | 2, 6 | not under: **does not fire** |
| Light | 3, 3 | 6, 6 | `shop` under: **fires** |

The plan's recommendation for one model under is to drop it as a choice. If Light is dropped, Standard moves first in `models.json`. Both models do not fire, so the other-model test of 11.7 Q1 is not triggered. Nothing was changed or done on this.

One run per commit. Standard's gain of 4 on easy is bigger than the variation seen above, but the sets are small.

## Result files

- `local-models-run-20261231-005252-shop-bigshop-easy-o512.json` and `.md` (baseline `a9368fd`)
- `local-models-run-20261231-005829-shop-bigshop-easy-o512.json` and `.md` (step 2 `dc2ce3d`)

The full SQL, reason and row counts of every answer are in the JSON files.

After the runs: no `dbsc-app` process, nothing listening on port 5092, no `dbsc-model-test-*` temp folder, one worktree. The builds used the shared `target/` (7.6 GB). Ollama keeps a model loaded for a few minutes. **The measurement window is closed.** A later, wider step 2 commit needs a new task.
