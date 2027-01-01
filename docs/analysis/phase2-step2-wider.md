# Phase 2 step 2, wider narrowing: measured

2026-12-31, database builder. Both small local models on the wider step 2 variant, and the plan's ship rule. Plan: PLAN.md 11.2 and the step 2 amendment in 11.3. Before: [phase2-step2-first.md](phase2-step2-first.md). No Rust, `models.json`, PLAN or harness change.

Variants: **W** whole schema (`a9368fd`), **S** strict narrowing (`dc2ce3d`), **R** wider narrowing (`0e33f7e`).

**Result:** R passes rule 1 of "Which variant ships". The two-run sums and the single-run reading agree. The gain over W is small: 1 question per model per run. R is about 2 times (Standard) and 5.5 times (Light) slower than W per easy question in this harness. The 11.4 trigger fires for **both** models. Nothing was acted on.

## Commands, settings, machine

```
./model-test.command --check-references
# once per commit: a smoke (its two result files deleted)
./model-test.command qwen25coder-15b --set shop --limit 1 --max-output 512 --commit <hash>
# the measured runs, one at a time, in this order: R, W, R
./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit <hash>
```

No repair flag was given. All three new run files say `max_repairs` 0, and no answer used a repair. CPU only, GPU layers 0, 4 threads, context 8192, temperature 0, thinking off, max output 512, value sharing on, time limit 180 s. Ollama 0.40.26, Standard `qwen3.5:2b-q4_K_M` (`1e2d21a4f03a`), Light `qwen2.5-coder:1.5b` (`d7372fd82851`). Nothing pulled or installed.

`--check-references` (at `0e33f7e`, exit 0): `shop` 11 of 11 and `bigshop-easy` 22 of 22 run through the app. `bigshop-hard` 32 of 36 (four recursive queries blocked, not measured here). Databases not reseeded.

| Run | Time | Exit (smoke, run) | `cargo`/`rustc` before, after | Load average before | Load average after |
|---|---|---|---|---|---|
| R first | 01:12:24 to 01:22:12 (9.8 min) | 0, 0 | 0/0, 0/0 | 4.18, 3.78, 4.89 | 6.45, 6.06, 5.62 |
| W second | 01:24:18 to 01:29:27 (5.2 min) | 0, 0 | 0/0, 0/0 | 3.40, 4.77, 5.15 | 6.28, 5.68, 5.46 |
| R second | 01:32:04 to 01:41:51 (9.8 min) | none, 0 | 0/0, 0/0 | 2.41, 4.15, 4.86 | 6.33, 6.21, 5.71 |

The counts are taken at the start and end of a run, not during it. A plan-only commit of another task (`50e4b0b`, `docs/PLAN.md` only) landed at 01:18, during the first R run. It changes no code, and every run built the commit named with `--commit`.

## All five runs

W 00:52 and S 00:58 are the earlier runs. All 34 questions per model are `scope: promised`. "Not asked" is `no-clarify`. "Refused" is the guard. "Failed" is cut off, unreadable, timeout or too big. Times are medians. Tokens are `details.promptTokens`.

| Run | Model | Set | Right | Wrong rows | Not asked | Asked or clarify | Cannot | Refused | Database error | Failed | Median s | Median prompt ms | Median output ms | Median tokens | Largest tokens | Median tables |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| W 00:52 | Standard | `shop` | 4 of 12 | 0 | 1 | 0 | 0 | 3 | 4 | 0 | 4.1 | 2,886 | 1,250 | 636 | 650 | 6 |
| W 00:52 | Standard | `bigshop-easy` | 2 of 22 | 8 | 0 | 0 | 0 | 8 | 4 | 0 | 6.6 | 5,198 | 1,314 | 5,228 | 5,245 | 69 |
| W 00:52 | Light | `shop` | 3 of 12 | 2 | 0 | 0 | 0 | 6 | 1 | 0 | 1.1 | 92 | 915 | 606 | 620 | 6 |
| W 00:52 | Light | `bigshop-easy` | 6 of 22 | 8 | 0 | 0 | 0 | 6 | 2 | 0 | 2.0 | 424 | 1,458 | 5,057 | 5,074 | 69 |
| S 00:58 | Standard | `shop` | 4 of 12 | 0 | 1 | 0 | 0 | 3 | 4 | 0 | 4.1 | 2,766 | 1,208 | 636 | 650 | 6 |
| S 00:58 | Standard | `bigshop-easy` | 6 of 22 | 5 | 0 | 0 | 0 | 3 | 8 | 0 | 6.5 | 5,459 | 943 | 1,426 | 1,880 | 9.5 |
| S 00:58 | Light | `shop` | 3 of 12 | 2 | 0 | 0 | 0 | 6 | 1 | 0 | 1.0 | 84 | 838 | 606 | 620 | 6 |
| S 00:58 | Light | `bigshop-easy` | 6 of 22 | 12 | 0 | 0 | 0 | 4 | 0 | 0 | 5.2 | 4,300 | 905 | 1,372 | 1,816 | 9.5 |
| R first | Standard | `shop` | 4 of 12 | 0 | 1 | 0 | 0 | 3 | 4 | 0 | 4.0 | 2,828 | 1,222 | 636 | 650 | 6 |
| R first | Standard | `bigshop-easy` | 3 of 22 | 8 | 0 | 0 | 0 | 5 | 5 | 1 | 12.5 | 11,509 | 1,012 | 2,589 | 2,622 | 24 |
| R first | Light | `shop` | 3 of 12 | 2 | 0 | 0 | 0 | 6 | 1 | 0 | 1.0 | 87 | 834 | 606 | 620 | 6 |
| R first | Light | `bigshop-easy` | 7 of 22 | 9 | 0 | 0 | 0 | 5 | 1 | 0 | 11.1 | 10,078 | 984 | 2,504 | 2,535 | 24 |
| W second | Standard | `shop` | 4 of 12 | 0 | 1 | 0 | 0 | 3 | 4 | 0 | 4.0 | 2,756 | 1,185 | 636 | 650 | 6 |
| W second | Standard | `bigshop-easy` | 2 of 22 | 8 | 0 | 0 | 0 | 8 | 4 | 0 | 6.5 | 5,142 | 1,215 | 5,228 | 5,245 | 69 |
| W second | Light | `shop` | 3 of 12 | 2 | 0 | 0 | 0 | 6 | 1 | 0 | 1.0 | 84 | 828 | 606 | 620 | 6 |
| W second | Light | `bigshop-easy` | 6 of 22 | 8 | 0 | 0 | 0 | 6 | 2 | 0 | 1.9 | 426 | 1,448 | 5,057 | 5,074 | 69 |
| R second | Standard | `shop` | 4 of 12 | 0 | 1 | 0 | 0 | 3 | 4 | 0 | 4.0 | 2,760 | 1,191 | 636 | 650 | 6 |
| R second | Standard | `bigshop-easy` | 3 of 22 | 8 | 0 | 0 | 0 | 5 | 5 | 1 | 12.6 | 11,544 | 1,024 | 2,589 | 2,622 | 24 |
| R second | Light | `shop` | 3 of 12 | 2 | 0 | 0 | 0 | 6 | 1 | 0 | 1.0 | 83 | 814 | 606 | 620 | 6 |
| R second | Light | `bigshop-easy` | 7 of 22 | 9 | 0 | 0 | 0 | 5 | 1 | 0 | 11.1 | 10,085 | 993 | 2,504 | 2,535 | 24 |

- `shop` is sent whole by all three variants. All 24 `shop` SQL texts are the same in all five runs.
- No answer of any run has status `clarify`.
- R sends a median of 24 tables on easy (S 9.5, W 69). Median whole prompt: 8,899 characters (Standard) and 8,889 (Light), as recorded in `details.promptChars`.
- The one failed answer in each R run is Standard E19: the reply ran to the 512 token limit. Standard E19 did not fail this way on W or S (blocked, database error).

### R is slower than W, with half the prompt

| Easy, median seconds | W (two runs) | S | R (two runs) |
|---|---|---|---|
| Standard | 6.6, 6.5 | 6.5 | 12.5, 12.6 |
| Light | 2.0, 1.9 | 5.2 | 11.1, 11.1 |

Prompt time makes the difference. Likely reason: with the whole schema, each question starts with the same text, and Ollama reuses it. A narrowed schema differs per question and is read again. The timings fit this: a whole-schema prompt takes about 25 s at most (a first, cold read) and about 5.1 s (Standard) or 0.4 s (Light) at the median. R reads about 2,500 tokens in 10 to 11.5 s, near the cold read speed. Cache use itself was not observed (inferred).

This corrects one line of the earlier report: "Standard reads the whole prompt each time in both commits" is not right. Standard also reuses part of the whole-schema prompt.

The plan's rule 5 text expects a speed gain from fewer prompt tokens. That was not seen here: R is slower. This holds for one user asking one question after another with the model kept loaded. A first question after a model load was not measured apart.

## Run-to-run variation

| Pair | Same outcome | Same SQL text | Changed outcome |
|---|---|---|---|
| W 00:52 and W second | 68 of 68 | 68 of 68 | none |
| R first and R second | 68 of 68 | 68 of 68 | none |

So the two-run sums are two times the single run. The second run adds no new evidence about the size of a difference. It shows that the answers repeat when the same calls come in the same order. It does not show how stable they are after a different history. the earlier report saw different SQL for the same prompt after a run with repairs.

## Questions that differ on easy

Both R runs gave the same answers, so each line holds for both. The reasons are read from the raw SQL and error.

Right on S, not right on R (4, all Standard):

| Question | R outcome | Reason |
|---|---|---|
| E4 warehouses not active | wrong | flag reversed: `is_actv = 'Y'`, as on W |
| E13 stock movements in 2026 by kind | refused | three statements joined badly: a `;` before `UNION ALL`, so the SQL could not be read |
| E21 received and rejected in 2026 | database error | reads `grn_ln` alone, no date filter, and `GROUP BY 1` on an aggregate (42803) |
| E22 top 5 customers by orders | wrong | the deleted filter is on the customer (`c.is_del`), not on the order |

Right on R, not right on S or W (2):

| Question | R outcome | Reason |
|---|---|---|
| E14 tickets opened in 2026 by priority (Standard) | right | reads `tkt_hdr` alone with `is_del = 'N'`. S and W added a join and an open-only filter |
| E21 received and rejected in 2026 (Light) | right | joins `grn_hdr` to `grn_ln` with no grouping. S grouped by date; W read a `grn_dt` column that does not exist |

Right on W, not right on R: none.

## Ship rule, "Which variant ships"

Right answers on `bigshop-easy`, of 22 per run:

| Model | W two-run sum | R two-run sum | W 00:52 (single) | R first (single) | S (one run) |
|---|---|---|---|---|---|
| Standard | 4 of 44 | 6 of 44 | 2 | 3 | 6 |
| Light | 12 of 44 | 14 of 44 | 6 | 7 | 6 |

`shop` two-run sums are the same for W and R: Standard 8 of 24, Light 6 of 24.

| Rule | Two-run sums | Single-run reading |
|---|---|---|
| 1. Easy median at most 3,000 tokens | **pass**: Standard 2,589, Light 2,504 | same |
| 1. Each model at least as many right as W | **pass**: 6 against 4, 14 against 12 | **pass**: 3 against 2, 7 against 6 |
| 1. Hard recall at least 34 of 36 | **pass**: 34 of 36 from the unit test, as stated in commit `0e33f7e` (not run here) | same |
| 2. R under 34 of 36 | does not apply | same |
| 3. S does not ship. Report if S has at least 3 more right than R | S has 2 more than R in a run (12 against 10, both models). **Under 3**, nothing to report | same |
| 4. R fails | does not apply | same |
| 5. No more right than W, but not fewer | does not apply: R has more (by 1 per model per run) | same |
| **Outcome** | **R ships under rule 1** | **R ships under rule 1** |

For the record on rule 3: per model, S against R is Standard 6 against 3 and Light 6 against 7.

The margin over W is 1 question per model per run. The task set one answer up or down as not a result, and two identical runs do not change that much. So rule 1's "at least as many" is met, but an accuracy gain over W is not shown firmly.

## Size rule and 11.2

| Check | Standard | Light |
|---|---|---|
| Easy median prompt tokens at most 3,000 | **pass** (2,589, largest 2,622) | **pass** (2,504, largest 2,535) |
| Step 2: easy not lower than the previous accepted run (baseline `a9368fd`) | **pass** (2 to 3) | **pass** (6 to 7) |
| 11.2: no set more than 1 below that run | **pass** | **pass** |

11.2 also needs `cargo test` and `cargo clippy` to pass. The coordinator ran the tests at `0e33f7e`: 498 pass, 0 fail. `cargo clippy` was not run here (UNVERIFIED).

## 11.4 trigger, "after step 2"

The rule: a model under 4 of 12 on `shop` or under 6 of 22 on `bigshop-easy`.

| Run | Model | `shop` | easy | Trigger |
|---|---|---|---|---|
| R first | Standard | 4 | 3 | **fires** (easy under) |
| R first | Light | 3 | 7 | **fires** (`shop` under) |
| R second | Standard | 4 | 3 | **fires** (easy under) |
| R second | Light | 3 | 7 | **fires** (`shop` under) |

Both models fire. The plan's row says: drop it as a choice; if both, test another model (11.7 Q1) before step 4. At `dc2ce3d` only Light fired, because Standard had 6 on easy there. Nothing was changed or done on this.

## Result files

- `local-models-run-20261231-011224-shop-bigshop-easy-o512.json` and `.md` (R first)
- `local-models-run-20261231-012419-shop-bigshop-easy-o512.json` and `.md` (W second)
- `local-models-run-20261231-013204-shop-bigshop-easy-o512.json` and `.md` (R second)

After the runs: no `dbsc-app`, `cargo` or `rustc` process, nothing listening on port 5092, no `dbsc-model-test-*` temp folder, one worktree. The builds used the shared `target/` (7.7 GB). **The measurement window is closed.**
