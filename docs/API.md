# DB-Schema-Chat - API

> Commit hashes and the tag `dotnet-final` named in the documents point to the history before publication, which is not part of this repository.

This file is the contract of the Rust backend ([ADR 0003](adr/0003-backend-in-rust.md)) as built. It started from tag `dotnet-final`; later changes are written here.

Base `http://127.0.0.1:5080/api`. JSON. Sign-in is the cookie `dbsc` together with header `X-Dbsc-Key`, the `key` of the sign-in answer: every signed-in route needs both, GET too. Every non-GET request must carry header `X-Requested-With: dbsc` (CSRF guard). Every `{wid}` route checks ownership and returns 404 otherwise. Errors: `{ "error": { "code": "...", "message": "..." } }` with 400, 401, 403, 404, 408, 409, 413, 422, 429, 500 or 502 (model or database unreachable). Without sign-in: 401 `UNAUTHORIZED`. Only the host `127.0.0.1` with the app's port is served (`Host: 127.0.0.1:5080`). A `GET` of a page under `localhost:<port>` is answered 307 to the same path on `http://127.0.0.1:<port>`, without a cookie; every other request with that name, and any other name or port, is 400 "Bad Request - Invalid Hostname". Request bodies are limited per route and refused with 413 before they are parsed: 8 KB for `/auth/register`, `/auth/login` and `/auth/password`; 11 MB for an upload and for `PUT knowledge` (1 MB for `PUT knowledge` in public mode); 1 MB for every other route. A JSON body has 20 seconds to arrive (408 `REQUEST_TIMEOUT`). Every answer under `/api` carries `Cache-Control: no-store`. Every response carries `Content-Security-Policy: default-src 'self'; frame-ancestors 'none'`, `X-Content-Type-Options: nosniff` and `Referrer-Policy: no-referrer`. `GET /health/ready` (at the root, not under `/api`) answers 200 `{status: "ready"}` without a sign-in.

**Public mode** ([ADR 0005](adr/0005-hosted-demo.md), section 3) is on when the setting `PublicHost` (one host name, no scheme or port) is set; without it everything above holds as written. It is read once at start, as are `BindAddress` (default `127.0.0.1`), `OwnerEmail` and `OwnerPassword`. The app speaks plain http and a proxy in front of it ends TLS. In public mode:

- Served: a `Host` equal to `PublicHost` (no port or `:443`, letter case ignored). `127.0.0.1:<port>` serves only `GET` or `HEAD /health/ready`. No `localhost` redirect. Everything else is 400. The only forwarded header read is `X-Forwarded-For`, for counting failed sign-ins.
- Failed sign-ins (and wrong current passwords) are counted per email **and client address**: 5 in 15 minutes and that address waits 15 minutes for that email. All addresses together have 100 per email in 15 minutes, then every address waits. The client address is the last entry of `X-Forwarded-For`, which the proxy appends, else the address of the connection; so the app must be reached through the proxy alone. A new password given by the owner clears both counts. Without public mode the count is per email (5) and no forwarded header is read.
- The cookie is `__Host-dbsc` with `Secure`, `HttpOnly`, `SameSite=Strict` and `Path=/`; a cookie `dbsc` is not read. The key header is unchanged.
- A sign-in ends 24 hours after it was made, however much it is used (without public mode: 14 days, renewed while used).
- Every response also carries `Strict-Transport-Security: max-age=31536000`, and the content security policy adds `base-uri 'none'; form-action 'self'`.
- One account has at most 5 workspaces, 10 uploaded files, 5 MB of files, their reports and stored schema knowledge together, 1,000 chat turns (deleting a workspace frees all of these): 422 `DEMO_LIMIT`.
- The history of one account keeps its newest 1,000 lines: each further one drops the oldest, and no query is refused for it. The name and date of a deleted workspace are kept only while one of its lines is.
- A statement gets at most 30 seconds: `timeoutSeconds` over 30 is 400 `INVALID`, and a longer stored one is cut to 30.
- An uploaded file is at most 512 KB, a SQL file 128 KB; PNG, JPG and PDF are refused (422 `BAD_FILE`); a file that would make the stored schema knowledge larger than 768 KB is refused the same way. The same 768 KB holds for every other way of saving it (`PUT knowledge`, `PUT views`, `introspect`): 422 `DEMO_LIMIT`, also when the account's 5 MB would be passed; a save that does not make it larger is always taken. One upload at a time for the owner and one for all other accounts together (409 `BUSY`, before the body is read, with a message that says to try again in a minute); a body that has not arrived within 60 seconds gives the place up.
- One account puts at most 30 new questions an hour to the model on this server: the next is 429 `TOO_MANY`. A saved answer is not counted, nor is a question that is refused because no model can answer. The count is kept in memory, so a restart starts it again.
- Where no model can answer, `ENGINE_NOT_RUNNING` and `NO_MODEL` (and `engine.message` of `GET /ai`) say that the AI model of this demo is not available right now, that saved questions still work and to try again later. Accounts other than the owner read no advice about the machine when the model fails.
- AI options have upper bounds, checked when saved (400 `INVALID`) and when used, so that an older stored value is brought down: `contextTokens` 8192, `maxOutputTokens` 2048, `threads` 2, `modelTimeoutSeconds` 120, `keepAlive` 30m. `GET /ai/options` shows the bounded values and defaults.
- For an account that is not the owner, `GET /ai` has `engine.version` null and `machine` null.
- `POST /ai/load` answers 202 and does nothing when the engine already holds the selected model.
- Nobody can register (403 `REGISTRATION_CLOSED`, `/auth/registration` says `open: false`). With no account, the owner is made from `OwnerEmail` and `OwnerPassword` before the app listens, by the rules of registration; with an account both are ignored.
- The app does not start when `BindAddress` is not a loopback address and `PublicHost` is empty, when `PublicHost` is set and `AllowRegistration` is `true`, or when there is no account and `OwnerEmail` or `OwnerPassword` is missing or invalid.

**A sign-in that ends while its request goes on** (the account is turned off, gets a new password, changes its password or signs out): `ask` (also with a saved answer), `run`, `POST examples` and `PUT views` check again where SQL is sent, and `ask` also before each model call and after the model has answered. Then: 401 `UNAUTHORIZED`, no SQL is sent and, for a waiting question, no model is asked and nothing is stored. A statement already in the database ends by itself. Every signed-in route with a body (JSON or upload) also checks again once the body has arrived: a sign-in that ended while it was on its way is 401 `UNAUTHORIZED`, nothing is stored and no database is reached. Accepted limit: a sign-in that ends after the body was read, while the app waits for the database (`PUT connection`, `POST introspect`) or reads an upload's content, still stores the result.

Error codes: `CSRF`, `BAD_REQUEST`, `INVALID` (400); `BAD_LOGIN`, `UNAUTHORIZED` (401); `FORBIDDEN`, `REGISTRATION_CLOSED`, `ACCOUNT_OFF` (403); `NOT_FOUND` (404); `REQUEST_TIMEOUT`, `UPLOAD_TIMEOUT` (408); `EMAIL_TAKEN`, `HAS_CONNECTION`, `STALE`, `BUSY`, `CLOUD_CHANGED`, `TOO_MANY_PINS` (409); `TOO_LARGE` (413); `DEMO_LIMIT` (422, public mode); `TOO_MANY`, `CLOUD_LIMIT` (429); `ACCOUNT_CAN_WRITE`, `CLOUD_MODEL`, `CLOUD_NO_KEY`, `NO_CONNECTION`, `NO_SCHEMA`, `BAD_FILE`, `OTHER_DATABASE`, `VIEW_INVALID`, `NOT_SAVEABLE`, `NO_MODEL`, `MODEL_NOT_READY`, `CANNOT_DOWNLOAD` (422); `ERROR` (500); `DB_UNREACHABLE`, `ENGINE_NOT_RUNNING`, `MODEL_ERROR` (502).

| Method and path | Body | Returns |
|---|---|---|
| POST /auth/register | email, password (10 to 200) | 201; 403 `REGISTRATION_CLOSED` when an account exists and `AllowRegistration` is not `true` |
| GET /auth/registration | | `{open}`: whether an account can be made; no sign-in. In public mode also `public: true`, by which the page says "this server" and shows the notice of the demo |
| POST /auth/login | email, password | 200 `{email, key}` + cookie `dbsc` (HttpOnly, SameSite=Strict); 403 `ACCOUNT_OFF` "This account is turned off.", only after a right password |
| POST /auth/logout | | 204; every sign-in of the account ends, on every browser |
| GET /auth/me | | `{email, isOwner}` |
| POST /auth/password | current, next (10 to 200) | 200 `{email, key}` + a new cookie; every other sign-in of the account ends. 401 `BAD_LOGIN` for a wrong current password, counted with failed sign-ins (429 `TOO_MANY`); 400 `INVALID` for the length of `next` |
| GET /admin/accounts | | Owner only. `[{id, email, createdAt, workspaces, disabled, isOwner}]`, the owner first, then by id |
| POST /admin/accounts | email | Owner only. 201 `{id, email, password}`, also while registration is closed. The app makes the password; no other answer holds it. 400 `INVALID`; 409 `EMAIL_TAKEN` |
| PUT /admin/accounts/{uid} | disabled | Owner only. 200 with the account as in the list. Turning off ends every sign-in of the account and keeps everything it has. 404 `NOT_FOUND` for an unknown id; 403 `FORBIDDEN` for the owner's own |
| POST /admin/accounts/{uid}/password | | Owner only. 200 `{password}`: a new one. The old one and every sign-in end, and the count of failed sign-ins is cleared. 404 and 403 as above |
| PUT /admin/workspaces/{wid}/prepared | `{}` or nothing | Owner only. 200 `{changed}`: marks any account's workspace as [prepared](#prepared-workspaces); `changed` is `false` when it was marked already. 404 for an unknown id. No route takes the mark away |
| GET /admin/server | | Owner only. `{registrationOpen, dataDir}`; no other setting leaves the app |
| GET /workspaces | | `[{id, name, hasConnection, tableCount, schemaSource?, dialect?, canDelete?}]` ([Without a connection](#a-workspace-without-a-connection)) |
| POST /workspaces | name (1 to 100) | 201 `{id, name}` |
| POST /workspaces/sample | `{}` or nothing | 201 `{id, name}`: the [sample workspace](#sample-workspace). In public mode 422 `DEMO_LIMIT` |
| GET /workspaces/{wid} | | `{id, name, settings, hasConnection, tableCount, schemaSource?, dialect?, schemaFile?, schemaReadAt?, canDelete?}` |
| DELETE /workspaces/{wid} | | 204. Deletes the saved connection with its password, the uploaded files, the schema knowledge and views, the schema as read, conversations, messages and saved questions; keeps the history lines and the name and date. 409 `BUSY` while a question or run of the user goes on, or a statement of the user still works on the database after its request was dropped (nothing is deleted); 404 for another account's, the first account too. In public mode 422 `DEMO_LIMIT` "This workspace was prepared for the demo and cannot be deleted." for a [prepared workspace](#prepared-workspaces) of an account that is not the owner |
| GET /deleted-workspaces | | `[{id, name, deletedAt, queries}]`, newest first: the caller's own history lines of workspaces that are gone, `queries` their count. One that ran no query is not listed. `name` and `deletedAt` are `null` for one deleted before names were kept |
| GET /deleted-workspaces/{wid}/audit?take=100 | | the rows of `GET /workspaces/{wid}/audit`, only the caller's own lines and only of a workspace that is gone (else `[]`); take 1 to 500. No route changes or deletes a line (in public mode the oldest lines beyond 1,000 for an account are dropped) |
| PUT /workspaces/{wid}/connection | kind, host, port, database, username, password, useTls, trustCert | `{readOnly, rights}`; 422 `ACCOUNT_CAN_WRITE` with `error.rights` (nothing saved). Saving deletes the stored catalog: read the schema again. 403 `FORBIDDEN` for another host or port than the first account uses (below). Nothing is saved, and the connection from before stays, when the database cannot be signed in to (a wrong password); so a [prepared workspace](#prepared-workspaces) keeps working |
| GET /workspaces/{wid}/connection | | all fields except password, `hasPassword`, `schemaRead` (false until `introspect` has read this connection); 404 if none |
| DELETE /workspaces/{wid}/connection | | 204: erases the saved connection with its password. The schema as last read stays. 404 if none; 409 `BUSY` while a question or run of the user goes on. Nothing in any database is touched. In public mode 422 `DEMO_LIMIT` "This workspace was prepared for the demo and its connection cannot be removed." for a [prepared workspace](#prepared-workspaces) of an account that is not the owner (nothing changed) |
| PUT /workspaces/{wid}/schema?dialect=postgres\|sqlserver[&mode=add] | multipart `file` (SQL, at most 2 MB) | The schema report ([below](#a-workspace-without-a-connection)); 409 `HAS_CONNECTION`, `BUSY`, `STALE`; 422 `BAD_FILE`, `OTHER_DATABASE` (nothing changed); 400 `INVALID` for another `mode`. In public mode the owner only, at most 128 KB ([below](#a-workspace-without-a-connection)) |
| POST /workspaces/{wid}/introspect | | `{added, removed, tables, joins, differences?}`. Uses the saved connection, so no password is sent; 422 `NO_CONNECTION` without one |
| POST /workspaces/{wid}/sources | multipart file | `{added, updated, unknown, skipped, note}`; 422 `NO_SCHEMA` without a connection or a schema file ("Connect the database first, ..."), before the schema was read ("... Read the schema again.") or when the read found no table. Nothing outside the catalog is kept. One upload at a time per user and 4 in the whole app, one of the 4 kept for the first account, else 409 `BUSY` before the body is read. A body that has not arrived within 60 seconds: 408 `UPLOAD_TIMEOUT`. CSV, JSON, MD, TXT, DOCX, Mermaid, DBML, SQL (DDL: foreign keys and comments only; at most 2 MB), PNG, JPG or PDF. 400 `INVALID` "Choose a file." or "The file is empty."; 413 `TOO_LARGE` "The file is larger than 10 MB.", also when the request is over the whole body limit; 422 `BAD_FILE` for another type or content that cannot be read |
| GET /workspaces/{wid}/sources | | `[{fileName, report, createdAt}]`, newest first |
| GET /workspaces/{wid}/knowledge | | version, doc, viewProblems `{name: reason}`: each confirmed view that no question uses, and why ([Virtual views](#virtual-views)) |
| PUT /workspaces/{wid}/knowledge | version, doc | new version; 400 `INVALID` "The document lists a table or a column twice." (nothing stored); 409 if stale; 422 `NO_SCHEMA` before the schema was read. Tables and columns not in the catalog are dropped. The stored views are kept: `doc.views` of the request is ignored. A meaning (or a table's `usage`) that differs from the stored one is stored with `origin` `user`, whatever was sent. `file` ([File behind a text](#file-behind-a-text)) is not read from the request |
| PUT /workspaces/{wid}/views/{name} | version, meaning, sql, notes, columns `[{name, meaning}]`, confirmed | `{version, view}`: the view as stored; 409 `STALE` or `BUSY`; 422 `VIEW_INVALID`, `NO_CONNECTION` or `NO_SCHEMA` ([Virtual views](#virtual-views)) |
| DELETE /workspaces/{wid}/views/{name}?version=n | | `{version}`; 404 when no view has this name; 409 `STALE`; 400 without `version` |
| PUT /workspaces/{wid}/settings | settings_json shape, notice?, shown? | saved settings; 409 `STALE` ([Workspace settings](#workspace-settings-put-body)) |
| GET /ai | | engine `{id, state, version, message}` (also `remote: true` for an [engine on another host](#an-engine-on-another-host)), machine `{memoryGb, cores, freeDiskGb, message}`, selected, models `[{id, name, model, about, licence, licenceUrl, downloadBytes, memoryMb, state, percent, doneBytes, message}]`, and `cloud` for every account ([Cloud models](#cloud-models)); no key |
| PUT /ai/cloud | on, provider, model, notice | Owner only. 200 with the `cloud` object ([Cloud models](#cloud-models)) |
| PUT /ai/cloud/keys/{provider} | key | Owner only. 204; `provider` is `openrouter` or `ollama-cloud`, else 404; 400 `INVALID` unless 1 to 512 printable ASCII characters (outer blanks trimmed, none inside). Calls nobody |
| DELETE /ai/cloud/keys/{provider} | | Owner only. 204; turns the cloud off when it was that provider's |
| PUT /ai/selected | modelId | Owner only. 204; 422 `MODEL_NOT_READY` |
| POST /ai/models/{id}/download | | Owner only. 202; progress through GET /ai; 422 `CANNOT_DOWNLOAD` |
| DELETE /ai/models/{id}/download | | Owner only. 204, stops a running download (keeps the partial file) |
| POST /ai/load | | 202, prewarm |
| GET /ai/options | | `{options, defaults, canChange}`; `canChange` is true for the owner |
| PUT /ai/options | contextTokens, maxOutputTokens, keepAlive, think, gpuLayers, threads, modelTimeoutSeconds, maxRepairs | Owner only. The saved options; other fields are ignored |
| POST /workspaces/{wid}/ask | conversationId?, question, replyTo?, tables?, notice?, cloudModel?, cloudValues? | AskResponse; `tables` [names the tables to use](#picked-tables); `notice`, `cloudModel` and `cloudValues` are sent when the screen says the question goes to the cloud ([Cloud models](#cloud-models)); 409 `BUSY` while the user's previous question or run goes on, or while 4 database runs are going on in the app (this one can come after the model has answered; a run whose request was dropped counts until its statement has ended on the server or its time limit has passed); 409 `STALE` when the connection, catalog, knowledge or settings of the workspace changed while the question waited for or was with the model, and 404 when the workspace was deleted meanwhile: nothing is run or stored; 401 `UNAUTHORIZED` when the sign-in ended meanwhile (see above) |
| POST /workspaces/{wid}/examples | messageId, sql? or question, sql | 201 `{id, question, period, replaced}`: marked correct, or typed in with its SQL ([Saved queries](#saved-queries)); 400 `INVALID`; 404; 409 `BUSY`; 422 `NOT_SAVEABLE`, `NO_CONNECTION` or `NO_SCHEMA` |
| GET /workspaces/{wid}/examples | | `[{id, question, sql, period, createdAt, problem}]`, newest first |
| DELETE /workspaces/{wid}/examples/{id} | | 204; 404 when the workspace has no row with this id |
| GET /workspaces/{wid}/progress | | `{running, stage, chars, seconds, attempt, typicalSeconds}` ([Progress](#progress)) |
| POST /workspaces/{wid}/run | messageId, sql | AskResponse (user-edited SQL or re-run); 409 `BUSY` as for `/ask` |
| GET /workspaces/{wid}/conversations | | `[{id, title, pinned, lastAt}]`, 20 at most: the pinned ones first, then the rest, each newest first; `lastAt` is when the latest question of the chat was asked |
| GET /workspaces/{wid}/conversations/{cid} | | messages without rows `[{conversationId, messageId, userText, status, sql, explanation, question, assumptions, options, model, details, rating, checkedSql?}]`; `rating` is `"up"`, `"down"` or `null` |
| PUT /workspaces/{wid}/conversations/{cid} | title?, pinned? (one or both) | `{id, title, pinned}` ([Names, pins and ratings](#names-pins-and-ratings)) |
| PUT /workspaces/{wid}/conversations/{cid}/messages/{mid}/rating | rating: `"up"`, `"down"` or `null` | `{messageId, rating}` ([Names, pins and ratings](#names-pins-and-ratings)) |
| GET /workspaces/{wid}/audit?take=100 | | `[{at, sql, verdict, reason, rowCount, ms, model}]`, take 1 to 500 |
| GET /health/ready | | 200 `{status: "ready"}`, no sign-in (also at the root path `/health/ready`) |

No route takes a model file, URL or engine address from the client. A blocked or failed query carries `reason` in the AskResponse. Model errors are 502 `MODEL_ERROR`.

**Database servers (PLAN.md 12.3, F7).** An account that is not the owner reaches only a host and port that a saved connection of the owner uses (host as text without the case of its ASCII letters, port as a number). Else 403 `FORBIDDEN` "Ask the person who installed the app to connect this server first.", before anything is sent to a server. In public mode the database and user must also be those of that saved connection of the owner, letter for letter, and the message is "In this demo only the sample connection can be used.". This holds on `PUT connection`, `POST introspect`, `ask`, `run`, `PUT views` and `POST examples`. A question that waits for the model is checked again before its SQL runs. The routes that only check SQL (`GET knowledge`, `GET examples`) reach no server and are not limited.

The owner is the account with the lowest user id (the first one registered). Every other account gets 403 `FORBIDDEN` "Only the first account on this computer can do this." on the routes marked "Owner only". The owner's account cannot be turned off or reset by a route, and no route deletes an account; it may still read `/ai` and `/ai/options`, call `/ai/load` and ask ([ADR 0004](adr/0004-security-fix-round.md), N1). The engine's port on `127.0.0.1` is the setting `EnginePort` (project `.env` or environment, default 11434), read once at start. Its host is the setting `EngineHost` ([below](#an-engine-on-another-host)). Still open: a local program that takes that port first receives the prompts.

## Sample workspace

`POST /workspaces/sample` makes a workspace from files of the shop sample that are built into the program: the PostgreSQL schema file `shop-postgres.schema.sql` (5 tables), `description.md` and `dictionary.csv`. It is a [workspace without a connection](#a-workspace-without-a-connection): no rows, no database is connected and no model is asked; the two description files are listed as uploaded files. It is named "Sample shop (no database)"; while the account has one of that name, the next is "Sample shop (no database) 2", then 3. In public mode nobody makes one: 422 `DEMO_LIMIT` "This demo does not make sample workspaces."

## Names, pins and ratings

A person does this with their own chats only: another account's workspace, a chat of another workspace, and a `{mid}` that is not an answer of `{cid}` are 404 `NOT_FOUND`. It is the same in public mode.

**Name and pin.** `title` is 1 to 80 characters (Unicode characters, counted after the ends are trimmed) on one line, with at least one character that can be seen (a name of joiners or blanks only is "Type a name.") and none of these: control characters, U+2028, U+2029, the direction characters U+061C, U+200E, U+200F, U+202A to U+202E and U+2066 to U+2069, and U+200B, U+2060 and U+FEFF. The joiners U+200C and U+200D are allowed; `pinned` is `true` or `false`. A field that is left out or `null` keeps its value. A call with both is done whole or not at all. 400 `INVALID`: "Type a name.", "A name is at most 80 characters.", "A name cannot hold line breaks or other control characters.", "Send a name, a pin or both." (a value of the wrong type is 400 too). A workspace has at most 10 pinned chats: an 11th is 409 `TOO_MANY_PINS` "You can pin 10 chats. Unpin one first." Pinning a pinned chat again is accepted.

**Rating.** `rating` must be there: `"up"`, `"down"`, or `null`, which takes it back. Anything else is 400 `INVALID` "A rating is up, down or null." The rating is kept with the turn and returned with the chat. It is put into no prompt.

## Picked tables

`tables` of `POST /workspaces/{wid}/ask` is optional: 1 to 4 table names as `"schema.table"`. Left out or `null`, the question is answered as before. With it, these tables are the ones sent, with the joins between them, their parents and code tables; nothing is asked back and no saved answer is used. 400 `INVALID`, with no model call: "Choose 1 to 4 tables." or "These tables changed. Reload the page." (a name that is no table of the stored knowledge, or one that is excluded).

**Repair on SQL Server.** When the check refused a `LIMIT` and the model is asked again (`maxRepairs` above 0), that second call also says: "SQL Server has no LIMIT. Write SELECT TOP (10) ... , not LIMIT 10."

## An engine on another host

`EngineHost` (project `.env` or environment, default `127.0.0.1`) is a host name or an IP address, without scheme, port or path; anything else and the app does not start. It is read once at start and no route changes it. The app speaks plain http to it, on `EnginePort`, follows no redirect and uses no proxy.

With a host that is not a loopback address (`localhost` counts as this computer) the engine is **remote**:

- `POST` and `DELETE /ai/models/{id}/download` answer 422 `CANNOT_DOWNLOAD`, "The person who runs the server adds models." The app never starts or stops the engine; loading and unloading an installed model stay.
- Only the lightest built-in model is offered: the memory and disk the app can read are not the engine's. It is `ready` when the engine reports it, else `not_installed`; the others are `not_offered`.
- Questions and schema details go to that host. Without public mode some screen texts still say "on this computer".
- `ENGINE_NOT_RUNNING` and `NO_MODEL` do not ask anyone to start the engine.

## Progress

`GET /workspaces/{wid}/progress`: what the signed-in user's own running question, run or save in this workspace does now. With nothing running: `{"running": false, "stage": "", "chars": 0, "seconds": 0, "attempt": 0, "typicalSeconds": 0}`.

| Field | Meaning |
|---|---|
| `stage` | `waiting`: the model is at another question (one question at the model at a time, first come, first served); `model`: with `chars` 0 it loads or reads, above 0 it writes; `database`: the query runs |
| `chars` | characters the model has written in this attempt |
| `seconds` | since the question was taken, waiting included |
| `attempt` | 1, or more for a repair; a repair waits its turn again |
| `typicalSeconds` | how long an answer of the chosen model usually takes, `modelMs + dbMs` without the wait: the middle one of its last 10 answered turns, over all workspaces, rounded up. 0 (show nothing) with fewer than 3, and for a saved query or a run |

A wait has no time limit of its own: it ends with the turn, or when the request is dropped (Cancel), and then nothing of it reaches the model. The model time limit and `details.modelMs` start with the turn.

## Catalog and checks before a run (ADR 0004)

- `introspect` stores the catalog: the tables and columns it found. Nothing else writes it. A query may read the catalog minus what the knowledge document excludes or does not list; the document can only narrow. Without a catalog, `ask`, `run`, `PUT knowledge` and `POST sources` answer 422 `NO_SCHEMA` (also for a data folder made before the catalog).
- Before every run (`ask` and `run`), on the query's own connection, the account is checked again, then the columns of each table the statement reads are compared with the catalog. Either failing gives an AskResponse with `status` `failed` and the reason; the model is not asked to repair it. A change of columns reads: "The database changed since its schema was read. Read the schema again."
- A table with a column marked "Do not use" (or not in the knowledge document) is read as a sub-query of its visible columns, so `*` gives only those. The `sql` of the AskResponse is what was written by the model or user, not that sub-query. A written name of a hidden column, `schema.table.column` for such a table (use an alias), and a table with no visible column answer `status` `blocked`. PostgreSQL then does not group such a table by its primary key alone: the server's error comes back with what to write. Not covered: views that read the column, what the database account can read, and free text that mentions it (ADR 0004, M3 b).
- PostgreSQL: an account that can execute a function in `public` taking one argument that could be a row (composite, domain over composite, `record`, `"any"` or a polymorphic type, counting defaults) is refused with `ACCOUNT_CAN_WRITE`; `error.rights` and the message name the functions. An account that can execute a `SECURITY DEFINER` function behind an operator in `public` or a user-made cast is refused the same way. Revoke `EXECUTE` on them, also from `PUBLIC`. `pg_read_all_data` and `db_datareader` are not refused.

## Saved queries

PLAN.md 11.3, step 5. A question that was marked correct, or saved with SQL a person wrote, is answered again from its stored SQL, with no model call, also with the engine off. It belongs to the workspace, so to its one user.

**Saving** has two forms. A body with both `messageId` and `question`, or with neither, is 400 `INVALID`.

- From a turn (`POST .../examples {"messageId": 7, "sql": "..."}`). `sql` is optional: the SQL the person corrected; without it the SQL of the turn, which then must be `answered`.
- A typed question (`POST .../examples {"question": "...", "sql": "..."}`), with SQL the person wrote. No turn, model or engine is needed. `question` is trimmed and has the limits of `ask` (1 to 2,000 characters, else 400 `INVALID`) and at least one word (else `NOT_SAVEABLE`, since nothing could match it). `sql` is needed. Steps 1 and 2 below do not apply; step 3 on is the same, and "today" is the day of the question for step 6.

In this order, each refusal 422 `NOT_SAVEABLE` with a reason unless said:

1. The turn is in this workspace (else 404) and is the first of its conversation.
2. It used no view (`details.modelSql` is absent).
3. The SQL has 1 to `max_sql_length` characters.
4. 409 `BUSY` while a question, run or save of the user goes on; 422 `NO_CONNECTION` without a connection. At most 100 are saved; one with the same question is replaced and does not count.
5. The SQL is run once (guard, account check, catalog comparison, run), logged with an empty `model`. No rows are returned or stored. A refusal or database error is the reason, and nothing is saved.
6. The stored SQL is what went into the guard, never its printed text. A question about one period (`this month`, `last month`, `this year`, `last year`, `in YYYY`, `in <Month> YYYY`) whose SQL holds that period's dates is stored with `{from}`, `{to}`, `{next}` in their place, so it answers the same question about another month or year. Else the exact words are stored, unless the answer holds fixed dates that would be wrong later, or the question names a period relative to today and the SQL reads no clock.

`period` is `month` or `year` for such a template, else `null`. `replaced` is `true` when an older row for the same question was deleted by this save. `GET .../examples` gives each row with its `createdAt` (UTC; the day it was saved), its `period` and `problem`: `null`, or why the guard would refuse it today (nothing is run; `null` also without a connection and schema).

**Asking.** `ask` looks for a saved question first, except when the question replies to a `clarify` turn. Questions match by their words (case and punctuation apart); a template also matches another period of the same unit. The answer is an AskResponse with `model` `saved`, `explanation` `Saved answer from <day> <Mon> <year>. The question then was: <saved question>` (the local day the row was saved, as `5 Mar 2026`), `assumptions` `["Dates filled in: YYYY-MM-DD to YYYY-MM-DD. Nothing else in the query was updated. Check the SQL. Any other date value in it is as it was on <day> <Mon> <year>."]` for a template and `["The query is exactly as saved. Nothing in it was updated for today."]` otherwise, `details` `null`, `repairs` 0. The SQL is guarded and run like any other and logged with `model` `saved`. When the guard refuses it, or the database error is one the SQL caused, the question goes to the model as if nothing was saved, and the answer's `assumptions` gain `A saved query for this question no longer works.` Every other failure (database not reached, time limit, `The database changed since ...`, no permission) is the answer: `status` `failed`, `model` `saved`, no model call.

## Virtual views

A view is a named `SELECT` of a workspace, added to a query as a `WITH` query; nothing is created in the database (PLAN.md 11.3, step 4). A rename is delete and add.

A view is sent to a model only when the model list gives that model `sendViews`. No built-in model has it, so with them a question's prompt holds no view and `details.views` is absent; SQL that names a usable view still gets it added.

`PUT .../views/{name}` adds the view, or replaces the one of this name, and checks it every time. Request:

```json
{ "version": 3, "meaning": "One row per order", "sql": "SELECT o.id AS order_no FROM public.orders o",
  "notes": ["Cancelled orders are left out"], "columns": [{ "name": "order_no", "meaning": "The order" }],
  "confirmed": true }
```

`version` is that of `GET .../knowledge`, or of the answer of the last change. A field that is left out is empty, `confirmed` false. Of `columns` only the meanings are read, by name; names and types come from the database. Answer 200:

```json
{ "version": 4,
  "view": { "name": "v_orders", "meaning": "One row per order", "sql": "SELECT o.id AS order_no FROM public.orders o",
            "columns": [{ "name": "order_no", "type": "int4", "meaning": "The order" }],
            "notes": ["Cancelled orders are left out"], "confirmed": true, "origin": "user", "checked": "<the SQL the guard printed>" } }
```

The check: the SQL is trimmed and one final `;` removed; the name and limit rules; the guard on the SQL alone, then on `WITH {name} AS ({sql}) SELECT * FROM {name}`; that statement runs for one row, with the workspace's time limit and everything a run has (account check, catalog comparison, database permit, the user's one question or run, one line of the audit log, also when the guard refuses). The first failure answers 422 `{"error": {"code": "VIEW_INVALID", "message": "<reason>"}}` and nothing is stored; a database error is this too, with its message and detail, not 502.

Rules: name `v_` and 1 to 40 of `a-z 0-9 _`, not the name of a table or column of the database; 1 to 40 columns, each `[a-z][a-z0-9_]{0,62}`, once, not the name of a table or view; SQL 4,000 characters and 1,000 tokens; meaning and column meaning 200 characters; 5 notes of 200; 30 views in a workspace.

`viewProblems` of `GET .../knowledge` asks the guard and the names only, never the database. It is empty before a database is connected and its schema read.

## AskResponse

```json
{ "conversationId": 1, "messageId": 7,
  "status": "answered",
  "sql": "SELECT ...", "explanation": "Read from: public.ord_hdr.", "assumptions": [],
  "question": "", "options": [],
  "columns": [{ "name": "total", "type": "numeric" }], "rows": [["1200.50"]],
  "truncated": false, "ms": 84, "model": "qwen3.5:2b-q4_K_M", "repairs": 0, "reason": "",
  "details": { "promptChars": 4200, "tableCount": 6, "tables": ["public.ord_hdr"], "modelCalls": 1, "modelMs": 16000, "dbMs": 84,
               "promptTokens": 1100, "outputTokens": 120, "loadMs": 900, "promptMs": 9000, "outputMs": 6000 } }
```

`checkedSql` (a string) is there on an `answered` and a `not_run` answer, absent otherwise (`blocked`, `failed` and the rest): the checker's printed text of `sql`, the text the app would send to a database. No row limit is added to this text: when the app runs it, it stops reading at the workspace's `maxRows` and sets `truncated`. `sql` is the model's own text, which a database may refuse where `checkedSql` runs; show `checkedSql` on a `not_run` answer (an `answered` one shows `sql`). Saved answers carry it too, and `POST /workspaces/{wid}/run` gives it for the text it ran; it does not change the stored message. Answers stored before this field have none.

`status`: `answered | not_run | clarify | cannot_answer | blocked | failed`. `clarify` (with `question` and `options`) is asked by the app, never by the model (PLAN.md 11.3, step 2): only for a schema too large to send whole, when no table matches a word of the conversation, once per conversation; it has no model call, `model` is empty and `details` is null. The next question of that conversation is sent to the model as `Question: <the first>` and `The user chose: <this one>`; `replyTo` is accepted. `explanation` is written by the app: `Read from: <schema.table, ...>.` for SQL the guard accepted, the model's reason for `cannot_answer`, else empty. When a virtual view was added to the query (PLAN.md 11.3, step 4), `sql` holds it as a `WITH` query, `explanation` is `Read from: <view meanings, or names; >. Tables: <schema.table, ...>.`, `assumptions` are the notes of those views, each once, and `details.modelSql` is the model's own SQL; `details.views` names the views sent. Both fields are absent when there is nothing to say. Else `assumptions` is empty. A reply that cannot be used gives `failed` with a plain `reason` and an extra field `modelReply` (the first 500 characters of the reply; absent otherwise, never stored, not part of `details`). Numbers and dates are sent as strings to keep precision. The app reads one row past the row cap and cuts, so `truncated` is reliable. `truncated` is also true when a result reaches 16 MB of cell text (UTF-8 bytes); the row that would pass it is left out. A cell longer than 2,000 UTF-16 units is cut there and ends with `...` (a PostgreSQL array also when the server cut its text form at 2,001 characters); binary values show their first 64 bytes. Token counts and timings are null where the provider reports none.

## A workspace without a connection

[ADR 0006](adr/0006-workspace-without-connection.md). The schema comes from one SQL file, which is read, never run and not kept.

In public mode `PUT /workspaces/{wid}/schema` is for the owner, on the owner's own workspace. Every other account gets 422 `DEMO_LIMIT` before its file is read. The file is at most 128 KB (413 `TOO_LARGE`), not 2 MB: reading it takes many times its size in memory. The 768 KB of stored schema knowledge and the account's 5 MB hold here too (422 `DEMO_LIMIT`, nothing changed), and one file is read at a time (409 `BUSY`). The questions count in the 30 an hour.

`PUT /workspaces/{wid}/schema` answers:

```json
{ "schemaSource": "file", "dialect": "postgres", "fileName": "shop.sql", "readAt": "2027-01-01T10:00:00.0000000Z",
  "tables": 5, "columns": 23, "joins": 4, "added": 5, "removed": 0, "lostDescriptions": 0,
  "leftOut": [], "skipped": [], "unknown": [], "ignored": 12 }
```

`tables`, `columns` and `joins` count what the file gave. `added` and `removed` count tables against the schema before; descriptions and "Do not use" ticks of tables that stay are kept. `lostDescriptions` counts the descriptions that a person or an uploaded file wrote on columns that a table that stays no longer has: they are gone with the column (also with `mode=add`). The texts of a removed table are not counted; `removed` counts the table. `leftOut` lists tables not taken (`schema.table: why`), `skipped` the start of statements that could not be read, `unknown` keys and comments for a table or column the file does not give, `ignored` the count of statements that say nothing about the schema.

**Add tables** (`mode=add`, a query parameter; left out, the file replaces the schema as before; any other value is 400 `INVALID` "The mode is add, or it is left out."). Tables in the file are added, or take the place of the stored table of the same name (its columns and keys are those of the file; what a person or an uploaded file wrote is kept). All other stored tables stay with their texts. A key in the file may point to a stored table; one without a column list is followed only to a primary key of one column. `ALTER TABLE` and `COMMENT ON` for a table that is not in the file are listed in `unknown`. The database type must be the stored one, else 422 `OTHER_DATABASE` "The stored tables are for PostgreSQL. Choose a file for the same database." (or "SQL Server"). The reader's limits (2,000 tables, 40,000 columns and as many joins: 422 `BAD_FILE`) and the 768 KB of public mode hold for the sum. 409 `STALE` when the schema changed while the file was read. With no stored schema it adds to nothing.

With `mode=add` the answer has two more fields, numbers: `updated` (tables of the file that were stored already) and `kept` (stored tables the file says nothing about). `added` is the new tables, `removed` is 0, and `tables`, `columns` and `joins` still count the file. Without `mode` both fields are absent.

- `schemaSource` on the workspace routes is `file` or `database` (a read of a database, also after the connection was removed). It, `dialect`, `schemaFile` and `schemaReadAt` are left out while no schema is stored; `schemaFile` only for a file.
- `ask` with no connection and a stored schema answers `status` `not_run`: `sql` passed the same check as always, `explanation` says what it reads, `columns` and `rows` are empty, `ms` 0. Nothing is run. The history line has the verdict `not_run`. Without a connection and without a schema: 422 `NO_CONNECTION`.
- `POST run`, `POST examples` and `PUT views` need a connection (422 `NO_CONNECTION`). Questions saved while there was a connection stay and are answered as `not_run`. Their list gives a `problem` against the stored schema, from a file or as last read from the database, in its dialect.
- A read of the schema, from a database or a new file, keeps the stored meaning of a table or column only when its `origin` is not empty (a person or an uploaded details file wrote it). A comment from the database or a schema file has an empty `origin` and follows the new comment, also when that one is gone.
- Saving a connection deletes the schema from the file. After `introspect`, `differences` is there when the read changed the stored schema: `{tablesGone, tablesNew, columnsGone, columnsNew, typesChanged: [{column, was, now}], joinsGone: [{from, to}]}`, names as `schema.table.column`, at most 50 in each list.

## File behind a text

`doc.tables[]`, `doc.tables[].columns[]`, `doc.joins[]` and `doc.glossary[]` of `GET knowledge` may carry `file`: a string, the name of the file the text came from, at most 200 characters, without folders (`/` or `\`) and without these characters, which are dropped: control characters, U+2028, U+2029, the direction characters U+061C, U+200E, U+200F, U+202A to U+202E and U+2066 to U+2069, and U+200B, U+2060 and U+FEFF (the joiners U+200C and U+200D are kept); the names in `GET sources`, `schemaFile` and `fileName` are cleaned the same way. Absent when there is none.

- An upload (`POST sources`) sets it on each meaning, join and glossary word it writes (their `origin` is `dictionary`, or `diagram` for a join from a diagram). A text the upload does not change keeps what it had.
- A schema file (`PUT schema`) sets it on each of its comments (`origin` empty) and keys (`origin` `fk`).
- `PUT knowledge` ignores what is sent. A text that is unchanged keeps the stored name; an edited meaning (or a table's `usage`) loses it. A join keeps it while its `from` and `to` are stored, a glossary word while its `term` and `meaning` are unchanged.
- A read of a database sets no name: a comment from it has none.

## A join marked wrong

A join in `doc.joins` may carry `excluded: true`; absent means false. `PUT knowledge` sets it, and sending `false` or leaving it out sets it back. Such a join is not written into a prompt and not used to pick tables. It stays after a read of the schema (also for a foreign key) and after an upload that names the same join. SQL that uses the join is not refused: the check before a run does not look at it.

## Prepared workspaces

`samples/hosted/prepare.py` marks the workspace it makes ready for each invited account. In public mode that account cannot delete it or remove its connection, because it could not connect the sample again. The two workspace `GET` routes then carry `canDelete: false`; the field is absent otherwise (never `true`), also for the owner, for an unmarked workspace and outside public mode. Everything else about the workspace works as before.

## Cloud models

[ADR 0002](adr/0002-model-sources-local-default-cloud-opt-in.md). Off until the first account turns it on; the model on this computer is the default.

`cloud` of `GET /ai`: `{ on, provider, model, name, notice, hasKey: {"openrouter": bool, "ollama-cloud": bool}, offered: [{provider, model, name}], usage: {callsToday, limit, promptTokens, outputTokens, costMicroUsd}, problem }`. `provider`, `model` and `name` are the last choice, also while `on` is false, else null. `callsToday` counts calls of the computer's local date against `limit` (`CloudDailyLimit`); the tokens and the cost are of the last 30 days; `costMicroUsd` (millionths of a US dollar) is null when no provider reported one. `problem` is a sentence or null. `notice` is an opaque text: send back the one that was shown.

`PUT /ai/cloud`: `{"on": false}` turns it off (other fields are ignored). `{"on": true, provider, model, notice}`: 409 `CLOUD_CHANGED` when `notice` is not the current one; 422 `CLOUD_MODEL` for a model that is not offered; 422 `CLOUD_NO_KEY` without a readable key; then the key is checked (no prompt is sent; 502 `MODEL_ERROR` leaves it off and is recorded in `cloud_calls`). Turning on another provider than the last one, or after a new version of the notice, sets `localOnly` to true and `shareDataValuesCloud` to false in every workspace, and changes `notice`.

`POST /workspaces/{wid}/ask` goes to the cloud only when the cloud is on and the workspace's `localOnly` is false; then 409 `CLOUD_CHANGED`, with nothing sent, unless the screen sends all of the current `notice`, `cloudModel` (the `model` of `cloud` it named) and `cloudValues` (true only when it said that sample values go too: both sharing switches on). The other way round too: when the question would be answered on this computer, sending any of these three is 409 `CLOUD_CHANGED` and no model is asked (a screen sends them only when it said the question leaves). Before each call, the retry and each repair too, the app reads again: sign-in (401), cloud on with the same model (409 `CLOUD_CHANGED`), workspace unchanged and `localOnly` false (409 `STALE`), today's limit (429 `CLOUD_LIMIT`). A provider's error is 502 `MODEL_ERROR` with the app's sentence; nothing falls back to another source. An answer from a cloud model has `model` `openrouter:<model>` or `ollama-cloud:<model>`, and `details.costMicroUsd` when the provider reports a cost. A turn that asked "What is this about?" on a screen whose questions go to the cloud is stored with that `model` (the reply to it takes its question to that provider only); the reply of `ask` itself has `model` "".

## Workspace settings (PUT body)

`maxRows` 1-5000 (default 500), `timeoutSeconds` 1-300 (default 30), `shareDataValues` (default true). With `shareDataValues` false, no stored or uploaded value of a column is written into the prompt (ADR 0004, N2); the values stay in the knowledge document, and free text (meanings, description, glossary) is sent as before. `shareDataValuesCloud` (default and absent false): values also go to a cloud model, only with `shareDataValues` on. `localOnly` (default and absent true): questions are answered on this computer only. A body without the two is read as their defaults. A `PUT` that opens something (changes `localOnly` to false, or `shareDataValuesCloud` to true, or `shareDataValues` to true while `shareDataValuesCloud` is true) must also carry `notice`, the current one of `GET /ai`, and `shown`: `{localOnly, shareDataValues, shareDataValuesCloud}` as the screen showed them (the whole `settings` object may be sent). If either is missing, or differs from what is stored now, the answer is 409 `STALE` "The cloud settings changed. Reload this page, then save." and nothing is saved. So a screen drawn before the workspace was closed again cannot open it. Neither `notice` nor `shown` is stored. Older stored fields are ignored.

`supersetUrl`, `supersetDatabaseId` and `supersetSchema` set "Open in Superset". `supersetUrl` and `supersetDatabaseId` (1 to 2147483647) are both filled or both empty (`""` and `null`, or absent); empty means off. The address is `https://`, or `http://` for `localhost` and `127.0.0.1` only, then a host of letters, digits, dots and hyphens, an optional port and an optional path of letters, digits and `. _ ~ -` (no `.` or `..` part, no empty part): no user name, password, query, fragment, space, backslash or `%`. At most 200 characters; one last `/` is dropped. `supersetSchema` (optional) is at most 128 characters, no control characters. A wrong value is 400 `INVALID` and nothing is saved. A `PUT` without the three clears them; empty ones are left out of the replies. In public mode a filled one is 422 `DEMO_LIMIT`, for the owner too, and stored ones are not returned.

## AI options (PUT /ai/options body; app-wide)

`contextTokens` 2048-262144 (8192), `maxOutputTokens` 128-32768 (512; options saved earlier keep their value), `keepAlive` `0` or a time such as `30s`, `10m`, `1h` (`10m`), `think` (false), `gpuLayers` 0-999 or null, `threads` 1-256 or null, `modelTimeoutSeconds` 10-3600 (300), `maxRepairs` 0-3 (0; options saved earlier keep their value). The engine host and port are not among them (`EngineHost`, `EnginePort`).

## Designed, not built

Asking back by rule with `choices` and `answers` (PLAN.md 9.4.5, 11.3 step 3), `GET /workspaces/{wid}/suggestions`, and a model-engine choice (PLAN.md 9.10). Nothing of them is in the API today.

## Limits and sessions

[ADR 0004](adr/0004-security-fix-round.md), M2 and N3, and PLAN.md 12.3:
- The list of saved questions (`GET /workspaces/{wid}/examples`) is checked two requests at a time in the whole app, in both modes; the others wait and load nothing meanwhile. One account has at most 4 such requests under way, waiting ones included, and all accounts together 16: a further one is 429 `TOO_MANY`.
- One question or run per user and 4 database runs in the whole app. One upload per user and 4 in the app (one kept for the first account, so the other accounts share 3); an upload body has 60 seconds to arrive.
- 5 failed sign-ins for the email of an account within 15 minutes (a wrong current password in `POST /auth/password` counts as one): every sign-in for that email answers 429 `TOO_MANY` for 15 minutes; upper and lower case are one email. An email without an account is counted and answered the same way, and costs one password check, so neither status nor time says whether it has an account. At most 1,000 accounts are counted, in memory, and none with a failed try in the last 15 minutes is dropped: when the table is full, an account not yet in it answers the same 429 until entries age out. Emails without an account have a table of their own, also 1,000: when it is full, the one tried longest ago is forgotten and no new one is refused.
- The first account can always be created. More from the sign-in screen only with `AllowRegistration=true` (project `.env` or environment), read once at start; the owner can add one without it.
- The cookie carries the account's session number, checked on each request; sign-out, turning the account off, a new password from the owner and a change of one's own password raise it.
- The browser sends the cookie to every port of `127.0.0.1`, so the cookie alone is not a sign-in (N4). Each sign-in makes a new key of 32 random bytes, seals it in the cookie and returns it; the page keeps it in `localStorage`, which is apart for each port. A missing or wrong `X-Dbsc-Key` is 401 `UNAUTHORIZED`. A renewed cookie keeps its key. The key is never in a URL, and the server neither stores nor logs it.
- The data folder has mode 0700 and `app.db` 0600 (Unix), corrected at each start.
- Not a route: `./run.command --reset-password <email>` gives an account a new password, for the person who has the files. It is a separate process, so it does not clear a running app's count of failed sign-ins (restart the app, or wait 15 minutes).

Accepted: anyone on this computer can lock an account out for 15 minutes; a restart clears the counts. Still open: someone who fills the table of unknown emails (1,000 other emails) can tell an unknown email from an account by its lock being gone.

The log has one line for each account action (add, turn off, turn on, new password, password change, the reset command): the acting user id (or "reset command"), the action and the account's user id, no email and no secret.
