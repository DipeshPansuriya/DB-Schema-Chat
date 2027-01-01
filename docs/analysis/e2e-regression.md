# screen regression after the security fix round

Date 2026-12-30. Tester: QA. Test and report only; nothing was fixed.

**Result: all screens opened and worked on both sample databases. The eight old defects D1 to D8 did not reproduce. Two new defects: 1 Medium, 1 Low.** This says nothing about whether the security findings are closed; that is the reviewer's re-check.

## Environment
- Code: HEAD `fde2542` when the app was built and started (a docs commit, `61c5b24`, landed during the run).
- `DBSC_PORT=5082 DataDir=<temp> CARGO_BUILD_JOBS=6 cargo run --offline --locked -p dbsc-app`. Second start added `AllowRegistration=true EnginePort=5187`.
- `EnginePort=5187` was a small relay of mine to Ollama on 11434, so "engine down" could be tried by stopping the relay. Ollama was not touched.
- Both processes were stopped by pid and the temp folder deleted. Neither app log had a `panic`, `ERROR` or `WARN` line.
- Browser: Playwright (Chromium), 1280x900 and 375x812. Model: Light (`qwen2.5-coder:1.5b`), Ollama 0.40.26.
- Databases: shop samples as `dbsc_ro`. PostgreSQL workspaces over no TLS, SQL Server over TLS with trust certificate. Saved connections were made through the API.
- Screenshots: `docs/screenshots/` (git-ignored).

## Checklist

| Check | Result | Screenshot / evidence |
|---|---|---|
| First account: offered on a fresh app; short password refused | Pass | 01, 02 |
| After the first account: "New accounts are closed"; API register 403 `REGISTRATION_CLOSED` | Pass | 03 |
| `AllowRegistration=true`: second account made; duplicate email refused | Pass | 39, 40 |
| Five wrong passwords, sixth says "Too many failed sign-ins for this email"; upper case counts as the same email | Pass | 04 |
| Sign-out: browser Back stays on sign-in; a copied cookie and a second session both get 401 | Pass | curl, 204 then 401 |
| Protected route signed out goes to sign-in | Pass | |
| Second user: empty list; first user's workspace 404 on 11 routes and 3 screens | Pass | 41 |
| Owner chooses the model and can edit AI fields; no engine port field | Pass | 13 |
| Second account: AI controls disabled with "Only the first account can change the AI settings."; 403 on the 4 owner routes | Pass | 42, 43 |
| Second account: asks a question, changes and saves its own limits | Pass | 42, 44 |
| Workspaces: create, tiles, table count, connected badge, switcher, "All workspaces" | Pass | 28 |
| AI setup: both models "Ready", Continue | Pass | 05, 43 |
| Connection: default ports, wrong password on both kinds (plain message) | Pass | 06 |
| Connection: saved state, password not filled back; closed port, TLS mismatch, untrusted certificate | Pass | 33, 34 |
| Connection: line pointing to "Before you connect a real database" | Pass | 33 |
| Workspace with a saved connection and no schema read: plain refusal on Save, ask, run; works after a read | Pass, but see N1 | 07, 29, 30, 32 |
| Files: dictionary, description, ER on both; picker offers `.sql`; text says SQL is read, up to 2 MB | Pass | 08 |
| Files: `.sql` read; 3.5 MB `.sql` refused | Pass | 08 (fk.sql, big3.sql) |
| Files: 10 MB + 1 KB, 11.2 MB and 12 MB all "larger than 10 MB"; empty, `.xlsx`, damaged DOCX refused plainly | Pass | 08 |
| Files: second upload while one runs | Pass (sent from the page's script, not by hand) | 409 `BUSY` "Another file is being read." |
| Review: the "Do not use" sentence, word for word as ADR 0004 | Pass | 09 |
| Review: search, meaning, usage, description, exclude table and column, badges after Save, kept after reload | Pass | 11 |
| Review: remove a join and Save three times | Pass | 10 |
| Review: untick "Confirmed" and keep it; glossary add and clear, HTML shown as text; stale save message | Pass | 12 |
| Review: the page redraws after Save | Pass for joins and badges; see N2 | 47 |
| Excluded column, both databases: `SELECT *` and `x.*` omit it; naming it, in SELECT or WHERE, is refused; `schema.table.column` says to use an alias; whole row refused (PostgreSQL) | Pass | 16-run-1-00 to 06, 16-run-2-00 to 03 |
| Excluded column in model-written SQL | Pass as far as seen: the model listed the other columns only | 15, 26 |
| Excluded table refused; grouping by key alone gives the database message with what to write | Pass | 16-run-1-07, 08 |
| Chat: DELETE, two statements, `pg_sleep`, `string_agg`, empty SQL, unknown column: refused or plain error | Pass | 16-run |
| Chat: date written as a plain string against a date column runs, both | Pass | 16-run-1-13, 16-run-2-08 |
| SQL Server: `'München'` refused ("Write a text that is not plain ASCII as N'...'"), `N'München'` runs | Pass | 16-run-2-05, 06 |
| Long cell cut at 2,000 characters and ends with `...`, both | Pass | 17 |
| Second Run while the same user's question runs: "Wait for the previous question to finish." | Pass | 18 |
| Chat: answer with rows, Show SQL, Edit, Done, Run this SQL, Copy, Details | Pass | 15 |
| Chat: waiting, Cancel keeps the question, next question works; reopen without rows; New chat | Pass | 14, 20, 21 |
| Chat: "Cut at 5 rows." with max rows 5 | Pass | 27 |
| Chat and AI setup with the engine down (question kept) | Pass | 36, 37 |
| History: run, blocked and error entries, newest first, Copy | Pass | 22, 23 |
| Settings: number boxes have accessible names "Max rows", "Query timeout (seconds)" | Pass | accessibility tree; 13 |
| Settings: engine line goes to "(not running)" on Save and back on "Try again" | Pass | 35, 38 |
| Settings: slider and box, kept after reload, per workspace, invalid value opens Advanced, Reset to defaults | Pass | 24 |
| "Share data values" off: question still works | Pass. The screen shows only the size sent (2,556 characters against 2,600 with sharing on, same question), not the text, so that values are left out cannot be checked on screen | 26 |
| Theme Auto, Light, Dark; kept after reload; Auto follows the system | Pass | 46 |
| Phone 375 px: sign-in, workspaces and 7 workspace screens, no sideways page scroll | Pass | 45 |
| Skip to content, unknown route, unknown workspace id | Pass | |
| Browser console and requests | Pass. No script error. See the note below | |

Console and requests: every error line was a 4xx or 502 answer to something tried on purpose, or a 404 `GET /connection` for a workspace with no connection yet. The aborted requests came from the test's own page reloads; moving between screens in the app gave none.

## Old defects

| # | Old defect | Now | Screenshot |
|---|---|---|---|
| D1 | Saving again after removing a join deletes other joins | Fixed: 3 saves, 4 joins to 3 and stays 3, both databases | 10-review-1, 10-review-2 |
| D2 | "Do not use" column still queried and shown | Fixed for the statements above, both databases | 16-run-1-00, 01; 16-run-2-01 |
| D3 | Files screen said SQL files are not read | Fixed | 08-files-1-fk.sql |
| D4 | File over 11 MB got "The request is not valid." | Fixed | 08-files-1-big11, big12 |
| D5 | Number boxes without a label | Fixed (accessibility tree; no screen reader was run) | 13 |
| D6 | Engine line stale | Fixed | 35, 38 |
| D7 | Schema knowledge did not redraw after Save | Fixed for joins and badges; one leftover, N2 | 11, 10 |
| D8 | Empty file got "Choose a file." | Fixed: "The file is empty." | 08-files-1-empty.csv |

## New defects

### N1 Medium: "Read the schema again" has no way to do it on screen
- Steps: a workspace with a saved connection and knowledge but no stored schema read (the state after the update). Made here by saving the connection through the API without `introspect`. Open Schema knowledge and press Save changes, or run SQL in Chat.
- Expected: a plain message, and the user can then make it work (ADR 0004, Consequences: "Existing workspaces must read the schema again"; `docs/API.md`, "Catalog and checks before a run").
- Actual: "The schema of this database has not been read yet. Read the schema again." No screen has a button, link or hint for this. The only way is Connection, type the password again, "Test and save". The workspace tile still says "Connected" and Chat looks ready.
- Same state, related wording: Files says "Connect the database first, so uploads can be matched to real tables." although a connection is saved (seen before the first read; `crates/dbsc-web/src/sources.rs:167`). A workspace with no knowledge yet shows "No tables yet. Connect a database first." on Schema knowledge (`web/app.js`, `review`).
- Screenshots: `29-upgraded-review-save.png`, `30-upgraded-run-full.png`, `31-upgraded-connection.png`, `07-noschema-review.png`.
- Likely cause: screen (no control or pointer for `introspect` on its own).
- Note: an older data folder from before this update was not used; the state was reproduced as above.

### N2 Low: an emptied glossary term stays on screen after Save
- Steps: Schema knowledge, Add a term, type a term, Save changes, empty the term, Save changes.
- Expected: the screen shows what was saved (the redraw asked for in D7).
- Actual: "Saved.", the stored glossary is empty, and the empty Term and Meaning boxes stay until reload.
- Screenshot: `47-review-emptied-term.png`.
- Likely cause: screen (high); `addTerm` in `web/app.js` pushes no entry to `shows`.

## Observations, not counted
- Light model: 3 questions ended with "The model reply was cut off. Raise the longest answer in Settings, Advanced." (one with repair attempts at 0). The box keeps the question. Answer quality was not under test.
- A written text over 1,000 characters in edited SQL is refused with a plain message.
- The sign-in screen keeps the previous screen's tab title (for example "Chat - DB Schema Chat"); `route()` sets no title when signed out.
- Unchanged from the first screen test: after "Run this SQL" the card keeps the first badge and explanation; DESIGN shows data sharing under the Chat box and the screen does not.

## Not tested (UNVERIFIED)
- Model download, Stop, verifying, failed, too little memory or disk, no model ready.
- The clarify flow (this run used the Light model only; it passed with Standard in the first screen test). "Unconfirmed guess" badge (the samples had none).
- Refusal of an account that can write, or that can execute a function in `public` taking a row.
- "The database changed since its schema was read." (needs a change to a database).
- Excluded column in a model-written `SELECT *` (the model did not write one); views over an excluded column.
- SQL Server N'...' rule with a matching row (the sample has no non-English value; `N'München'` returned 0 rows).
- 4 database runs at once, the 16 MB result cut, query and AI time limits, database unreachable during a question.
- The 15 minute lockout running out, the 1,000 email cap.
- Drag and drop, "Copy failed", session expiry, a real screen reader, browsers other than Chromium.
- Workspace and conversation delete (no screen control).
