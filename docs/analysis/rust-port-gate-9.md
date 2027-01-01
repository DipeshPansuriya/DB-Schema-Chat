# Rust port: parity gate 9, engine check, HTTP parity

2026-12-30. Reference `dotnet-final` (d26fabc). Rust app: HEAD, built by the harness. Gate 9 ran at c376407, the engine check and HTTP parity at 9575539; `crates/`, `web/`, `Cargo.toml` and `Cargo.lock` are the same in both.

**Gate 9: pass.** Promised-correct is the same on both apps for both models, and no question differs.

## Commands

```
./model-test.command --http-parity
./model-test.command --check-engine
./model-test.command qwen35-2b qwen25coder-15b --set shop --max-output 512 --commit HEAD
```

## Gate 9: scored shop run

Settings, read from both result files and equal: max output 512, threads 4, context 8192, thinking off, GPU layers 0, time limit 180 s, temperature 0, 1 repair, data sharing off, no question limit. Also equal: Ollama 0.40.26, model digests (1e2d21a4f03a, d7372fd82851), workspace (6 tables, 4 joins). `samples/shop/questions.md` differs from `dotnet-final` in one header line only, no question.

The reference half is today's 15:26 run, so it was not run again:

- Reference: `local-models-run-20261230-152624-shop-o512.json` and `.md`
- Rust: `local-models-run-20261230-170752-shop-o512.json` and `.md`

All 12 `shop` questions have scope `promised`.

| Model | App | Promised-correct | Wrong result | Asked back | Said it cannot answer (wrongly) | Failed (reply cut off) | Median seconds |
|---|---|---|---|---|---|---|---|
| Standard `qwen3.5:2b` | reference | 0 of 12 | 0 | 11 | 1 | 0 | 6.7 |
| Standard `qwen3.5:2b` | Rust | 0 of 12 | 0 | 11 | 1 | 0 | 6.6 |
| Light `qwen2.5-coder:1.5b` | reference | 2 of 12 (Q1, Q3) | 0 | 0 | 0 | 10 | 6.9 |
| Light `qwen2.5-coder:1.5b` | Rust | 2 of 12 (Q1, Q3) | 0 | 0 | 0 | 10 | 6.8 |

Questions that differ: **none**. For all 24 model and question pairs these fields are equal in the two files: outcome, SQL, refusal reason, error text, asked-back text and options, row counts, repairs.

The gate is a comparison only. The scores themselves are far below the release target of `docs/PLAN.md` 9.6 (80% correct), on the reference as much as on Rust. It says nothing about answer quality being good enough.

## Engine check

`./model-test.command --check-engine`, once, on the quiet machine. Result: `local-models-engine-check-rust.json`. Reference: `local-models-engine-check.json` (15:16 today).

| Item | Standard, reference | Standard, Rust | Light, reference | Light, Rust |
|---|---|---|---|---|
| engine reachable | pass | pass | pass | pass |
| model shown ready | pass | pass | pass | pass |
| select loads it once | pass | pass | pass | pass |
| next question no reload | pass | pass (loadMs 0) | pass | pass (loadMs 0) |
| simple question usable | pass | pass | fail, reply cut off | fail, reply cut off |
| cancel stops the engine | pass | pass | pass | pass |
| model time limit | pass | pass | pass | pass |
| unload with keep-alive 0 | pass | pass | pass | pass |
| unreachable engine port | pass | pass | pass | pass |
| total | 9 of 9 | 9 of 9 | 8 of 9 | 8 of 9 |

Cancel on Rust, both models: engine CPU 2.1 s in 0.5 s before cancel, 0.00 s in the 3 s after; app no longer running; next question's first character after 0.1 s (first one: 3.5 s Standard, 0.1 s Light). The two one-off fails of that task did not come back. Their cause stays UNVERIFIED.

"Pass" for the Standard simple question means the reply was usable: the model asked back, it did not return rows.

## HTTP parity

Exit 0. 317 calls on each app, 317 paired, 316 equal in status, error code, outcome and field names, **1 known deliberate difference**, 0 contract differences.

| Known difference | Reference | Rust | Reason |
|---|---|---|---|
| `POST /api/auth/login`, body not JSON | 400, empty body | 400, `BAD_REQUEST` error body | follows the error shape of `docs/API.md`; accepted by the coordinator |

Harness change: `KNOWN_DIFFERENCES` in `samples/model_test.py`, this one entry. A call counts as known only when its differences are exactly the listed ones; anything else still fails the run. The failing path with the new list in place was not exercised (UNVERIFIED).

One difference that never failed the run stays listed under "other": the message text on the same call. 4 of 36 `bigshop-hard` reference queries are refused by both apps, as before.

## Machine before the timed runs

| Run | cargo / rustc processes | Load average (1, 5, 15 min), 12 cores | Engine CPU |
|---|---|---|---|
| Engine check, 17:01 | 0 / 0 | 2.58, 3.84, 6.32 | 0% |
| Gate 9, 17:07 | 0 / 0 | 2.14, 3.66, 5.45 | 0% about two minutes earlier |

The harness builds the app at the start of each run, before the first question. Load after the gate 9 run was 7.65 (the run itself). The load during the 15:26 reference run was not recorded, so the median seconds of the two apps are not a speed comparison. Scoring does not depend on it here: no question reached the time limit.

## Cleanup

Harness temp folders: none left. Port 5092: nothing listening. No `cargo` or `dbsc-app` process. Build output is in the project's `target/` only. The exports are `git archive`, so `.env` is not copied into them.
