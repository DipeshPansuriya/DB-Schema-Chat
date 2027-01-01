# Rust port: parity gates 1, 2 and 8

2026-12-30. Reference `dotnet-final` (d26fabc). Rust app at commit 181d18f, built by the harness (`cargo build --release --offline --locked`). Uncommitted work of other rows in the tree was not part of the build.

| Gate | Result |
|---|---|
| 1 HTTP | **Fail by one difference**: 316 of 317 calls match; the harness runs end to end |
| 2 Store | **Pass**: 28 of 28 checks |
| 8 Prompts | **Pass**: 56 of 56 (1 identical, 55 same JSON in other bytes, 0 different) |

## Step 7: build and start by commit

- `./model-test.command --list`: both models listed and installed, for HEAD and for `dotnet-final`.
- Default `--commit` is now `HEAD`; the reference is `--commit dotnet-final`.
- The cargo path built and ran as written. Two faults were fixed before first use: the exported source would have shared build names with the working tree in `target/release` (a later `run.command` could take the harness's commit for the tree), and the app ran straight from the shared output file. The workspace's own crates now get their own build names (`codegen-units=17` for them only) and the app runs from a copy in the temp folder.
- `./model-test.command --check-engine` runs on the Rust app, see below.

## Gate 1: HTTP

Command: `./model-test.command --http-parity` (new mode; exit 1 on any contract difference). The same calls go to both apps with a stub engine: 33 method and path pairs (every route of `docs/API.md`), the harness's prompt and reference-query flows, and these error codes: ACCOUNT_CAN_WRITE, BAD_FILE, BAD_LOGIN, BUSY, CANNOT_DOWNLOAD, CSRF, DB_UNREACHABLE, EMAIL_TAKEN, ENGINE_NOT_RUNNING, INVALID, MODEL_ERROR, MODEL_NOT_READY, NOT_FOUND, NO_CONNECTION, NO_MODEL, NO_SCHEMA, STALE, TOO_LARGE, UNAUTHORIZED. Compared per call: status, error code, AskResponse `status`, nested field names; also field types, message and reason texts.

Differences (all on one call):

| Call | Expected (reference) | Actual (Rust) |
|---|---|---|
| `POST /api/auth/login`, body `{not json` | 400, empty body | 400, `{"error":{"code":"BAD_REQUEST","message":"The request is not valid."}}` |

It is not among the known differences (`crates/dbsc-web/TESTS.md`, ADR 0003 section 4). The Rust answer follows the error shape of `docs/API.md`. No change was made to the app. The coordinator decides: list it as deliberate, or change the app.

Same in both, not a difference: 4 of 36 `bigshop-hard` reference queries are refused by both apps (R1, R2, R3, S2 on Rust: "Recursive queries are not allowed"; shop 11 of 11 on PostgreSQL and on SQL Server, `bigshop-easy` 22 of 22).

Not exercised: code `ERROR` (500), which no outside call produces. Response headers and cookie flags are not compared (crate tests cover them; not run here). `KnowledgeModel` fields that no sample fills are compared only as far as both apps returned them.

End to end on the Rust app: `--record-prompts`, `--check-references`, `--check-engine`, and one question run (`./model-test.command qwen35-2b --set shop --limit 1`: ran to a result file, outcome "asked"; a smoke run, not a score, files deleted).

### Engine check

`./model-test.command --check-engine`, two runs (on ef73385 and again on the same build). Another agent's work shared Ollama and this Mac (one model was loaded before run 1).

| Model | Reference (earlier) | Rust run 1 | Rust run 2 (file kept) |
|---|---|---|---|
| Standard | 9 of 9 | 8 of 9: engine processes changed between two questions, `loadMs` 0 | 9 of 9 |
| Light | 8 of 9: simple question cut off | 8 of 9: same cut off | 7 of 9: same cut off; cancel left 0.63 s engine CPU in 3 s (limit 0.5), next first character 24.8 s |

Every item that passes on the reference passed at least once on Rust. The cause of the two one-off fails is UNVERIFIED (shared, busy machine is likely); repeat on a quiet machine with gate 9. Result: `docs/analysis/local-models-engine-check-rust.json`. It was run at ef73385; 181d18f was not engine-checked.

## Gate 2: a data folder of the reference

Command: `./model-test.command --store-compat` (new mode). The reference gets a fresh temp data folder, a made-up user at example.com with a password made at run time, one PostgreSQL and one SQL Server workspace (read-only account, three sample files each, one question against the stub). The Rust app then opens the same folder with the same master key.

28 of 28: the old cookie gets 401 (deliberate); a fresh sign-in works; user, workspaces, connections, sources, knowledge, conversations, messages, audit, AI options and selected model read back equal; on both databases the account check and schema read work with the stored sealed password, the stored message runs again and a follow-up is answered.

## Gate 8: prompt parity

```
./model-test.command --record-prompts                      # samples/prompt-parity/181d18f.json
./model-test.command --compare-prompts d26fabc 181d18f     # exit 3
```

56 requests: 1 identical, 55 same JSON (values and key order) in other bytes, 0 different or missing. The byte difference is escaping: the reference writes `user\u0027s`, Rust writes `user's`.

## Gate 9: not run

On a quiet machine, both apps the same day, with the settings of today's last reference run:

```
./model-test.command qwen35-2b qwen25coder-15b --set shop --max-output 512 --commit dotnet-final
./model-test.command qwen35-2b qwen25coder-15b --set shop --max-output 512 --commit HEAD
```

Today's reference result (Standard 0 of 12, Light 2 of 12) can stand in for the first line only if the second runs on 2026-12-30.
