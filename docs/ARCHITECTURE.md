# DB-Schema-Chat - Architecture

> Commit hashes and the tag `dotnet-final` named in the documents point to the history before publication, which is not part of this repository.

Decisions and reasons: PLAN.md sections 2 (the .NET prototype, history), 9, 10 and 11.

The backend is Rust ([ADR 0003](adr/0003-backend-in-rust.md), PLAN.md 10); it is built and runs. The .NET prototype is history (tag `dotnet-final`). Security: PostgreSQL only as a throw-away copy, SQL Server only as a copy or replica ([ADR 0004](adr/0004-security-fix-round.md), PLAN.md 11.9).

The diagrams below show the app as built. What is designed and not built is listed at the end.

## System

```mermaid
flowchart LR
  U[Browser: static HTML and JS] -->|cookie and sign-in key, JSON| API[Rust: axum]
  API --> DB[(SQLite app store)]
  API --> K[Knowledge: importers and merger]
  API --> A[Ask service]
  A --> S[Saved question match, table narrowing]
  A --> Q[One call at a time on this computer]
  Q --> P{LocalEngine}
  P -->|127.0.0.1| O[Ollama, installed by the user]
  A -->|only where the cloud is on and the workspace allows it| CQ[One cloud call at a time]
  CQ --> GATE[Gate in cloud.rs] -->|https| H[openrouter.ai or ollama.com]
  CCAT[cloud_models.json, built in] --> GATE
  A --> V[Views added as WITH queries] --> G[SQL guard: parse, walk, rewrite, weigh]
  G -->|SafeSql only| E[Dialect executor]
  E -->|read-only user| T[(PostgreSQL or SQL Server)]
  A --> L[Audit log]
  CAT[models.json, built in] --> P
```

Trust boundaries: model output, uploaded files, DB comments and DB values are **untrusted data**. The guard and executor are the only route to the target database, and the guard checks the statement **after** views are added. A cloud model's reply is treated like a local one.

**No cloud model is offered yet:** the six in `cloud_models.json` are all `offered: false`, so the cloud cannot be turned on. As installed, everything stays on this computer.

## The guard

```mermaid
flowchart LR
  T[SQL text] --> S[Limits and character rules] --> P[sqlparser] --> W[Walker: unknown refuses] --> I[Own query tree] --> R[Scope, table, column, function, size rules] --> H[Weight: at most 20,000 parts] --> C[Printer: canonical SQL] --> X[(Execute)]
```

The database receives only the printer's output, on PostgreSQL inside the guard's wrapper that cuts large cells (ADR 0004, M4). The response and the audit log keep the original SQL (ADR 0003 section 3).

## Ask flow

```mermaid
flowchart TD
  Q[Question] --> S{Saved question matches?}
  S -->|yes| G
  S -->|no| N[Narrow a large schema to the question]
  N --> C{Nothing matched?}
  C -->|yes| ASK[Ask What is this about, no model call]
  ASK --> N
  C -->|no| W[Wait in the line of the chosen model] --> M[Model writes one SQL] --> X[Add named views as WITH] --> G[Guard]
  G -->|allowed| L[Audit line: running] --> D[(Database)] --> R[App writes the explanation, end the line]
  G -->|refused| B[Audit line: blocked]
```

The source, this computer or the cloud, is fixed once for a question; there is no fallback from one to the other. Before each cloud call the gate reads the store again (next section).

The model writes SQL or says it cannot. It does not explain, list assumptions or ask back. A free answer is shown as a draft.

Repair: off by default (`maxRepairs` 0, 0 to 3 under Settings). When on, a fixable guard refusal (unreadable statement, unknown table, construct or function that is not allowed) or a database error goes back to the model. **Never** after a write, a lock, a system object or an unsafe function. Separate from that, a reply that cannot be read is asked once more. `generate_series` is allowed with literal bounds up to `MaxSeriesLength` (100,000).

A run holds one of 4 run places until the statement has ended. A dropped request cancels the statement (ADR 0004, section 18; a long statement on a live server is UNVERIFIED).

## Without a connection

A workspace can start from one SQL schema file ([ADR 0006](adr/0006-workspace-without-connection.md)). `dbsc-knowledge` reads it, without running it, into the same stored shape as a live schema read. The model and the guard work as above; there is nothing to execute with, so the SQL is shown as a draft, status `not_run`.

## Cloud models

[ADR 0002](adr/0002-model-sources-local-default-cloud-opt-in.md), sections 5, 11 and 12. Built; the screens were checked in a browser against a fake cloud. No real https exchange was made (UNVERIFIED).

- **Off unless both say so:** the first account has turned the cloud on, and the workspace's owner has set `localOnly` to `false`. Sample values need a further tick.
- **One gate for every question call** (first, retry, repair), `send` in `crates/dbsc-web/src/cloud.rs`: in one write it checks the sign-in, the switch, the workspace, `localOnly` and the daily limit, then writes the `cloud_calls` line. Anything unclear sends nothing. The engine is private to that module.
- **The key check** is the one other outbound call. It sends the key and no data of a workspace, has its own checks (first account, notice, offered model, readable key), and does not count for the daily limit.
- **The screen says what it showed:** a question carries the notice, the model and whether values go (`409 CLOUD_CHANGED` if they differ, also when the screen said cloud and the question would stay here); a settings save that lets something out carries what was shown (`409 STALE`).
- **The connection** (`crates/dbsc-ai/src/outbound.rs`): two fixed https hosts, the computer's certificate store, no redirect, no proxy.

## Modules

| Crate | Job | Depends on |
|---|---|---|
| dbsc-core | shared types and traits, limits, size check, SQLite store | nothing internal |
| dbsc-guard | walker, query tree, printers, allow-lists | core |
| dbsc-db | account check, introspect, run, value formatting | core, guard |
| dbsc-knowledge | model, importers, merge rules, schema prompt and narrowing, prompt rules, views, saved questions | core |
| dbsc-ai | Ollama engine, model list, settings, downloads, machine check; the two cloud clients (`cloud.rs`), the outgoing HTTP (`outbound.rs`), the cloud model list (`cloud_models.json`) | core |
| dbsc-web | HTTP, sign-in, secrets, endpoints, admin routes, ask flow; `cloud.rs`: cloud state, sealed keys and the gate | core, knowledge, ai |
| dbsc-app | starts the app and connects the parts | all |

The screens are in `web/`; `dbsc-web` builds them into the program.

## Accounts and who may do what

PLAN.md 12, built. The exact routes and codes are in [API.md](API.md). The security review of accounts and sessions is done (no Critical or High, PLAN.md 12.7; its later finding R-1 is fixed, `a337d01`). The screen checks in a browser are done (26 pass, 2 fail, 1 not run); the fixes (`0a4af0e`) pass in a browser at `b1433ed`.

- **Sign-in (N4):** the cookie and, in the header `X-Dbsc-Key`, a key made at each sign-in. The page keeps the key in `localStorage`, apart for each port. The cookie alone is not a sign-in. The server stores no key: it is sealed inside the cookie.
- **One name:** the app is served as `127.0.0.1` with its port only. A page asked for under `localhost` is redirected there; the API does not answer to it. Always open the app as `http://127.0.0.1:<port>`.
- **Two kinds of account.** The first account (lowest user id) is the installer. Only it chooses, downloads and sets the AI model, saves a cloud key and turns the cloud on or off, and reaches the routes under `/api/admin`: list and add accounts, turn one off or on, give a new password, read two server settings (registration open, data folder). Others get 403. No route deletes an account, and the installer's own cannot be turned off or reset.
- **Everyone:** own workspaces only (another account's is 404), own password, and the history of own deleted workspaces.
- **Database servers (N5):** another account reaches only a host and port that a saved connection of the installer uses. One check, `may_reach` in `crates/dbsc-web/src/connection.rs`, before anything is sent to a server.
- **Ended sign-in** (turned off, new password, password change, sign-out): the check is made again once a request body has arrived, after the wait for the model, after the model's answer and where SQL is sent. A waiting question ends as 401 and runs nothing. Accepted limit: a sign-in that ends after the body was read, while the app waits for the database (`PUT connection`, `POST introspect`) or reads an upload's content, still stores the result.
- **Deleted workspaces:** the delete takes the user's one question-or-run place (409 `BUSY` while one goes on), runs in one transaction with `secure_delete`, keeps the history lines and writes the name and date to `deleted_workspaces`. Only the account that ran a line can read it.
- **Forgotten installer password:** `./run.command --reset-password <email>`, for the person who has the files. It opens no port and prints a new password once. It cannot clear a running app's count of failed sign-ins (restart, or wait 15 minutes).

## Cross-cutting
- Config from the project `.env` (loaded at start by a few lines, no crate). Never read a `.env` from outside the project folder.
- Errors: one shape `{ "error": { "code", "message" } }`; no stack traces or connection text to the browser. A panic in a request is caught and becomes a plain 500 (in the guard: a refusal).
- Logging: `tracing`; no prompts, rows or secrets in logs.
- Concurrency: one running question or run per user (also while a statement of theirs still works after its request has gone), 4 database runs in the app, one upload per user and 4 in the app (409 `BUSY`); in the whole app one call at a time to the model on this computer and one at a time to a cloud model, each in its own line, first come first served; a closed request stops the model call and cancels the database statement.
- Outbound connections: the user's database and the engine on loopback (or on the one host named in `EngineHost`, [API.md](API.md#an-engine-on-another-host)); with the cloud on also the one provider's fixed host over https (Cloud models, above); no redirects, no proxy. A model download is asked of Ollama, on the user's click. Full list: PLAN.md 9.9.
- Uploads: 10 MB cap, extension and content check, stored as extracted text or bytes in SQLite, never executed, never served.

## Deployment
`run.command` starts `cargo run --release` on 127.0.0.1:5080 (`DBSC_PORT` changes the port); `docker compose` only for the sample databases. The front end, `schema.sql`, `models.json` and `cloud_models.json` are inside the binary. Packaging the binary with its own engine (`llama-server`) is not built.

A hosted demo is the one exception to "this computer only" ([ADR 0005](adr/0005-hosted-demo.md), [deploy/](../deploy/README.md)): the app in public mode behind a proxy, with a sample PostgreSQL. Its model (`qwen2.5-coder:1.5b`, CPU only) runs in the demo's own engine container, with a 1900 MB memory limit, on a closed network shared with the app only. There, "this computer" means the server.

## Notes for the builder
- PostgreSQL: one connection per request, no `~/.pgpass`. In one transaction: `READ ONLY`, `statement_timeout`, `search_path TO public`, the computer's time zone (`sqlx` asks for UTC). **Prepare the statement first** (the server refuses two statements), then run the same text with `raw_sql` to get text values; always roll back.
- SQL Server: one connection per request, `simple_query`, default schema must be `dbo`, lock timeout, overall time limit, always roll back; stopping early drops the connection.
- Guard: total matches, no `..` in struct patterns, unknown means refused (ADR 0003 section 3). Parse and drop on a 64 MB thread.
- Ollama `/api/chat`: send `truncate=false` and `shift=false` so a long schema fails instead of being cut; `think` comes from the AI options.

## Designed, not built

- Asking back by rule before the model call (PLAN.md 11.3, step 3).
- The app's own `llama-server` child process (ADR 0001, stage 2; PLAN.md 9.10 S1 to S3).
