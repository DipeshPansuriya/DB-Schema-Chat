# screen checks of the cloud part on the fake cloud

Date 2026-12-31. Tester: QA. Test and report only. No code was changed.

**Result: 31 Pass, 2 Fail, 3 Not run.** Both failures are low. In all cases seen, nothing went to the (fake) cloud that the screen had not named.

## How it was run

- Code: HEAD `b1433ed`. Another agent committed `5d6a350` (documents only) during the run.
- App: the ignored test `serve_a_fake_cloud_for_screen_checks`, run with `CARGO_BUILD_JOBS=6 cargo test -p dbsc-web --offline --locked --test cloud serve_a_fake_cloud -- --ignored --nocapture`. Fake database, fake local model, fake providers. Opened as `http://127.0.0.1:53509`.
- Browser: Chromium through the Playwright tool, 1280x900 and 360x740. Separate contexts for the two accounts.
- Keys: made-up strings. No `.env` read, no real provider, no Docker, no model measurement.
- Some asks and settings calls were made by script from the signed-in page (the 100 calls for the daily limit, the race for the STALE message).
- **Browser-side stubs** (marked "stub" below): answers of `/api/ai` and `/ask` were changed or made up in one tab. They show how the screen draws a value. They prove nothing about the server.
- End: server stopped by its process id, port 53509 free, its temp folder deleted.

## Checks

| # | What I did | What I saw | Result |
|---|---|---|---|
| A1 | First account opens AI setup | Cloud AI card, "Off. Every question is answered on this computer." | Pass |
| A2 | Second account opens the card; calls save key, turn on, remove key, turn off | No control, "Only the first account can change the AI settings."; all four calls 403 `FORBIDDEN` | Pass |
| A3 | Saved a key; searched the page and every `/api` answer | Key boxes empty, badge "Key stored"; key not in the DOM or any answer | Pass |
| A4 | Settings of both new workspaces | `localOnly` true, sample values for the cloud false; on screen (cloud on) "this computer only" ticked, values unticked and off | Pass |
| B1 | Turn on without a key, then with a key | Button off with "Save a key for ... first."; the notice is shown first, focus on "Keep on this computer"; Escape leaves it off | Pass |
| B2 | Card after turning on | "On: Alpha at OpenRouter.", "0 of 100", "The daily limit is shared by all accounts." | Pass |
| C1 | Unticked "this computer only" | Notice box first; "Keep on this computer" keeps the tick; "Allow" then Save: "Saved.", still unticked after reload | Pass |
| C2 | Ticked sample values | Notice box first; saved and still ticked after reload | Pass |
| C3 | Ask screen before asking | "Alpha at OpenRouter. Your question leaves this computer." and, with values, "Your question and sample values leave this computer." | Pass |
| C4 | Asked | "Written by Alpha at OpenRouter." History shows `openrouter:maker/alpha`. The answer itself shows the display names, not the `provider:model` id | Pass |
| C5 | Cost and tokens line under an answer | The fake reports no usage, so no line. Stub: "Sent to OpenRouter, ... : 1200 tokens in, 34 out, cost $0.0012" | Not run |
| D1 | Two tabs; tab 2 ticks "this computer only"; tab 1 changes Max rows and AI time limit, Save | 409 `STALE`, "The cloud settings changed. Reload this page, then save."; still "this computer only"; rows 500 and time limit 300 unchanged; Reload draws the stored values | Pass |
| D2 | Same with the sample values box (tab 2 unticks, tab 1 still ticked) | Same message; values stay off; nothing half saved; Reload shows both unticked | Pass |
| E1 | Ask screen open; another tab ticks sample values; ask | 409 `CLOUD_CHANGED`, "The cloud settings changed. Reload this page and ask again.", Reload button; calls today unchanged | Pass |
| E2 | Ask screen says local; another tab allows the cloud; ask | Same refusal; calls unchanged | Pass |
| E3 | First account changes the model, owner allows again; ask in the old tab | Same refusal; calls unchanged | Pass |
| E4 | First account changes the model (this closes every workspace); ask in the old tab | Not refused: answered by the local model, calls unchanged. The line under the box and the side bar still say it goes to OpenRouter (D1 below) | **Fail** |
| F1 | Ticked "this computer only", opened Ask | "Light AI, on this computer"; side bar "This workspace is answered on this computer only."; local answer | Pass |
| F2 | First account turns the cloud off | Card "Off"; no "Where questions are answered" card; both accounts' Ask screens say local | Pass |
| F3 | Removed the key of the provider in use | Cloud off, "No key", local answers, calls unchanged | Pass |
| G1 | 100 cloud questions, then one more from each account | 429 `CLOUD_LIMIT`, "Today's limit of 100 cloud questions is used up. Saved questions still work. It starts again tomorrow."; the question stays in the box | Pass |
| G2 | At the limit: a "this computer only" workspace; then the saved question with the cloud allowed again | Local answer 200; "Saved answer" 200 | Pass |
| G3 | Turn on a model of a provider without a key | 422 `CLOUD_NO_KEY`, "Save a key for Ollama Cloud first."; button off with the same words | Pass |
| G4 | Provider error on a question | The fake cannot be made to fail from outside. Stub: the error text is shown as given | Not run |
| G5 | Second account at the limit and on the card | No advice to change the key or model; card says only the first account can. The C-12 wording for provider errors was not reachable | Pass |
| H1 | Workspace named `<img src=x onerror=...>`; same text as model name, error, answer, column and row (stub) | Shown as text everywhere looked at; no `img` element, nothing ran | Pass |
| H2 | Console | No page error. Only the browser's own "Failed to load resource" lines for expected 4xx and the stubbed 502 | Pass |
| H3 | `Cache-Control` of every `/api` answer from the server | All `no-store` (about 1,070; the only two without were stubs) | Pass |
| H4 | Key in localStorage, sessionStorage, address, cookie text, console, answers | Not found | Pass |
| I1 | Admin at 360 px (the fix of `0a4af0e`) | Data folder value 279 px wide, readable; each person is one block with email beside "Turn off"; no sideways scroll | Pass |
| I2 | Stopped the app, pressed Continue on the sign-in screen | "The app is not running. Start it, then try again." | Pass |
| I3 | The STALE message of that task ("The workspace changed while the question was being answered") | The fake answers at once; 300 tries of ask and settings save together did not hit it. (The other STALE, "Someone saved a newer version. Reload and try again.", was seen on Schema knowledge) | Not run |
| J1 | Cloud AI card at 360 and 1280 | No sideways scroll, nothing cut off or overlapping | Pass |
| J2 | The two workspace boxes at 360 and 1280 | Same | Pass |
| J3 | Keyboard and labels | Card and boxes reached by Tab; Space opens the Allow box, Enter allows, focus returns to the box; Escape returns focus to the button; every box has a label and a click on the label toggles it | Pass |
| J4 | "Turn on a cloud model?" at 360x740 | It opens scrolled to the end: the title and first paragraph are above the view (D2 below) | **Fail** |

## Defects

### D1 (low): the old Ask screen is not refused after a model change that closed the workspace

1. Cloud on (Alpha at OpenRouter), workspace allowed. Open Ask in tab 1.
2. In tab 2 the first account chooses Beta at Ollama Cloud and turns it on.
3. Ask in tab 1 without reload.

Expected (criterion E): refused with a clear message, nothing sent. Actual: nothing is sent, but the question is answered by the local model with no message, and tab 1 still says "Alpha at OpenRouter. Your question leaves this computer." The answer itself says it is a draft from this computer. The same happens to an old Ask screen after "this computer only", Turn off or Remove key. ADR 0002 rule 9 speaks of questions that would go out, so this may be meant; the stale words are the fault seen. Screenshot `e-stale-ask-model.png`.

### D2 (low): the turn-on notice starts at its end on a small window

1. Window 360x740, first account, AI setup, a key saved.
2. Press "Turn on" (or "Use this model").

Expected: the notice is read from the top: title, model, company. Actual: the box is scrolled 189 px down because the focus is on "Keep on this computer" at the bottom; the title and the paragraph that names the model and company are not in view until the user scrolls up. Screenshot `j-turn-on-dialog-360.png`.

## Notes (not counted)

- Turning the cloud off and on again with the same provider keeps the workspaces that had allowed it. This is what the code says it does; the notice says each workspace stays local until its owner allows it.

## Unverified

- Real providers, real https, real usage and cost figures, provider errors from the server, the C-12 wording for a second account on screen, the STALE message of I3, dark theme of the cloud screens.

## Screenshots

Screenshots are kept outside this repository (no images are committed).

## Re-check at 0bc1177

Date 2026-12-31. Tester: QA. Test and report only. No code was changed.

**Result: all checks Pass. E4 (D1) and J4 (D2) are fixed. No new defect.**

Same fake server and command as above, Chromium through Playwright, `http://127.0.0.1:60316`, made-up key. Two accounts in separate browser contexts. The server answered, nothing was stubbed. "Calls" is "Cloud questions today" on the Cloud AI card; one real (fake) cloud question moved it from 0 to 1, so an unchanged number means no cloud call.

| # | What I did (old Ask tab not reloaded) | What I saw | Result |
|---|---|---|---|
| 1a | Old tab says "leaves this computer"; owner ticks "this computer only" in another tab; ask | 409 `CLOUD_CHANGED`, "The cloud settings changed. Reload this page and ask again.", Reload; no answer; calls unchanged; question stays in the box. After Reload: "Light AI, on this computer", local answer 200 | Pass |
| 1b | Same; first account changes the model to Beta at Ollama Cloud | Same as 1a | Pass |
| 1c | Same; first account turns the cloud off | Same as 1a | Pass |
| 1d | Same; first account removes the OpenRouter key | Same as 1a | Pass |
| 2 | Old tab says "on this computer"; (i) owner allows the cloud elsewhere; (ii) first account turns the cloud on for an already allowed workspace; ask | **Refused** in both, same 409 and message. Not answered locally, nothing sent to the cloud, calls unchanged. After Reload (i) the line says it leaves, and the cloud answers | Pass |
| 3 J4 | "Turn on a cloud model?" at 360x740, and "Use this model" there | Opens at the top, focus on the title; title and model/company paragraph in view; Tab reaches "Keep on this computer" then "Turn on"; Escape closes, nothing turned on; focus back on the opening button | Pass |
| 3 | The same at 1280x900 | Whole box fits; focus on "Keep on this computer"; Tab, Escape and focus return as above | Pass |
| 3 | Allow-cloud and sample-values boxes at 360x740; allow-cloud at 360x400 | At 740 they fit, focus on "Keep on this computer"; at 400 it opens at the top with focus on the title; both buttons reached; Escape leaves the box unticked/ticked as before; focus back | Pass |
| 3 | Delete workspace box at 360x740 and 1280x900 | Fits, title in view, focus in the name box, "Cancel" reached, Escape closes, focus back on "Delete"; "Delete workspace" is off until the name is typed (not typed, nothing deleted) | Pass |
| 4 | Sign out and in; local question on a "this computer only" workspace with the cloud off and on; change "Max rows" and Save, both times | Local answers, "Saved.", value kept after reload, no console error in this sweep. In checks 1 and 2 the only error lines were the browser's own "Failed to load resource" for the expected 409s | Pass |

### Note (not a defect)

- In a box taller than the window the focus is on the title, so Enter does nothing there (tried at 360x740: the box stays open, nothing is turned on). `docs/DESIGN.md` line 123 says Tab then goes to the buttons.
- Until Reload, the old tab still shows its old line and side bar words; the refusal message is shown above them.

### Unverified

- Refusal in a follow-up question of an open conversation and with "sample values" in the old tab (the old values case was E1 at `b1433ed`), Safari and Firefox, a real phone, dark theme, real providers.

Screenshots are kept outside this repository (no images are committed): `*.png`. Server stopped by its process id, port 60316 free, its temp folder deleted.
