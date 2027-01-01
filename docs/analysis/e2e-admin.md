# screen checks of the admin part

Date 2026-12-31. Tester: QA. Test and report only. No code was changed.

**Result: 26 Pass, 2 Fail, 1 Not run.** Both failures are low: a narrow-window layout and one technical message. No defect blocks use.

## How it was run

- Code: HEAD `d085c16`, built with `CARGO_BUILD_JOBS=6 cargo build --offline --locked -p dbsc-app`. Commits made during the run (up to `8c8dace`, among them `a337d01` on uploads) were not tested.
- App: `DBSC_PORT=5097 DataDir=<new temp folder> EnginePort=5197`, registration at its default. Started once with `AllowRegistration=true` to make the first account and see the warning.
- Browser: Chromium through the Playwright tool, 1280x900 and 360x740. Separate contexts for the two accounts.
- Model: Light (`qwen2.5-coder:1.5b`). 8 questions asked in total. Database: sample `shop`, user `dbsc_ro`, no TLS. The connection was saved by a script that read the password from `.env`; it was not printed or typed in the browser.
- Test aids: my relay 5197 to Ollama (to hold a question) and my relay 5194 to PostgreSQL 55432 (to hold a statement). The connections used port 5194.
- No database connection and no question before 13:58. No statement of my own on a database. No Docker command.
- An earlier run of the same day was cut off by a Mac restart. This table is the new run only.
- End: my three processes stopped, ports 5097, 5197 and 5194 free, temp folder deleted. The app log had no `panic` or `ERROR`; one `WARN` from my 10 second AI time limit.

## Checks

| # | What I did | What I saw | Result |
|---|---|---|---|
| 0 | Opened `http://localhost:5097/#/admin`; curl with the same name | Browser ended on `127.0.0.1:5097/#/admin`, cookie only for `127.0.0.1`. Curl: page 307 to `127.0.0.1`, API 400 | Pass |
| 1a | First account and second account open Admin | First: five sections. Second: My workspaces, Deleted workspaces, My password only; no request to any `/admin` route | Pass |
| 1b | Server section, registration closed and open | "Closed"; "Open: anyone on this computer can make an account"; data folder path shown | Pass |
| 1c | Two workspaces without a database | Both listed, "0 tables", "Not connected" | Pass |
| 2a | Add a person with registration closed, Copy, sign in as them, change password | Password shown once with Copy and "Give it to the person. They can change it under Admin."; clipboard held it; "Password changed. Your other sign-ins have ended."; new one works, old gives "Email or password is wrong." | Pass |
| 2b | Wrong current password; too short new one | Stays on Admin and signed in, also after reload: "The current password is wrong."; "Password needs at least 10 characters." | Pass |
| 3a | Turn off while signed in, then on | Next click: sign-in screen, key removed; right password "This account is turned off.", wrong one "Email or password is wrong."; after Turn on the workspace is there; own row has no button | Pass |
| 3b | Give a new password while they are signed in twice | Both browsers go to sign-in; old password fails, new one works | Pass |
| 3c | Turn off while their question waits | Page went to sign-in without a click (progress call 401), key removed; no conversation and no History line after | Pass |
| 5a | Two tabs, sign out in one | Both worked; the other tab went to sign-in by itself, key removed | Pass |
| 5b | Cookie kept, key removed (as after an update) | Asked to sign in once, then stays signed in | Pass |
| 5c | Sign out while the app is stopped | Sign-in screen, key removed | Pass |
| 6 | Cookie copied into a fresh browser, no key | Sign-in screen, calls 401; the first browser stayed signed in | Pass |
| 5d | Leave Admin after a password was shown | Not in the page, localStorage, sessionStorage, address or IndexedDB | Pass |
| 7a | Keyboard only: Tab order, Enter, Escape, Delete box | All controls reached with a visible outline; focus goes into the box; Escape and Cancel return it to Delete; Enter with a wrong name does nothing; Enter with the right name deletes | Pass |
| 7b | 360 px wide | No sideways page scroll; the box fits; the table scrolls and its buttons are reached. Server values sit in a 47 px column (D1) | **Fail** |
| 7c | Dark theme | Box, red button and error message readable (contrast of box text 14.5, button 8.6, first run) | Pass |
| 7d | Plain words on every message | All plain except "Failed to fetch" when the app is stopped (D2) | **Fail** |
| 4a | Delete box, wrong name (`scra`, `SCRAP`) | Button stays off | Pass |
| 4b | Delete while a question waits; delete after Cancel of a run still held on the server | Both: "A question is still running. Wait until it has ended, then delete." | Pass |
| 4c | Delete `shop` | "The workspace shop was deleted."; gone from picker and list; old address "Not found."; Deleted workspaces: "shop, Deleted 31 Dec 2026. 8 queries."; Show queries lists 8 | Pass |
| 4d | Second account looks | Its Deleted workspaces is empty; `#/admin/deleted/1` shows no line and not the name | Pass |
| 8 | Second account: port 55999, `localhost`, and "Read the schema again" after the first account moved to another port | All: "Ask the person who installed the app to connect this server first." With the first account's host and port it connects | Pass |
| 9a | "Run this SQL", then Cancel | "Checking and running..." with Cancel; "Cancelled."; History "Stopped" with "The database may still have run it."; no late result; focus in the question box | Pass |
| 9b | "Usually about" line | "Usually about 1 s on this computer." at 0 s, gone at 2 s | Pass |
| 9c | Cancel of a question | "Cancelled.", question kept, focus in the question box | Pass |
| 10a | Free answer, saved answer | "Draft" and "Draft from a small AI on this computer. It is often wrong..."; after "This is correct" the same question shows "Saved answer" and none of the draft text | Pass |
| 10b | STALE message | The 8 questions were used up | Not run |
| 10c | AI time limit 10 s with a held question, Light chosen | "The AI did not finish within 10 seconds. Raise the AI time limit in Settings, Advanced." No Light advice | Pass |

## Defects

### D1 (wrong, low): the Server section is squeezed at 360 px

1. Window 360 px wide, sign in as the first account, open Admin.
2. Scroll to Server.

Expected: the data folder path can be read. Actual: the value column is 47 px wide; the path wraps every 5 or 6 characters and is 275 px tall. Screenshot `r2-admin-360-dark-full.png`.

### D2 (wording): "Failed to fetch" on the sign-in screen

1. Open the sign-in screen and stop the app.
2. Type email and password, press Continue.

Expected: plain words, for example that the app is not running. Actual: "Failed to fetch".

## Notes (not counted)

- At 360 px the People table scrolls sideways. With "Turn off" in view the email is out of view, so a user cannot see whose row the button is on (`r2-admin-360-dark-table.png`).
- A saved answer shows two badges, "Answered" and "Saved answer", and the line "The query is exactly as saved..." stands under the heading "Assumed".
- The Delete box accepts the name with a space after it.
- Sign out with the app stopped shows the sign-in screen with no word that the app is not running.
- From code, not seen on screen: the time-limit message also tells a second account to raise the limit in Settings, which only the first account can do.

## Screenshots

Screenshots are kept outside this repository (no images are committed): `r2-admin-360-dark-full.png`, `r2-admin-360-dark-table.png`, `r2-delete-box-360-dark.png`. The files without `r2-` are from the cut-off run.
