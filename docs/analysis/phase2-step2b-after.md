# Phase 2 step 2b: measured after the per-model table setting

2026-12-31, database builder. Measurement only. No Rust, `models.json`, PLAN or harness change. Results only; nothing was acted on.

Commit measured: `4d3ab77`. Standard `qwen35-2b` is sent tables as `strict`, Light `qwen25coder-15b` as `wide`.

**Result: 20 of 68 right** (Standard 4 of 12 and 6 of 22, Light 3 of 12 and 7 of 22). The step 2b accept rule is met on its accuracy and speed conditions. The 11.4 trigger fires for Light only.

## Command, settings, time

```
./model-test.command --check-references
./model-test.command qwen25coder-15b --set shop --limit 1 --max-output 512 --commit 4d3ab77    # smoke, result files deleted
./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit 4d3ab77
```

No repair flag. The run file says `max_repairs` 0 and no answer used a repair. CPU only, GPU layers 0, 4 threads, context 8192, temperature 0, thinking off, max output 512, value sharing on, time limit 180 s. Ollama 0.40.26. Nothing installed or pulled.

| Item | Value |
|---|---|
| Time | 02:29:34 to 02:37:09 (7.6 min) |
| Exit code | 0 (check 0, smoke 0, run 0) |
| Load average before, after | 3.15, 3.37, 4.48 and 5.63, 5.27, 5.01 |
| `cargo`/`rustc` count before, after | 0/0 and 0/0 (not counted during the run) |

`--check-references`: `shop` 11 of 11 (PostgreSQL and SQL Server), `bigshop-easy` 22 of 22, `bigshop-hard` 32 of 36 (four recursive queries blocked). `bigshop` was loaded. No reseed.

At the start of the run the Light model was still loaded in Ollama from the smoke run (note in the run file).

## Results

"Refused" is the guard. "Failed" is cut off, unreadable, timeout or too big. Times and tokens are medians.

| Model | Set | Promised right | Wrong rows | Refused | Database error | Failed | Not asked | Median s | Median prompt tokens | Largest | Median tables |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Standard | `shop` | 4 of 12 | 0 | 3 | 4 | 0 | 1 | 4.0 | 636 | 650 | 6 |
| Standard | `bigshop-easy` | 6 of 22 | 5 | 3 | 8 | 0 | 0 | 6.35 | 1,426 | 1,880 | 9.5 |
| Light | `shop` | 3 of 12 | 2 | 6 | 1 | 0 | 0 | 1.0 | 606 | 620 | 6 |
| Light | `bigshop-easy` | 7 of 22 | 9 | 5 | 1 | 0 | 0 | 11.0 | 2,504 | 2,535 | 24 |

"Not asked" is a question that should have been asked back.

## Against the earlier runs

| Model | Compared with | Sets | Same outcome | Same SQL text | Ids that differ |
|---|---|---|---|---|---|
| Standard | strict `dc2ce3d` (run `005829`) | both | 34 of 34 | 34 of 34 | none |
| Light | wider `0e33f7e` (runs `011224` and `013204`) | both | 34 of 34 | 34 of 34 | none |

So each model gives exactly the answers it gave on its variant. The expected numbers (4 and 6, 3 and 7, 20 of 68) are what was measured.

Standard against wider (`0e33f7e`), easy: it gains E4, E13, E21 and E22 and loses E14. The net is 3 more right.

## Accept rule of step 2b, applied literally

| Condition | Measured | Result |
|---|---|---|
| Standard, each set at least as many right as R (4, 3) | 4, 6 | met |
| Light, each set at least as many right as R (3, 7) | 3, 7 | met |
| Total above 17 | 20 of 68 | met |
| Or: one model's easy median seconds a third lower with no right answer lost | Standard 12.5 to 6.35 s (49% lower), right answers 3 to 6 | also holds by count; E14 alone is lost. Not needed, the total is met |
| 11.2: no set more than 1 below the previous accepted run (R) | no set is lower | met |
| 11.2: `cargo test` and `cargo clippy` pass | not run in this measurement | **UNVERIFIED** |
| 11.2: run files committed by the person who measured | this commit | met |

The 3,000-token limit of step 2 is also met by both (1,426 and 2,504).

## 11.4 trigger, "after step 2", read on this run

A model under 4 of 12 on `shop` or under 6 of 22 on `bigshop-easy`.

| Model | `shop` | easy | Trigger |
|---|---|---|---|
| Standard | 4 | 6 | does not fire (exactly on both lines) |
| Light | 3 | 7 | **fires** (`shop` under) |

## Result files and state

- `local-models-run-20261231-022934-shop-bigshop-easy-o512.json` and `.md`

After the run: no `dbsc-app`, `cargo` or `rustc` process, nothing listening on port 5092, no `dbsc-model-test-*` temp folder, one worktree, one branch. The build used the shared `target/` (7.8 GB). Another agent's uncommitted edits under `crates/` and `docs/DATABASE.md` were in the working tree; they were not touched, and the harness built the named commit. **The measurement window is closed.**
