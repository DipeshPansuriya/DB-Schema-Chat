# Measurement after the prompt line came back and K-1; one test of flash-sqlite

2026-12-31. Measurement and report only. No code, `models.json`, PLAN or harness file was changed. All runs built commit `7688c7d`.

**Result:** the two built-in models give **20 of 68** right again, and **68 of 68** answers have the same outcome and the same SQL as run `050832` (`2f1bd19`). No answer was refused by weight. **flash-sqlite-2b: REMOVE** (2 of 12, 1 of 22, 3 of 34; the keep rule needs 4, 6 and more than 10).

## Commands

| Command | Time | Load averages before / after | `cargo` / `rustc` before, after | Exit |
|---|---|---|---|---|
| `./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit 7688c7d` | 07:40 to 07:50:56 | 25.23 32.27 47.65 / 33.24 23.96 34.19 | 0 / 0, then 0 / 0 | 0 |
| `./model-test.command flash-sqlite-2b --set shop,bigshop-easy --max-output 512 --commit 7688c7d` | 07:51 to 08:07:41 | 35.46 24.90 34.35 / 99.17 96.26 71.61 | 1 / 0, then 1 / 6 | 0 |
| `./model-test.command --check-references --commit 7688c7d` | 08:07:56 to 08:09:22 | 97.97 96.11 71.98 / 55.14 83.24 69.51 | 1 / 0, then 0 / 0 | 0 |

The machine was busy, so seconds are not comparable with other reports. No question reached the 180 s limit.

Run files: `local-models-run-20261231-074054-*` (M) and `-075111-*` (flash-sqlite), `.md` and `.json`.

## M: the two built-in models

| Model | Set | Right | Wrong rows | Refused | Database error | Failed | Should have asked, did not | Median s |
|---|---|---|---|---|---|---|---|---|
| Standard | `shop`, 12 | 4 | 0 | 3 | 4 | 0 | 1 | 4.6 |
| Standard | `bigshop-easy`, 22 | 6 | 5 | 3 | 8 | 0 | 0 | 7.6 |
| Light | `shop`, 12 | 3 | 2 | 6 | 1 | 0 | 0 | 1.2 |
| Light | `bigshop-easy`, 22 | 7 | 9 | 5 | 1 | 0 | 0 | 12.5 |

Total right: **20 of 68** (Standard 10 of 34, Light 10 of 34).

Against run `050832`: 68 of 68 same outcome and same SQL. Same model digests, settings and view files. One run was enough. Against the last run (`eef454a`, 17 of 68) the returned prompt line gives back the 3 answers. 11.2 holds for every model and set.

## flash-sqlite-2b (one run)

`hf.co/mradermacher/flash-sqlite-GGUF:Q4_K_M`, digest `c46f37839c50`, profile sql-block.

| Set | Right | Wrong rows | Refused by the guard | Output the app could not use | Said it cannot answer | Database error | Median s | Max s |
|---|---|---|---|---|---|---|---|---|
| `shop`, 12 | 2 (Q1, Q9) | 1 | 3 | 5 | 1 | 0 | 15.8 | 28.4 |
| `bigshop-easy`, 22 | 1 (E8) | 8 | 5 | 6 | 0 | 2 | 34.4 | 50.2 |

Total: **3 of 34**. **Verdict: REMOVE.** All three numbers miss: 2 (needs 4), 1 (needs 6), 3 (needs more than 10).

- 11 of 34 answers ran to the 512 length limit.
- Some refusals and errors are SQLite habits (`date()`, `julianday()`; the app's database here is PostgreSQL).
- Memory: `ollama ps` showed **2.2 GB**, 100% CPU, context 8192, the same in both sets. The run file has no other memory figure, so this is the loaded size and not a sampled peak. Standard showed 2.2 GB and Light 1.6 GB.
- The Light model was still loaded in Ollama when this run started (left by M).
- Longer time limits or a larger output limit were not tried (one run only).

## `--check-references` at `7688c7d`

`shop` 11 of 11, `bigshop-easy` 22 of 22, `bigshop-hard` 32 of 36, `shop` on SQL Server 11 of 11. Refused: R1, R2, R3, S2, all "Recursive queries are not allowed". No other refusal, none by weight. SQL Server was up again, so nothing was skipped.

## Not done

- `crates/dbsc-ai/models.json` was not changed and `ollama rm` was not run (the coordinator assigns that).
- `cargo test` and `cargo clippy` (the other part of 11.2) were not run: UNVERIFIED.
- No `dbsc-model-test-*` folder is left in the temp folder.
