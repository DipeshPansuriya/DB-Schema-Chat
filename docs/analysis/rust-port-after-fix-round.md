# Rust port after the security fix round: checks and answer cost

2026-12-30. App under test: HEAD `dd88aae`, built by the harness. Reference: `dotnet-final` (`d26fabc`). Compared with: tag `rust-parity` (gate 9 ran at `c376407`). Run alone on the Mac, no other build or test.

**Result:** no `shop` question differs from `rust-parity`, no answer was lost or gained, and no reference query is newly refused. The scored run is weak evidence about the guard: only two model statements per run got as far as being run.

## Harness change (`samples/model_test.py`)

- "Share data values with the AI" is now asked **on** by default; `--no-sharing` turns it off. Written as `data_sharing` into the run, engine check and prompt recording files. `--no-sharing` itself was not run (UNVERIFIED).
- Known difference added: `schemaRead` on the connection answer.
- `--store-compat` now checks the schema read after an update (refused before it, works after it).

Why the default changed: since `c564cf5` (after `rust-parity`) "off" removes the value lists from the prompt. At `rust-parity` "off" was ignored, so those runs had the values in the prompt.

## Commands and results

| Step | Command | Exit | Result |
|---|---|---|---|
| Seed | `./model-test.command --seed-only` | 0 | `shop` 5 tables, 3,780 rows; `bigshop` 69 tables, 170,177 rows; no reseed |
| HTTP, first run | `./model-test.command --http-parity` | 1 | one contract difference, `schemaRead` (decided, then listed) |
| HTTP | `./model-test.command --http-parity` | 0 | 317 and 317 calls, 317 paired, 308 equal, 9 known differences, 0 contract differences |
| Store | `./model-test.command --store-compat` | 0 | 30 of 30 checks |
| Record | `./model-test.command --record-prompts` | 0 | 56 requests, `samples/prompt-parity/dd88aae.json` |
| Prompts | `./model-test.command --compare-prompts d26fabc dd88aae` | 3 | 1 identical, 55 same JSON in other bytes, 0 different or missing |
| Guard | `./model-test.command --check-references` | 0 | table below |
| Engine | `./model-test.command --check-engine` | 0 | table below |
| Score | `./model-test.command qwen35-2b qwen25coder-15b --set shop --max-output 512 --commit HEAD` | 0 | table below |

Exit 3 of the comparison means "same JSON, other bytes". The bytes differ by escaping (`\u0027` in the reference), as at gate 8.

After the seed count I also ran `ANALYZE` on the `shop` sample database (as `postgres`). It was not needed. It refreshes planner statistics and changes no rows.

## HTTP parity: known differences

| Calls | Difference | Reason |
|---|---|---|
| 1 `POST /auth/login`, body not JSON | error body where the reference sends none | `docs/API.md` |
| 1 `GET /ai/options` | no `enginePort`, new `canChange` | ADR 0004, N1 |
| 6 `PUT /ai/options` | no `enginePort` | ADR 0004, N1 |
| 1 `GET /workspaces/{id}/connection` | new `schemaRead` | ADR 0004, H1 (c); `docs/API.md` |

Message texts that differ and never fail the run:

- Login with a body that is not JSON: the app has a message, the reference has none (as before).
- One upload: reference "Choose a file.", app "The file is empty.". Both texts are in `docs/API.md`. That it is the empty-file call is read from the probe list, not from the trace (UNVERIFIED).
- Wrong file type: the app's list of types also names SQL (`docs/API.md`).

`AllowRegistration=true` is set for this check only, so that the second account can register (ADR 0004, M2).

## A data folder from before the update

It opens: sign-in (the old cookie gets 401, sign in again), workspaces, connections, sources, knowledge, history and audit read back equal, on PostgreSQL and SQL Server.

**What a user must do before asking:** read the schema again, once per workspace. Until then a query answers 422 `NO_SCHEMA`: "The schema of this database has not been read yet. Read the schema again." After the read (0 tables added, 0 removed) the stored message runs and a follow-up is answered. The saved password still works. The check used `/run`; `/ask` before the read was not called (UNVERIFIED; `docs/API.md` says the same code).

## Reference queries through the guard

| Set | Database | Before | Now |
|---|---|---|---|
| shop | PostgreSQL | 11 of 11 | 11 of 11 |
| shop | SQL Server | 11 of 11 | 11 of 11 |
| bigshop-easy | PostgreSQL | 22 of 22 | 22 of 22 |
| bigshop-hard | PostgreSQL | 32 of 36 | 32 of 36 |

Newly refused or failing: none. Still refused, as in the reference: R1, R2, R3, S2, "Recursive queries are not allowed. Write it without recursion, for a calendar with generate_series." PostgreSQL rows equal those from `psql` (numbers within 0.011, so a change in shown decimals would not show). SQL Server rows were not compared. `bigshop` has no SQL Server run.

## Before the timed runs

| Run | cargo / rustc processes | Load average (1, 5, 15 min) | Models loaded |
|---|---|---|---|
| Engine check, 22:11 | 0 / 0 | 2.42, 3.98, 4.04 | none |
| Scored run, 22:15 | 0 / 0 | 2.75, 3.93, 4.04 | none |

Not fully idle: a VS Code renderer process (not mine) used about one core at 22:11 and led the process list again at 22:15. Load after the runs was 5.11 and 7.00 (the runs themselves). The harness builds the app before the first question.

## Engine check

`local-models-engine-check-rust.json` (overwritten by this run).

| Item | Standard, rust-parity | Standard, now | Light, rust-parity | Light, now |
|---|---|---|---|---|
| engine reachable | pass | pass | pass | pass |
| model shown ready | pass | pass | pass | pass |
| select loads it once | pass | pass | pass | pass |
| next question no reload | pass | pass | pass | pass |
| simple question usable | pass | pass | fail, reply cut off | fail, reply cut off |
| cancel stops the engine | pass | pass | pass | pass |
| model time limit | pass | pass | pass | pass |
| unload with keep-alive 0 | pass | pass | pass | pass |
| unreachable engine port | pass | pass | pass | pass |
| total | 9 of 9 | 9 of 9 | 8 of 9 | 8 of 9 |

The Standard "simple question" passes because the reply was usable: the model asked back.

## Scored run, `shop`, 12 questions

Files: `local-models-run-20261230-170752-shop-o512` (rust-parity) and `local-models-run-20261230-221534-shop-o512` (now), `.json` and `.md`.

Settings in both: max output 512, threads 4, context 8192, thinking off, GPU layers 0, time limit 180 s, temperature 0, 1 repair, no question limit; Ollama 0.40.26, same model digests, same workspace (6 tables, 4 joins). `data_sharing` reads "off" then and "on" now; the prompts held the values both times.

| Model | Run | Promised-correct | Wrong result | Asked back | Said it cannot answer (wrongly) | Failed (reply cut off) | Median seconds |
|---|---|---|---|---|---|---|---|
| Standard `qwen3.5:2b` | rust-parity | 0 of 12 | 0 | 11 | 1 | 0 | 6.6 |
| Standard `qwen3.5:2b` | now | 0 of 12 | 0 | 11 | 1 | 0 | 6.6 |
| Light `qwen2.5-coder:1.5b` | rust-parity | 2 of 12 (Q1, Q3) | 0 | 0 | 0 | 10 | 6.8 |
| Light `qwen2.5-coder:1.5b` | now | 2 of 12 (Q1, Q3) | 0 | 0 | 0 | 10 | 6.7 |

"Asked back" is the sum of three outcomes: asked when clear (8), asked rightly then asked again (2), asked when it should have said it cannot answer (1).

**Questions that differ: none.** For all 24 model and question pairs, outcome, SQL, reason, error text, asked-back text and options, row counts, repairs, prompt size and prompt tokens are equal.

**Refused or failed because of a rule of the fix round: 0.** No question was blocked, gave a database error or reached the time limit.

## What the fix round cost and what it did not

Did not cost, in what was run:

- No answer on `shop` with either built-in model.
- No reference query (76 of 80 ran, over the four rows above; the other 4 were refused before too).
- Nothing in the prompts, with sharing on.
- Nothing in the engine check.
- No stored data.

Does cost:

- One schema read per workspace after the update.
- With sharing off, the prompt no longer lists values. This is the setting working; its effect on answers was not measured.

Not measured (UNVERIFIED):

- Model SQL against the new refusals. Only Light Q1 and Q3 produced SQL that ran (two plain `GROUP BY` counts). A model that writes more SQL may meet rules these runs never touched.
- Scored runs on `bigshop-easy`, `bigshop-hard` or SQL Server, and other models.
- How changed forms look to a user (ten decimals, text casts, typed literals; ADR 0004, amendments).
- The 80% target of `docs/PLAN.md` 9.6 is not met: 0 of 12 and 2 of 12, as before.

Findings that no document decides: none from these checks.
