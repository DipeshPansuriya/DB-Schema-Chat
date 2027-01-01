# screen test of the app on the Rust backend

Date 2026-12-30. Tester: QA. Test and report only; nothing was fixed.

**Result: every screen opened and worked on both sample databases, with 2 high, 1 medium and 5 low defects.** None of them is a proven regression from the Rust port. The one change in behaviour (D3) is a new backend feature the screens do not offer.

## Environment
- `DBSC_PORT=5082 DataDir=<temp folder> CARGO_BUILD_JOBS=6 cargo run --offline --locked -p dbsc-app`, started 10:56 UTC. The app was stopped by pid and the temp folder deleted.
- Code: commit `ef73385` plus other agents' uncommitted `dbsc-guard` and `dbsc-db` changes at that moment. `main` has moved since; commits after that were not tested.
- Browser: Playwright (Chromium), 1280x900, and 375x812 for the phone check.
- Databases: the shop samples, PostgreSQL (workspace "Shop PG") and SQL Server ("Shop MSSQL"), user `dbsc_ro`.
- AI: Ollama 0.40.26, Light model. Standard was used for the clarify flow only.
- The two saved connections were created through the HTTP API, so the password never went through the browser.
- Screenshots: `docs/screenshots/` (git-ignored).

## Checklist

| Screen / control | Result | Note / screenshot |
|---|---|---|
| Sign up (short password, duplicate email, success) | Pass | 01, 02 |
| Sign in, wrong password, sign out, protected route when signed out | Pass | 03 |
| Second user: empty list; first user's workspace gives 404 (8 routes, 3 screens) | Pass | 50, 51 |
| Workspaces: create, tiles, table count, connected badge, tile link | Pass | 02, 09 |
| Workspace switcher with two workspaces, "All workspaces" | Pass | |
| Setup steps shown before the first conversation, gone after | Pass | |
| AI setup: both models "Ready", choose Light, Continue | Pass | 04, 06 |
| AI setup and Settings with engine not running (banner, Try again) | Pass | 45 |
| Connection: form, default port per kind, saved state, password not filled back | Pass | 10, 11 |
| Connection: wrong password on both kinds (plain message, no server text) | Pass | 07, 08 |
| Connection: TLS mismatch, untrusted certificate, closed port (plain message) | Pass | |
| Saved connection tested again and schema read, both kinds | Pass (API, not the button) | 6 tables, 3 foreign keys each |
| Files: dictionary.csv, description.md, er.mmd on both kinds | Pass | 13, 18 |
| Files: JSON, TXT, DOCX, DBML, .mermaid, PNG, JPG, JPEG, PDF | Pass | 13 |
| Files: refusals for .xlsx, damaged DOCX/PNG/JSON/PDF, wrong CSV header, non-text TXT | Pass | 14 |
| Files: .sql over 2 MB, file over 10 MB | Pass | 14, 15 |
| Files: file over 11 MB | Fail | D4 |
| Files: empty file | Fail | D8 |
| Files: .sql upload | Fail (screen says not read) | D3, 17 |
| Files: upload before a connection (plain message) | Pass | |
| Review: table cards, search, description, table/column meaning, usage, kept after reload | Pass | 19, 20, 21 |
| Review: exclude a table; blocked when queried, absent from the prompt | Pass | |
| Review: exclude a column; absent from the prompt | Pass | |
| Review: exclude a column; never used in a query | Fail | D2 |
| Review: confirm a guessed join; reject (remove) a join, one save | Pass | |
| Review: remove a join, then save again | Fail | D1, 24 |
| Review: add and clear a glossary term, HTML shown as text, stale save message | Pass | 23 |
| Review: list and badges right after Save | Fail | D7 |
| Chat: empty state, example chips fill the box only | Pass | 25 |
| Chat: waiting (stage, characters), Cancel keeps the question, next question works | Pass | 26, 38 |
| Chat: answer with rows, both kinds; numbers, dates, nulls | Pass | 32, 37, 40 |
| Chat: Show SQL, Edit, Done, Run this SQL, Copy | Pass | 32 |
| Chat: DELETE, two statements, `pg_sleep`, excluded table refused and not run | Pass | 34, 39 |
| Chat: database error on edited SQL, empty SQL | Pass | |
| Chat: "Cut at N rows." with max rows 5 | Pass | 47 |
| Chat: clarify, pick an option, type a reply, third round ends | Pass (Standard) | 41, 42 |
| Chat: Details panel | Pass | 32 |
| Chat: new chat, switch conversations, reopen without rows, run again | Pass | 36 |
| Chat: engine not running, no connection (question kept) | Pass | 46, 53 |
| History: entries for run, blocked, error; newest first; Copy; empty state | Pass | 43. The screen has no other action |
| Settings: model radio, both sliders and boxes, every Advanced field, share switch, think | Pass | 29, 31 |
| Settings: values kept after reload; limits per workspace, AI options app-wide | Pass | |
| Settings: Reset to defaults, invalid value opens Advanced | Pass | 30 |
| Settings: labels on the number boxes | Fail | D5 |
| Settings: engine line after Save | Fail | D6, 44 |
| Theme Auto, Light, Dark; kept after reload; Auto follows the system | Pass | 48 |
| Phone width 375: all screens, no sideways scroll | Pass | 49, 54 |
| Skip to content link, unknown route | Pass | |
| Console and network | Pass | Only the expected 4xx/502 answers; no script error; no panic or error in the app log |

## Defects

### D1 High: saving again after removing a join deletes other joins
- Steps: Schema knowledge, tick "Remove" on a join that is not a foreign key, Save changes, then Save changes again without reloading.
- Expected: only the ticked join is removed (DESIGN "Schema knowledge"; FR-07).
- Actual: every further Save deletes the last join in the list, and says "Saved.". On SQL Server: first save removed the ticked join; second removed `v_order_total.o_id -> ord_hdr.o_id`; third removed the dictionary join `pay_txn.o_id -> ord_hdr.o_id`. The screen still lists all of them until reload. With only foreign keys left, further saves would remove those too (UNVERIFIED; re-reading the schema should bring foreign keys back).
- Screenshot: `24-review-save-twice-loses-joins.png`.
- Cause: the screen, not the backend (high confidence). `web/app.js` `review`: `doc.joins.splice(doc.joins.indexOf(j), 1)` runs again with index -1. The backend stores what it is sent. The old front end is the same file.

### D2 High: a column marked "Do not use" is still queried and shown
- Steps: exclude `cust_mst.c_seg`, save. In Chat run `SELECT c_seg FROM dbo.cust_mst` through Edit and Run this SQL (or `SELECT c_id, c_seg FROM public.cust_mst`).
- Expected: FR-07, "excluded items never reach the model or a query".
- Actual: the query runs and returns the values (50 rows). `SELECT *` also returns `c_seg`, including in model-written SQL. The column is correctly left out of the model prompt.
- Screenshot: `33-chat-mssql-select-star-shows-excluded.png`.
- Cause: backend (high). `crates/dbsc-web/src/ask.rs` `allowed()` filters excluded tables only. The old backend did the same (`AskService.cs` at `dotnet-final`), so it is not a port regression.

### D3 Medium: the Files screen says SQL files are not read, but they are
- Steps: Files; the picker does not offer `.sql` and the text says "SQL (DDL) files are not read yet". Give it a `.sql` file anyway.
- Expected: FR-05 lists DDL upload; the screen and backend agree.
- Actual: the file is accepted and merged ("0 added, 1 updated. Not in the database: zz_only_in_file"). The refusal message for other types also leaves SQL out of its list.
- Screenshot: `12-files-empty.png`, `17-files-sql.png`.
- Cause: the backend gained DDL import and the screen was not updated (high).

### D4 Low: a file over 11 MB gets "The request is not valid."
- Steps: upload a 12 MB text file.
- Expected: 413 `TOO_LARGE`, "The file is larger than 10 MB." (API.md).
- Actual: 400, "The request is not valid.". A 10 MB + 1 KB file gets the right message.
- Screenshot: `16-files-12mb.png`.
- Cause: backend (high); `sources.rs` maps the body-limit error to `bad_request`. The old `Program.cs` did the same.

### D5 Low: "Max rows" and "Query timeout" number boxes have no label
- Expected: labelled inputs (PRD 5).
- Actual: the visible label belongs to the slider; the number box has no accessible name.
- Screenshot: `29-settings.png` (not visible in the picture; shown by the accessibility tree).
- Cause: screen (high); `slider()` in `web/app.js`.

### D6 Low: the engine line under Advanced goes stale
- Steps: Settings, change the engine port to a closed port, Save.
- Expected: the line says the engine is not running.
- Actual: "Engine: Ollama 0.40.26." stays, under a banner saying the engine is not running. A reload was not checked for this line.
- Screenshot: `44-settings-engine-down.png`.
- Cause: screen (high); the line is built once.

### D7 Low: Schema knowledge does not redraw after Save
- Actual: a removed join stays listed and a newly excluded table has no "Excluded" badge until reload.
- Screenshot: `22-review-saved-w1.png`.
- Cause: screen (high).

### D8 Low: an empty file gets "Choose a file."
- Steps: upload a 0-byte `empty.csv`.
- Expected: a message saying the file is empty.
- Actual: "Choose a file.", although one was chosen.
- Screenshot: `14-files-refused-bigsql.png` (the run covered it; the picture shows the last message of that batch).
- Cause: backend (high); the old backend used the same text.

## Observations, not counted as defects
- **Light model often fails outright.** 6 questions ended in "The model reply was cut off. Raise the longest answer in Settings, Advanced." and 5 were answered. One failing reply was captured: `status` and `sql` were complete, then `tables_used` repeated `public.cust_mst.c_id` until the 2048-token limit. The request options sent to Ollama match the old `OllamaEngine.cs`, so the backend is not shown to be the cause; the schema prompt text was not compared. The advice to raise the limit does not help with a looping reply. Worth passing to the model-test owner.
- After "Run this SQL" the card keeps the original badge, explanation and Details, even when the new SQL is refused.
- DESIGN says data sharing is shown under the Chat box; it is not. The Phase 2 items in DESIGN (saved answers, "Written by a small AI" line, views) are not built.

## Not tested (UNVERIFIED)
- Model download, Stop, verifying, failed, too little memory or disk, no model ready (both models were already present).
- Refusal of an account that can write, with its rights list (only the read-only user was used).
- Query timeout, AI time limit, database unreachable during a question, "busy" (no heavy queries allowed).
- Drag and drop onto the file area, "Copy failed", session expiry, the "Next:" links, browsers other than Chromium.
- Workspace and conversation delete: the screens offer neither.
