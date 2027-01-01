# screen re-check after the fixes, and the waiting screen

Date 2026-12-31. Tester: QA. Test and report only. No code was changed.

**Result: all 21 checks passed (A1 to A11, B1 to B10). Two small screen defects were found (F1, F2).** Some checks needed help from my relays; see "Test aids".

## How it was run

- Code: HEAD `cd21e7b`.
- App: `DBSC_PORT=5093 DataDir=<temp folder> AllowRegistration=true EnginePort=5193 CARGO_BUILD_JOBS=6 cargo run --offline --locked -p dbsc-app`.
- Engine relay: port 5193 to Ollama on 11434. Database relay: port 5194 to PostgreSQL on 55432. Both are mine.
- Model: Light (`qwen2.5-coder:1.5b`). Ollama had no model loaded at the start.
- Database: sample `shop`, user `dbsc_ro`, no TLS. The password was read from the project `.env` by a script and typed into the form. It was not printed. Files `dictionary.csv`, `description.md`, `er.mmd` were uploaded for account A.
- Browser: Chromium, headless, Playwright library 1.66.0 from the npx cache. The browser tool servers did not connect. Nothing was installed or downloaded.
- Sizes: 1280x900 and 360x740.
- Accounts: two test accounts, A and B, in two separate browser contexts.
- App log: no `panic`, `ERROR` or `WARN` line.

## Test aids

On this computer a warm answer takes about 1 s (model time 0.7 s), so a user sees "Starting..." and then the answer. To see the stages:

- **Slow:** the engine relay started a question 3 s late and passed the reply on line by line. Used for B1, B2, B4, B8.
- **Hold engine:** the engine relay kept a question back until I let it go. A held question does not reach the model. Used for B5, B6, B7.
- **Hold database:** the database relay kept the app's bytes back. Used for the "Running" stage and A10.
- Settings were changed on screen in the temp copy only: "Keep the model loaded" `0` then `5m`, "AI time limit" 25, 20, then 300.

## Part A: saved questions after the fixes

| # | Check | Result | Evidence |
|---|---|---|---|
| A1 | Save, button, link, focus | Pass | Button `Saved`, disabled. Keyboard save left focus on `See saved questions` (2 px outline). Enter opened the list |
| A2 | Month question, another month | Pass | "Saved answer from 31 Dec 2026. The question then was: How many orders were placed last month?" and "Dates filled in: 2026-03-01 to 2026-03-31. Nothing else in the query was updated." Result 87 |
| A3 | Question with no period | Pass | "The query is exactly as saved. Nothing in it was updated for today." |
| A4 | Saved list texts | Pass | "Saved 31 Dec 2026. Runs the query exactly as saved.", "Only the dates of the month change.", the `{from}, {to} and {next}` note, "To change one, delete it and ask again in a new chat." |
| A5 | Hide `ord_hdr.o_dt` | Pass | "No longer works: o_dt is not a known column here..." and "If you hid this table or column in Schema knowledge, show it again..." Gone after showing the column |
| A6 | Save the same question again | Pass | "Saved. It replaced an older saved question." The list held it once |
| A7 | Delete button names | Pass | `Delete saved question: {question}` on each |
| A8 | Engine relay stopped | Pass | "The AI engine is not running. Start Ollama, then try again." plus "Ollama is the program that runs the AI on this computer. Your saved questions still work." A saved question was still answered |
| A9 | Refused save | Pass | Fixed September dates, and `EXTRACT(MONTH FROM o_dt) = 9`, on the "last month" question: both gave "This answer holds fixed dates that would be wrong later. Ask again with the month and year, then save that answer." |
| A10 | Stopped, and new workspace History | Pass | Cancel in Chat while the database run was held: History shows `Stopped`, "Stopped before the result came back. The database may still have run it." Workspace 2 (9 History entries) was deleted, the new one got number 3, History and Saved were empty. See notes 1 and 2 |
| A11 | Markup in a question | Pass | Plain text in the chip, the answer, "The question then was", the Saved list, the button name and the delete question. 0 `img` or `b` elements, no alert |

## Part B: the waiting screen

| # | Check | Result | Evidence |
|---|---|---|---|
| B1 | Reading, writing, running, seconds | Pass (slow, hold database) | "Reading your question... 0 to 3 s", "Writing the query... 4 to 16 s, 6 to 117 characters", "Running the query... 17 to 19 s" |
| B2 | Model not loaded says Reading | Pass (slow) | With "Keep the model loaded" 0, the question showed "Reading your question" before "Writing" |
| B3 | "Usually about" needs 3 answers | Pass | No line with 1 or 2 stored answers. With 3: "Usually about 15 s on this computer." (15 s because of my slow relay) |
| B4 | Two accounts at once | Pass (slow, run twice) | See below |
| B5 | Waiting one cancels | Pass (hold engine) | B: "Cancelled.", question kept in the box. A went on and answered 27. B asked again and got 8 |
| B6 | Writing one cancels | Pass (hold engine) | B left "Waiting" within 1 s (998 ms, one progress poll) and later answered 9. A: "Cancelled." |
| B7 | Reload while waiting | Pass (hold engine) | B asked again at once, saw "Waiting" again, no error, then answered 8 |
| B8 | Saved answer while another is written | Pass (slow) | B got the saved answer in 81 ms. A was still "Writing the query... 3 s" |
| B9 | Example chips | Pass | New account: 3 generated chips. After saving: saved ones, newest first. A click filled the box, 0 turns sent. The "No longer works" one was not shown |
| B10 | Keyboard, 360 px, console | Pass, see F1 | Chip and Cancel reached and used by keyboard with an outline. `scrollWidth` 360 in Chat, Saved, History. No script error. Console lines were only HTTP 401, 404, 422 and 502, all expected or caused by me |

### B4: what the two accounts showed

- Run 1 (limit 25 s): B showed "Waiting: the AI is answering another question... 0 to 8 s", then "Reading", then "Writing", then the answer. No time-limit message.
- Run 2 (limit 20 s): B waited 18 s, then read and wrote until past 30 s in total, and got its answer. So the time limit does not run during the wait.
- In run 2, A's long question hit the 20 s limit. My slow relay caused that. It is not a defect.

## Findings

### F1 (low): Cancel can be hidden under the question box on a 360 px screen

Steps:
1. Window 360x740. Use a new workspace, so Chat still shows the setup steps above the title.
2. Connect the database, open Chat.
3. Type a question that goes to the model and press Enter.

Seen: the waiting bubble ends under the fixed question box. The Cancel button is covered (button from y 583 to 615, question box starts at y 588, a click there hits the box). Also seen with account B in the two-account run.

Expected: Cancel is visible while the question waits.

It can be reached by scrolling down, and keyboard focus scrolls it into view. In a workspace without the setup steps, only 3 px were covered.

### F2 (low): History draws the model name in a box

Steps:
1. Ask any question, or a saved one.
2. Open History.

Seen: `saved` or `qwen2.5-coder:1.5b` sits in a bordered box that looks like an input field. At 360 px it pushes Copy to a new line.

Expected: plain muted text.

Likely cause: the History span has class `model`, and `web/app.css` line 203 styles `.model` as the AI model card. This was not on the check list.

## Wording and usability notes

1. "Run this SQL" has no Cancel button. It shows only "Checking and running...". So "Stopped" was tried through Cancel in Chat, not through Run this SQL.
2. No screen can delete a workspace. I used the app's own `DELETE /api/workspaces/{id}` from the signed-in page.
3. "The AI did not finish within 20 seconds. Raise the AI time limit in Settings, Advanced, or choose the Light model." Light was already chosen.
4. "Usually about 1 s" stayed on screen while the seconds counted past 10 and 20. It does not include waiting. A user may think the app is stuck.
5. On a fast computer a user sees only "Starting..." or one stage line before the answer. This is fine.
6. After Cancel by keyboard, focus goes to the page body, not to the question box.
7. "How many orders were placed last month?": the small model again wrote a filter up to today, so it also counts this month. I saved November dates through Run this SQL (82). This is a model quality point.

## Not covered

- SQL Server workspace.
- Firefox, Safari, a real phone, a screen reader, dark theme.
- A really slow database query. No heavy statement was sent. The database relay held the run instead.
- The waiting stages with natural timing: they are too short here to see each one.
- How long a browser keeps a waiting request open (waits here were under 30 s).
- Escape and Enter inside the browser's delete question.

## Cleanup

The browser, the app, both relays and my driver were stopped by process id. The temp folder (data, logs, screenshots) was deleted. No screenshot is kept or committed. Ollama and the containers were not touched.
