# DB-Schema-Chat - App Store (SQLite)

This is the app's own data, not the user's database. File: `data/app.db` (gitignored). Created on start from `crates/dbsc-core/schema.sql` (`CREATE TABLE IF NOT EXISTS`; a column added later is added at start when it is missing, today `messages.details_json`, `users.session`, `users.disabled`, `catalog.source`, `catalog.file_name`, `messages.rating` and `conversations.pinned`; `foreign_keys=ON`, WAL). On macOS and Linux the data folder is 0700 and the database files 0600. The setting `DataDir` moves the folder. All times are UTC ISO-8601 text.

| Table | Columns |
|---|---|
| users | id PK, email UNIQUE NOCASE, password_hash, created_at, session (raised by sign-out, turn-off and a new password), disabled (0 or 1: the account cannot sign in; its data stays) |
| workspaces | id PK, user_id FK, name, settings_json, created_at |
| connections | id PK, workspace_id FK UNIQUE, kind, host, port, database, username, secret (blob: nonce + cipher + tag), use_tls, trust_cert, audit_json, checked_at |
| app_settings | key PK, value |
| sources | id PK, workspace_id FK, file_name, type, content (blob), report_json, created_at |
| knowledge | workspace_id PK FK, version, doc_json, updated_at |
| catalog | workspace_id PK FK, doc_json, read_at, source (`read`: from the database, also for rows from before this column; `file`: from a schema file), file_name (only for `file`). Written by a schema read, or by a schema file while no connection is saved; deleted when the connection is saved; removing the connection keeps it and writes the database's name rule into `doc_json` |
| conversations | id PK, workspace_id FK, title (the start of the first question, or the name a person gave: 1 to 80 characters), created_at, pinned (0 or 1; at most 10 pinned in a workspace) |
| messages | id PK, conversation_id FK, role, question, status, sql, explanation, assumptions_json, options_json, model, created_at, details_json, checked_sql, rating (`up`, `down` or NULL) |
| examples | id PK, workspace_id FK, question, sql, created_at (saved queries; written only by `POST /workspaces/{wid}/examples`, deleted with the workspace) |
| deleted_workspaces | id PK (the number of the deleted workspace), name, deleted_at (written in the delete transaction; a workspace deleted before this table has no row) |
| cloud_calls | id PK, at, day (local date), kind (call/on/off/allow/local, and `check`: a key check that failed, which does not count for the daily limit), user_id, workspace_id, provider, model, chars, values_sent, outcome (sent/answered/failed/cancelled), prompt_tokens, output_tokens, cost_micro_usd. No foreign keys, never deleted by the app, no prompt, reply or key. A `call` row is written before the call; without it nothing is sent |
| audit_log | id PK, user_id, workspace_id, at, sql, verdict (running/allowed/blocked/error/cancelled/not_run), reason, row_count, ms, model |

Result rows are **not stored**; reopening a conversation shows SQL and a "Run again" button. **Audit lines.** A statement that the guard refuses gets one line, `blocked`. In a workspace without a connection, SQL that the guard accepts gets one line, `not_run`: nothing is sent (its turn in `messages` has the status `not_run`). A statement that is sent gets its line **before** it is sent, `running`, with `reason`, `row_count` and `ms` empty; when the line cannot be written, the statement is not run. The same line is then ended once: `allowed`, `error` (the app's message, no database text), or `cancelled` when the request was dropped first (`ms` is the time until then; the app then tells the database to stop the statement, which may have run before that). A line that stays `running` means the app stopped before the statement ended, or the end could not be written. At each start, a `running` line older than 10 minutes (no run lasts that long) ends as `error` with the reason "The app stopped before the run ended."; a younger one stays until a later start. `sql`, `at`, `user_id`, `workspace_id` and `model` are never changed, no result rows are written, and the app deletes no line, also not when its workspace is deleted (the line is then shown only to the account that ran it, under Deleted workspaces).

**Workspace numbers** are never used twice. The row `lastWorkspaceId` of `app_settings` holds the highest number given out; a new workspace gets one more than the highest of that row, the `workspaces` table and the `audit_log` table. A data folder from before this rule needs no change.

`messages.rating` and `conversations.pinned`: an older store gets the columns at start, with NULL and 0 on every row.

## settings_json

A workspace keeps five values, and up to three more for "Open in Superset" (defaults for a new workspace; an absent one reads as its default, so `localOnly` as true):

```json
{ "maxRows": 500, "timeoutSeconds": 30, "shareDataValues": true, "shareDataValuesCloud": false, "localOnly": true }
```

`supersetUrl`, `supersetDatabaseId` and `supersetSchema` are stored only when filled (rules: API.md, "Workspace settings"). None of them is a secret.

The AI options (model, longest answer, context size and the rest) are app-wide, not in `settings_json`.

## app_settings and the other stores

| Item | Detail |
|---|---|
| `app_settings` | `ai.selected`, `ai.options` (JSON); `lastWorkspaceId` (above); `cloud.state` (JSON `{on, provider, model, notice}`), `cloud.epoch` (counts the changes that closed every workspace again), `cloud.key.openrouter` and `cloud.key.ollama-cloud` (base64 of the key sealed with `APP_MASTER_KEY`, bound to its provider) |
| `examples` | used as saved queries (PLAN.md 11.3, step 5). `question` is the question as typed, without marks. `sql` is the SQL that went into the guard; in a template `{from}`, `{to}` and `{next}` stand for the dates of the period, and a row is a template exactly when `sql` holds `{from}` |
| `provider_keys` | a table of the .NET prototype. The Rust app does not create, read or write it. In an old data folder it stays; nothing is deleted |
| model files | the app keeps none. Ollama downloads and keeps them |

The model list is not in the database: `crates/dbsc-ai/models.json`, built into the program.

The admin part (PLAN.md 12) added `users.disabled` and the table `deleted_workspaces`. The sign-in key is not stored. Deleting a workspace removes its rows in one transaction with `secure_delete` on; copies may remain in SQLite's `-wal` file or in backups.

`workspaces.prepared` (1 for a workspace `samples/hosted/prepare.py` made ready; in public mode its account cannot delete it, unless it is the owner). An older store gets the column at start with 0 on every row, so its workspaces are marked only by a new run of the script.

`messages.checked_sql`: for a turn that ran or is not run, the checker's printed text of `sql`; NULL for every other turn. An older store gets the column at start; its turns keep NULL, and so do turns that ran before the text was kept for them.

## knowledge.doc_json

```json
{
  "dialect": "postgres",
  "description": "Retail orders",
  "tables": [{
    "schema": "public", "name": "ord_hdr", "meaning": "One row per order",
    "usage": "Use for order counts and dates", "excluded": false, "origin": "user",
    "columns": [{ "name": "sts", "type": "char(1)", "pk": false, "meaning": "Order status",
                  "values": { "N": "New", "S": "Shipped" }, "excluded": false, "origin": "dictionary", "file": "shop.csv" }]
  }],
  "joins": [{ "from": "public.ord_hdr.c_id", "to": "public.cust_mst.c_id",
              "kind": "many-to-one", "origin": "fk", "confirmed": true }],
  "glossary": [{ "term": "active customer", "meaning": "ordered in the last 90 days", "origin": "user" }],
  "views": [{ "name": "v_sales_lines", "meaning": "One row per order line sold", "sql": "SELECT ...",
              "columns": [{ "name": "net_amount", "type": "numeric", "meaning": "After discount" }],
              "notes": ["Cancelled orders are left out"], "confirmed": true, "origin": "user", "checked": "<printed SQL>" }]
}
```

`views` (virtual views, PLAN.md 11.3 step 4) is left out when empty. A schema read keeps them. An uploaded view is stored unconfirmed, `origin` `dictionary`, with `checked` and column types empty, and never replaces a view that is confirmed or has `origin` `user`. Only the view route (`API.md`) sets `confirmed`, `checked` and the column types, after a good check, and it stores `origin` `user`; `PUT knowledge` keeps the stored views. A check run writes a row of `audit_log` with an empty `model`.

`file` (on a table, column, join and glossary word) is the name of the uploaded file or schema file the text came from, at most 200 characters; left out when empty. It is shown on screen and never written into a prompt. Older documents have none: they load and save as they are, and show the kind of source only.

`excluded` on a join (`true` when a person marked it wrong; left out when false) keeps it out of the prompt and the choice of tables. A schema read and an upload keep the mark. Older documents have none.

`origin`: `user | dictionary | document | diagram | fk | inferred | ai-draft`. Priority for merging is in PLAN.md D9. `version` increases on every save; a save with an old version is refused (409).

A schema read keeps the description, the glossary, the views, the joins that did not come from a foreign key (when both columns still exist) and what a person or an uploaded file wrote about tables and columns (`crates/dbsc-knowledge/src/merge.rs`). A meaning with an empty `origin` is a comment of the database or the schema file and follows the new comment.

Older data: a meaning stored with an empty `origin` counts as a comment. A meaning typed on the screen was always stored with `user`. A comment under which an upload added only values was stored as `dictionary` and stays as it is; such an upload now leaves the `origin` empty.

**Not built:** `choices` and a table's `with` (PLAN.md 9.4, asking back by rule, 11.3 step 3). The document has no such field.
