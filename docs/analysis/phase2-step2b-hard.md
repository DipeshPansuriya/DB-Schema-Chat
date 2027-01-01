# Phase 2 step 2b: hard question set per table-sending variant

2026-12-31, database builder. Measurement only. No Rust, `models.json`, PLAN or harness change. Results only; a design task decides what to do with them.

Variants: **W** whole schema (`a9368fd`), **S** strict narrowing (`dc2ce3d`), **R** wider narrowing (`0e33f7e`). Models: Standard `qwen35-2b` (`qwen3.5:2b-q4_K_M`), Light `qwen25coder-15b` (`qwen2.5-coder:1.5b`).

**Result: 0 right answers of 36 in all six runs.** Both models, all three variants.

## Commands and settings

```
./model-test.command --check-references
./model-test.command <model> --set bigshop-hard --max-output 512 --commit <hash> --stop-after-zero 0
```

**Change to the given commands:** `--stop-after-zero 0` was added. The harness stops the hard set by default when none of the first 12 questions is right (`--stop-after-zero 12`). The first Standard on S run, without the flag, stopped there (0 of 12, exit 0). It cannot give a number out of 36. All six full runs use the flag. The stopped run's files are kept.

All run files say `max_repairs` 0, and no answer used a repair. CPU only, GPU layers 0, 4 threads, context 8192, temperature 0, thinking off, max output 512, value sharing on, time limit 180 s. Ollama 0.40.26. Nothing installed or pulled. No smoke runs.

`--check-references` (at HEAD `94d7bac`, exit 0): `shop` 11 of 11, `bigshop-easy` 22 of 22, `bigshop-hard` 32 of 36 run through the app. R1, R2, R3 and S2 have recursive reference queries the guard blocks. `bigshop` was loaded. No reseed. No database timeout in any run.

## Runs, times, load

`cargo`/`rustc` counts were 0/0 before and after every run. They were not counted during a run.

| Order | Run | Time | Exit | Load average before | Load average after |
|---|---|---|---|---|---|
| 0 | Standard S, stopped at 12 | 01:45:48 to 01:47:51 | 0 | 2.50, 3.90, 4.79 | 5.56, 4.66, 4.97 |
| 1 | Standard S | 01:48:03 to 01:52:48 | 0 | 4.93, 4.56, 4.93 | 5.88, 5.45, 5.23 |
| 2 | Standard R | 01:52:53 to 02:01:33 | 0 | 5.49, 5.37, 5.21 | 5.92, 5.89, 5.58 |
| 3 | Light W | 02:01:40 to 02:04:23 | 0 | 5.53, 5.81, 5.56 | 5.75, 5.89, 5.64 |
| 4 | Light R | 02:04:27 to 02:11:25 | 0 | 5.37, 5.81, 5.61 | 5.85, 5.78, 5.65 |
| 5 (extra) | Standard W | 02:11:30 to 02:17:48 | 0 | 5.62, 5.74, 5.64 | 6.10, 6.01, 5.81 |
| 6 (extra) | Light S | 02:17:51 to 02:21:28 | 0 | 6.10, 6.01, 5.81 | 6.15, 6.14, 5.92 |

## Per run

"Not asked" is a question that should have been asked back. "Refused" is the guard (it includes SQL it could not read). "Failed" is cut off at the 512 token limit. No answer was asked back, clarify or cannot.

| Model | Variant | Right of 36 | Right of 32 | Wrong rows | Not asked | Asked or clarify | Cannot | Refused | Database error | Failed (cut off) | Other error | Median s | Median prompt tokens | Largest | Median tables |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Standard | W | 0 | 0 | 1 | 2 | 0 | 0 | 18 | 7 | 8 | 0 | 8.5 | 5,243 | 5,290 | 69 |
| Standard | S | 0 | 0 | 3 | 3 | 0 | 0 | 21 | 8 | 1 | 0 | 7.5 | 1,482 | 1,946 | 10 |
| Standard | R | 0 | 0 | 2 | 1 | 0 | 0 | 25 | 7 | 1 | 0 | 14.1 | 2,598 | 2,645 | 25 |
| Light | W | 0 | 0 | 7 | 3 | 0 | 0 | 19 | 5 | 1 | 1 | 3.3 | 5,070 | 5,118 | 69 |
| Light | S | 0 | 0 | 9 | 3 | 0 | 0 | 17 | 6 | 1 | 0 | 5.8 | 1,432 | 1,882 | 10 |
| Light | R | 0 | 0 | 8 | 4 | 0 | 0 | 18 | 5 | 1 | 0 | 12.3 | 2,514 | 2,557 | 25 |

Cut off, by question:

| Model | W | S | R |
|---|---|---|---|
| Standard | F1, F2, F3, R2, P2, C1, C2, S2 | X2 | C1 |
| Light | A1 | R2 | R2 |

The one "other error" is Light W on F3: the app returned 502 `MODEL_ERROR`, "The AI engine reported an error while answering". The cause was not checked (UNVERIFIED). Its token figures are over 35 answers.

## Questions that differ between variants

None, for either model. No question is right on any variant. So there is no case where a missing table could explain a difference.

For reference, R misses a needed table on A2 (`ord_hdr`) and U1 (`fx_rt`, `ord_ln`). Neither was answered right with the whole schema either.

## Does leaving tables out cost these models right answers on hard questions?

**No, none was measured.** With the whole schema sent, Standard and Light each answer 0 of 36 hard questions right. With S, which sends every needed table for only 15 of 36, they also answer 0. With R (34 of 36) they also answer 0. So the tables left out take away no right answer that these two models had. The limit of this: the hard set is at zero for both, so it cannot tell the variants apart at all. It says nothing about a stronger model, and nothing about the easy set.

## Checks and odd things

- **Zero is not a scoring fault, as far as checked.** I read the SQL of four "wrong rows" answers (Standard S J4 and A3, Light R W3 and X2). Each is plainly wrong. The other wrong answers were not read (UNVERIFIED).
- **Repeats were not fully identical here.** The stopped run and the full run of Standard S share 12 questions. Prompt token counts are the same for all 12. The SQL text differs for J1, J2, M1 and M2 (the first four), and is the same for the other 8. No outcome changed. Likely reason: a different history before the run (the other model was loaded before the first one). This is inferred, not tested.

## Result files

All `local-models-run-20261231-<time>-bigshop-hard-o512.json` and `.md`:

| Time | Run |
|---|---|
| `014548` | Standard S, stopped at 12 |
| `014803` | Standard S |
| `015253` | Standard R |
| `020140` | Light W |
| `020427` | Light R |
| `021130` | Standard W |
| `021751` | Light S |

After the runs: no `dbsc-app`, `cargo` or `rustc` process, nothing listening on port 5092, no `dbsc-model-test-*` temp folder, one worktree, one branch. Builds used the shared `target/` (7.7 GB). While the runs went on, another agent committed `c76bde2` (`docs/PLAN.md` only). **The measurement window is closed.**
