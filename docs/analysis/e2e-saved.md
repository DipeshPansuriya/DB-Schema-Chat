# screen test of saved questions

Date 2026-12-31. Tester: QA. Test and report only. Nothing was fixed.

**Result: all 13 checks passed. No failure found.** There are wording and usability notes below.

## How it was run

- Code: HEAD `10d7e9c`.
- App: `DBSC_PORT=5091 DataDir=<temp folder> AllowRegistration=true EnginePort=5191 CARGO_BUILD_JOBS=6 cargo run --offline --locked -p dbsc-app`.
- Relay: a small TCP relay of mine from port 5191 to Ollama on 11434. "Engine down" was tried by stopping the relay. Ollama was not touched.
- Model: Light (`qwen2.5-coder:1.5b`).
- Database: sample `shop` on PostgreSQL 127.0.0.1:55432, user `dbsc_ro`, no TLS. The connection was typed into the form. Files `dictionary.csv`, `description.md`, `er.mmd` were uploaded.
- Browser: Chromium 1259, headless, 1280x900 and 360x740. The Playwright and Chrome DevTools tool servers did not connect. I drove the browser with the Playwright library 1.66.0 that was already on this machine (npx cache). Nothing was installed or downloaded.
- The app log had no `panic`, `ERROR` or `WARN` line.

## Checks

| # | Check | Result | Evidence |
|---|---|---|---|
| 1 | Ask, press **This is correct** | Pass | "How many customers are there in each city?" then "Saved. The same question is now answered without the AI." |
| 2 | Same question in a new chat, other case and punctuation | Pass | Badge "Saved answer", no "Written by a small AI" line, 54 ms and 55 ms |
| 3 | Month question saved, asked for other months | Pass | See note A. Last month 82 (2026-11-01 to 11-30), "in March 2026" 87 (03-01 to 03-31), "this month" 71 (12-01 to 12-31). The shown SQL held those dates |
| 4 | Edit SQL, run, save, ask again | Pass | Column `edited_by_qa` and `ORDER BY p_cat DESC` came back as "Saved answer" |
| 5 | Later turn of a chat | Pass | "To save a question, ask it in a new chat." and 0 buttons "This is correct" |
| 6 | Refused save | Pass | Fixed September dates on a "last month" question: "This answer holds fixed dates that would be wrong later." The list did not change. `DELETE FROM` was "Not run: Only a single SELECT is allowed." with no save button |
| 7 | Saved list | Pass | "Works for any month" and "Works for any year", Show SQL, Delete asks once, cancel kept 4 of 4, OK removed one, same list after reload, "Nothing saved yet." when empty and after reload |
| 8 | Hide `ord_hdr.o_dt`, then show it | Pass | List: "No longer works: o_dt is not a known column here..." Ask: AI answered with "A saved query for this question no longer works." After showing the column: "Saved answer", 82 again, warning gone |
| 9 | Engine unreachable | Pass | Saved question answered (61 ms). New question: "The AI engine is not running. Start Ollama, then try again." and "Open AI setup" |
| 10 | Keyboard only | Pass, see note K | Tab reached New chat, This is correct, Saved, Show SQL, Delete, each with a 2 px outline. Space saved. Enter opened Show SQL, Space closed it. Enter and Space opened the Delete question |
| 11 | 360 px wide | Pass | `scrollWidth` 360 in chat and in Saved. Long question, long word and long SQL wrap. A wide result table scrolls inside its own box |
| 12 | HTML in the question | Pass | `<b>bold</b>` and `<img src=x onerror=alert(1)>` show as text in chat, in the "Saved answer" line, in the list and in the delete question. 0 `b`/`img` elements made, no alert |
| 13 | Console and requests | Pass | No script error, no failed connection. 401 before sign-in and 404 `GET /connection` before the first connection are the app's normal requests. 422 (refused save) and 502 (engine down) were caused on purpose |

**Note A.** For "How many orders were placed last month?" the small model wrote `o_dt >= date_trunc('month', CURRENT_DATE - INTERVAL '1 month') AND o_dt < CURRENT_DATE`. That also counts December: 153, not 82. So I ran my own SQL with **Run this SQL** (`o_dt >= DATE '2026-11-01' AND o_dt < DATE '2026-12-01'`) and saved from that result. I did the same for the "last year" question used for "Works for any year" (`2025-01-01` to `2026-01-01`). The AI answer after hiding `o_dt` (check 8) used `ship_dt` and said 127. These are model quality points, not failures of saved questions.

**Note K.** After a save, focus goes to the page body, so no outline shows until the next Tab. The next Tab goes to the next control ("Details"), so the place is not lost. The same happens after opening **Saved** by keyboard: Tab starts again and needs 14 presses to reach the first "Show SQL". The Delete question is the browser's own box. My tool answered it (cancel and OK), so **Escape and Enter inside that box were not tried**.

## Wording and usability notes

1. After "Saved." the button **This is correct** stays active. It looks as if nothing was finished.
2. "Saved." does not say where to find the saved questions. There is no link to **Saved**.
3. "o_dt is not a known column here. Use a column of a table in this query, or name it in the inner query." A user does not know that this means "you hid this column in Schema knowledge".
4. Show SQL in **Saved** shows `'{from}'` and `'{next}'` for a period question. A user will not know what these are.
5. "Saved answer that was marked correct for: How many orders were placed last month?" reads wrong above an answer for March 2026.
6. "This answer holds fixed dates that would be wrong later." does not say what to do next.
7. "Start Ollama" is a technical word. The message also does not say that saved questions still work.
8. Every button in the list is named only "Delete". A screen reader user cannot tell them apart from the button name.
9. When a saved query no longer works, the new AI answer offers **This is correct**. By `docs/API.md` it replaces the old saved query, and the screen does not say so. I did not press it there.

## Not covered

- SQL Server workspace.
- Firefox, Safari, a real phone, a screen reader, dark theme.
- Escape and Enter inside the browser's Delete box.
- A year question written as "in YYYY" at save time.
- The limit of 100 saved questions, and two users.

## Cleanup

The app, the relay and the test browser were stopped by process id. The temp folder (data, logs, screenshots) was deleted. No screenshot is kept or committed.
