# Engine check and reference numbers, `dotnet-final` (2026-12-30)

**Answer: the reference drives the local engine correctly, but neither model is good enough on `shop`.** Scores are
the same as before the rebuild: Light 2 of 12, Standard 0 of 12. These are the reference numbers for parity gate 9.

App under test: `dotnet-final` (`d26fabc`). Ollama 0.40.26. Local models only. Settings: CPU only, 4 threads, thinking
off, context 8192, temperature 0, time limit 180 s, 1 repair, data sharing off. All timings are from this Mac while it
was shared with a Rust build (load average 3 to 8 during the question runs): not office PC speed.

## Engine check (`./model-test.command --check-engine`, data in `local-models-engine-check.json`)

| Item | Standard `qwen3.5:2b-q4_K_M` | Light `qwen2.5-coder:1.5b` |
|---|---|---|
| Engine reachable, version | pass: 0.40.26, Ollama says the same | pass |
| Model shown ready | pass | pass |
| Select loads it once | pass: 100% CPU, context 8192, 2.2 GB, 1.4 s, one new runner | pass: 100% CPU, 8192, 1.6 GB, 1.2 s |
| Next question does not load again | pass: same processes, loadMs 0 | pass: loadMs 1 |
| One simple question returns usable output | pass, but it asked back instead of answering | **fail**: reply cut off |
| Cancel while writing stops the engine | pass: 0.00 s CPU in the 3 s after, next question writes in 0.1 s | pass: same |
| Model time limit fires, app recovers | pass: message after 10.0 s, next question worked; engine idle after 6 s | pass: idle after 4 s |
| Unload with keep-alive 0 | pass | pass (that reply was cut off; the model still unloaded) |
| Unreachable engine port | pass: `engine_not_running`, 502 `ENGINE_NOT_RUNNING`; recovers when the port is restored | pass |

The check was run twice. The first run marked the time limit "fail" for both models only because it required the engine
to be idle within 1 s (it used 3.0 s of CPU in the next 3 s, one thread). The check now measures how long the engine
goes on, and the second run is the one in the table and the JSON.

Not covered: model download (excluded on purpose), and Cancel before the first character is written.

## `shop`, three conditions

| | Baseline `d484211`, 2048 | `dotnet-final`, 2048 | `dotnet-final`, 512 |
|---|---|---|---|
| Standard: correct (all 12 are `promised`) | 0/12 | 0/12 | 0/12 |
| Standard: seconds, median / max | 12.9 / 21.2 | 6.3 / 14.6 | 6.7 / 14.9 |
| Light: correct | 2/12 (Q1, Q3) | 2/12 (Q1, Q3) | 2/12 (Q1, Q3) |
| Light: seconds, median / max | 35.6 / 69.7 | 30.2 / 31.9 | 6.9 / 7.8 |
| Light: replies cut off | 10 | 10 | 10 |

- Standard at both limits: 8 asked about a clear question (Q1, Q3 to Q9), Q2 "cannot answer", Q10 and Q11 asked again
  after the reply, Q12 asked instead of "cannot answer". Same per question as the baseline.
- Run files: `local-models-run-20261230-151932-shop-o2048.{md,json}`, `local-models-run-20261230-152624-shop-o512.{md,json}`.
- One pass each, no re-runs.

## What differs from the baseline, and why
- **What the model is asked looks unchanged:** prompt tokens (753 to 807, Light 723), prompt characters and reply
  token ranges are the same. The rebuild did not change the question flow, so the scores did not move.
- **512 costs nothing here and cuts Light's wait to about a quarter.** Every accepted reply was 329 tokens or fewer.
  The longer queries of `bigshop-hard` were not tried at 512.
- **Shorter times at 2048:** cause UNVERIFIED. Machine load differed, and the harness now waits for the model to be
  loaded before the first question.
- **Harness:** the labels for Q10 to Q12 are fixed. Each workspace sets data sharing off (the default is now on). Model
  and options are set app-wide through `/api/ai`.
- **Temperature 0 did not repeat exactly.** "How many products are there in each category?" with Light was correct in
  both `shop` runs and cut off in both engine checks, asked there after an earlier identical question. Cause
  UNVERIFIED. Keep this in mind for gate 9's one-question tolerance.

## Guard: reference queries through the app (`--check-references`)
`shop` 11 of 11 (PostgreSQL and SQL Server), `bigshop-easy` 22 of 22, `bigshop-hard` 32 of 36, with the same rows as
`psql`. The 4 refused are R1, R2, R3 and S2: "Recursive queries are not allowed." This is the intended rule since the
security fixes, not a defect. A model can therefore score at most 32 of 36 on the hard set unless it finds a form
without recursion.

## Prompt recording for parity gate 8
`samples/prompt-parity/d26fabc.json`: 56 requests: 1 load, `shop` 12, `bigshop-easy` 22, `shop` on SQL Server 12, and 9
later-turn cases (clarify, reply, repair after a database error and after a guard refusal, default engine options).
Two recordings were identical (56 of 56).

**For the port:** .NET writes `"`, `'`, `<` and `>` inside strings as `\u0022`, `\u0027`, `\u003C`, `\u003E`; Rust's
`serde_json` does not. `--compare-prompts` exits 0 when bytes are identical, 3 when only the writing differs (same
values, same key order) and 1 when the content differs. The only thing it ignores is the date in "Today is ...".
**Recommend accepting exit 3 for gate 8**: the model sees the same text.

## Defects in the reference, to be fixed in the Rust port
Repro for 1 to 3: `./model-test.command <model> --set shop`.

1. **A failed reply keeps nothing.** Light, Q2 "How many orders are there in each status? Show the status name.":
   502 `MODEL_ERROR` with no `details`, and no message or conversation is saved, so tokens, timings and history are
   lost. Cause: `AskService.Generate` catches only `LlmReplyException`; the cut-off is an `LlmException`.
2. **The cut-off message advises the wrong thing.** Same repro: "Raise the longest answer in Settings, Advanced."
   For a model that runs on, a higher limit only lengthens the wait (30 s at 2048, 7 s at 512).
3. **The model can ask again after the user's reply.** Standard, Q10 "Show total sales last month.", reply "Use the
   order date.": a second question comes back (the limit is 2 rounds). Q11 does the same.
4. **"Share data values with the AI" does nothing.** The setting is saved and shown on screen, but no code reads it
   (`grep -rn ShareDataValues` finds only its declaration and the screen). It may belong to unbuilt Phase 2 work; until
   then the screen offers a choice without effect.

Also seen, engine behaviour rather than app: after the time limit the engine went on for 4 to 6 s (1 thread) before it
was idle. Cancel while writing stops it at once.

## Harness: modes
| Command | Does |
|---|---|
| `./model-test.command --list` | built-in models of the app and whether each is installed |
| `./model-test.command <ids> --set shop [--max-output 512]` | question run with scoring |
| `./model-test.command --check-engine` | the table above |
| `./model-test.command --record-prompts` | writes `samples/prompt-parity/<commit>.json` |
| `./model-test.command --compare-prompts <a> <b>` | compares two recordings (commit name or file) |
| `./model-test.command --check-references` | reference queries through the guard |

`--commit` defaults to `dotnet-final`, because HEAD has no runnable app. A commit with `DbSchemaChat.slnx` is published
with `dotnet`; a Cargo workspace is built with `cargo build --release --offline --locked -p dbsc-app` into the project's
`target/` and started with `DBSC_PORT` and its own data folder. Commits older than `dotnet-final` have another API; use
the harness of `ccf72ac` for those.

**UNVERIFIED:** the whole Rust build and start path (the Rust app does not run yet), question runs of the `bigshop`
sets with the new harness, the interactive menu, `--reseed`.
