# DB-Schema-Chat - Screens

The files are in `web/` and are built into the program. Plain HTML, one served style sheet (`/app.css`), two served scripts (`/app.js` with hash routes, `theme.js`), one SVG favicon. `/app.js` and `/app.css` are each joined from several files when the program is built (`crates/dbsc-web/src/lib.rs`, in this order):

- script: `core.js`, `cloud.js`, `shell.js`, `workspaces.js`, `schema.js`, `review.js`, `models.js`, `superset.js`, `settings.js`, `answer.js`, `names.js`, `chat.js`, `saved.js`, `admin.js`, `starters.js`, `clarify.js`, `chats.js`, `results.js`, `guide.js`, `explain.js`, `feedback.js`, `map.js`, `tablemap.js`, `diagram.js`, `answermap.js`, `example.js`, `main.js`
- style: `app.css`, `shell.css`, `results.css`, `chat.css`, `guide.css`, `tables.css`, `pages.css`, `map.css`, `answermap.css`

The files are one script, not modules: a name is unique across them, and each ends with a new line. No framework, web font, icon library or CDN. One filled button per screen. All database and model text is inserted with `textContent`, never `innerHTML`. The CSP is `default-src 'self'; frame-ancestors 'none'`, so no inline script or style. `crates/dbsc-web/tests/ui_assets.rs` holds these rules. The screens were rebuilt for the new look ([NEW-LOOK.md](NEW-LOOK.md); what differs from that plan is in its section 10). The `path:line` notes in this file are as of commit `ae94762`. The narrow-window layout of Admin and the message for a stopped app (`0a4af0e`) passed in a browser at `b1433ed` ([report](analysis/e2e-cloud.md), rows I1 and I2), before the new look. The one badge of a saved answer (`0a4af0e`) is covered by tests only (UNVERIFIED on screen).

## Look

Two styles share one layout and the same words: **Calm** (the default, teal accent) and **Friendly** (berry accent, rounder corners and buttons, heavier headings, slightly larger text). Every colour, space, corner, shadow and font is a CSS variable at the top of `app.css`; screen files use the variables (`web/app.css:4-72`). Spacing is compact: buttons and fields are 2rem high, and 2.5rem (Friendly 2.75rem) on touch or at 40rem and below (`web/app.css:73-77`). There is no roomy density. Pages use the whole width of the window; running text is held to about 75 characters a line (`web/shell.css:21-23`).

Colours use `light-dark()`: the theme follows the system unless a person chose Light or Dark. **Settings**, card **Appearance**, has "Style" (Calm, Friendly) and "Theme" (Auto, Light, Dark). A choice applies at once, is kept in this browser only (`dbsc-style`, `dbsc-theme`) and is put on before the first paint by `theme.js` (`web/shell.js:5-29`, `web/theme.js:3-7`). The sign-in screen has the theme switch only. With no workspace, More > Settings shows the Appearance card alone (`web/main.js:29`). Focus is always visible; motion stops under `prefers-reduced-motion`. Icons are a few line paths drawn in `core.js`.

## Shell

A top bar: the brand, then **Home**, **Chat**, **Your tables** and **More** (`web/shell.js:116-121`). At 52rem and below the four places move to a bar at the bottom of the window and the brand stays at the top (`web/shell.css:52-61`). More holds Files, Database, Saved, History, AI setup and Settings (of the workspace), then Admin, the signed-in email and Sign out. It closes on Escape, on a press outside, when the focus leaves it and on a change of screen (`web/shell.js:47-73`). Chat and Your tables use the workspace in the address, else the last one visited, else the one the button of Home would take; with no workspace they go to Home (`web/guide.js:13-22`). With no workspace chosen, More shows Settings, Admin and Sign out.

The bar has no workspace box. The workspace is named under the page title, "Workspace: NAME (change)", and "(change)" goes to Home (`web/shell.js:75-78`). While the cloud is on, a line in the bar says where questions go; on a phone it has its own row and is not put into a menu (see "Cloud model screens"). The three steps of Home, **Add your database**, **Check your tables**, **Ask a question**, also stand in the chat of a workspace that has no chat yet. The setup screens do not show them.

| Screen | Shows | Main action |
|---|---|---|
| Sign in | product line and three safety facts beside an email and password card; the create-account tick shows only while an account can be made (the first account, or `AllowRegistration=true`), else "New accounts are closed on this computer." | Continue |
| Home (`#/workspaces`) | see "Home" | by state: try the sample, add the database, or ask |
| Database (`connect`) | type, host, port, database, user, password, TLS options; success note, or a red note with the write rights found. With a saved connection a second card beside the form: "Read the schema again" (no password asked) and "Remove the connection" | Test and save |
| Files | two columns: drop area with a note that says who reads the uploads (see "Cloud model screens"), and the list of files with what each added or skipped | Upload |
| Your tables | see "Your tables" | Save changes |
| Chat | see "Chat screen" | Ask |
| Settings | two columns: "Where questions are answered" (while the cloud is on) and AI (built-in model list with state and Download) on one side; Appearance, Limits (max rows, query timeout), Superset and the collapsed Advanced on the other. Only the first account can change the AI settings and the models. "Delete this workspace" under them | Save (the bar stays in sight) |
| History | dense rows, newest first: Result (verdict badge "Ran", "Blocked", "Error", "Stopped", "Checked, not run" or "No result"), SQL, Written by, When. A row holds the reason, coloured SQL and Copy. "No result" adds "Still running, or the app stopped before it finished." | - |
| Saved | dense rows of the questions marked correct (Question, Works for, Saved), under "Questions you marked correct. They are answered again without the AI. To change one, delete it and ask again in a new chat."; "Works for any month" or "Works for any year"; "Saved 12 Mar 2026. Runs the query exactly as saved." or "... Only the dates of the month (year) change."; "No longer works: reason" with "If you hid this table or column in Your tables, show it again. Else delete this question and ask again."; SQL under "Show SQL", under a pattern's "{from}, {to} and {next} are filled with the dates of the period you ask about."; "Nothing saved yet." when empty | Delete (asks once; accessible name "Delete saved question: {question}") |
| Admin (`#/admin`) | "My workspaces" (name, number of tables, "Delete"); "Deleted workspaces" (name, or "Workspace 7" when none was kept; date; number of queries; "Show queries" opens `#/admin/deleted/{id}`, the lines as on History, with "Back to Admin"); "My password" (current, new). For the installer only, "People who can sign in" and "Server"; another account's page neither draws them nor asks their routes | Change |

History and Saved: from 64rem the chosen row's details stand beside the list with the SQL open; narrower, a row opens in place. A saved question that stopped working is chosen or open first (`web/saved.js:57-88`). Files, Database, Settings, AI setup and Admin also use two columns from 64rem (`web/pages.css:3-7`).

## Home

"Ask your data a question" and one line under it (`web/workspaces.js:103-105`).

- **Next step** (`web/guide.js:56-78`). With no workspace: the three steps, "Try the sample shop" and "Add my own database", and "The sample shop has made-up tables and no rows, so you see the SQL but no numbers." While no workspace is ready: the steps, what comes next and "Add the database" or "Read the tables". With a ready workspace the steps are gone: "All set: ask a question." and "Ask a question in {name}". A demo makes no sample.
- "Add my own database" opens the name field in place ("A workspace is one database."), then goes to Database, or to AI setup when no AI is ready (`web/workspaces.js:82-100`).
- **Your workspaces:** one compact row each: name, number of tables, last question, a state badge ("Sample", "From a file" (in full: "From a file, no database"), "Not connected", "Not read yet" (in full: "Connected, tables not read yet") or "Ready"), the next step and a Delete icon (`web/workspaces.js:38-57`). A press opens Chat when the workspace is ready, else Database.
- **Try asking in {name}:** up to 4 saved or made questions. A press opens Chat with the question in the box; it does not send (`web/workspaces.js:149-156`).
- **Recent questions** (5, with the workspace name and when the chat was last asked in) open that chat. **Saved questions** (4) have "Run again", which sends the question in Chat (`web/workspaces.js:139-148`).
- With no AI ready: "No AI model is ready." with a link to AI setup (not in public mode).

## Without a connection

A schema file can stand in for a connection ([ADR 0006](adr/0006-workspace-without-connection.md), [API.md](API.md#a-workspace-without-a-connection)).

- **Database:** a line says where the stored schema came from (file name and date, or the database). With no saved connection two choices: "I can connect the database" and "I have no connection: use a schema file" (database type, one SQL file, "Use this schema"). The result says how many tables, columns and joins were read; what was left out or not understood is in lists that open. A refused file says what to do next.
- **Adding a connection later:** a warning above the form says that the live read replaces the file's schema. What differs is listed after the read.
- **Removing a connection:** "Remove the connection" asks first and says what is erased and what stays.
- **Chat:** an answer has the badge "Draft: not run", its SQL on the card with "Copy SQL" and "Add my database", and "Not run: this workspace has no database connection. Check the SQL, then run it with an account that can only read." "Edit" is under Details. No result, no run, no save. History says "Checked, not run"; Saved says that saving works once a database is connected.
- **Public mode** offers the schema file to the owner only (128 KB), and the removal to nobody.
- **An engine on another host** (not public mode): texts about the model say "another computer" in place of "this computer".

## Admin, the installer's sections

- **People who can sign in:** a table with email, since when, number of workspaces and state ("Can sign in" or "Turned off"), and "Turn off" or "Turn on" per row; the installer's row is marked "Installer" and has no button. Below 48rem each person is one block (email, "Since:", "Workspaces:", state, button) with no header row, so the email stays beside the button. Below it "Add a person" (email) and "Give a new password" (choose a person; hidden while there is nobody but the installer).
- A new password shows once, with "Copy" and "Give it to the person. They can change it under Admin." It is kept nowhere: leaving the screen drops it.
- **Server:** "New accounts from the sign-in screen": "Closed", or the warning "Open: anyone on this computer can make an account"; and the data folder path. Below 48rem each value stands under its label. Nothing here is edited.
- A turned-off account reads "This account is turned off." on the sign-in screen (the server's message).

## Delete a workspace

"Delete" on a row of Home or of "My workspaces", or "Delete workspace" in Settings, opens a box (a modal `dialog`):

- **Deleted:** the saved connection with its password, the uploaded files, the schema knowledge and views, the schema as read, conversations and messages, saved questions.
- **Kept:** the history lines, and the name of the workspace and the date. "Your database is not touched. This cannot be undone."
- The button "Delete workspace" stays off until the workspace's name is typed. Enter deletes only then; Escape and "Cancel" close the box, and the focus returns to "Delete".
- While a question runs: "A question is still running. Wait until it has ended, then delete."
- After the delete the screen is drawn again (picker and lists), with "The workspace {name} was deleted." A workspace with queries shows under "Deleted workspaces".

## Chat screen

```
+ New chat  | Earlier chat's name   Workspace: Shop (change) | About this answer
Pinned      |                      ( How many customers ...)| What the SQL does
 ...        | [Draft: check before you use the numbers]     |   ... SQL, Copy SQL, Edit and run
Recent      |   [ chart | table ]                           | Used in this answer
 ...        |                                              | > Keep the result
            |   One line about the answer.                  | > Technical facts
            |                        [Good] [Not good]      |
            |  (starter) (starter) (starter)                |
            |  [ Ask about your data                  (>) ] |
```

Three columns from 80rem: earlier chats, the conversation, and "About this answer". Below 80rem the third is a drawer (from the bottom at 52rem and below); Escape closes it. At 66rem and below the chats fold out from one line, "Earlier chats" (`web/chat.js:1-4`, `web/chat.css:83-111`).

- **Chat list:** "New chat", then Pinned and Recent. Each row has Rename and Pin (`web/chats.js:19-41`). The title of the conversation is the chat's name, or "New chat", with the workspace line. `#/w/{id}/ask?chat={number}` opens that chat.
- **Draft warning:** on a draft it is the first thing in Details, outside any fold.
- **Details:** the newest answer is selected. A press on an older one selects it, and "Show details" on it is seen on hover and focus (`web/chat.js:27-80`). With no answer: "Ask a question to see how it was worked out."
- **Question box:** fixed at the bottom, with starter questions in one row above it (see "Starter questions"). Under it "{model name} AI, on this computer" (or "AI not set up", "AI engine not running") and "Enter to ask, Shift+Enter for a new line"; a phone leaves this line out for the model on this computer (`web/chat.js:120-131`, `web/chat.css:114`). When new questions cannot be answered it says so: "New questions cannot be answered now. Saved questions still work."
- **Empty chat:** "What do you want to know about {workspace}?" and "Saved questions give checked answers. A new question gets a draft that you must check." With no database: the text for a schema file, or a link to connect (`web/chat.js:249-260`).
- **Example answer:** the sample workspace has "See an example answer": a made-up chart, table and SQL marked "Example, not from your data". It sends nothing, stores nothing and has no Run and no thumbs. A workspace counts as the sample by its name, with no connection; a demo has none (`web/example.js:7-10`).

States: working (spinner and skeleton, Cancel, and the stages under "Waiting"), running your own SQL ("Run this SQL": spinner, "Checking and running..." and Cancel; after Cancel "Cancelled." in place of the result), clarify (the question in bold, quick replies, "Pick one, or type your own answer below." and "Or choose the tables"), cannot answer, blocked and failed (reason in plain words), model or database unreachable (message above the question box, the typed question is kept; with the engine stopped the error adds "Ollama is the program that runs the AI on this computer. Your saved questions still work."). Saved conversations hold no rows, so with a connection the SQL of the latest answer is run once by itself when a chat is opened by a press in the app (the chat list, or a recent question on Home); a chat opened from its address alone, leaving the chat or sending a question stops that run; older answers, and a run that gives no rows, offer it on the card ("Results are not stored. Run the SQL to see them again."). A cut result says "Only the first N rows." on the card; the row count and time are under "Technical facts". The one line under a result is a sentence made from the checked SQL, and a column heading is the short description of a column the SQL shows as it is, from one table only, else the name in words.

# Local model screens (PLAN.md 9 and 11)

No screen takes an address or a model name. The only keys are those of the card "Cloud AI". Context size is only under Settings, Advanced; token counts only under an answer's "Technical facts" (and, for a cloud model, the "Sent to" line). No dashboard.

## AI setup (first step)

AI is for the whole computer. It is not one of the three steps: a new workspace opens this screen until a model is ready to use, and it stays under More > AI setup. The same list is a card in Settings.

```
Set up the AI
The AI runs on this computer. This app sends your data to no other computer. Ollama, the program that runs the AI, makes its own internet connections.

( o ) Light      Qwen 2.5 Coder, 1.5B   For smaller computers.      1.0 GB    Ready
(   ) Standard   Qwen 3.5, 2B   Better at following instructions.   1.9 GB    [Download]

This computer: 8 GB memory, 4 cores. Good.
                                                                    [Continue]
```

| State | What the card shows |
|---|---|
| not installed | size, licence link, Download |
| downloading | bar, "640 of 1,900 MB", Stop. Leaving the screen does not stop it |
| verifying | "Checking the file..." |
| ready | "Ready", selectable |
| too little memory | greyed: "Needs 8 GB of memory; this computer has 4 GB." (Light 8 GB; Standard 12 GB) |
| not enough disk | "Needs 3 GB free; 1 GB is free." |
| engine not running | one banner above the cards: "The AI engine is not running." [Try again] and one line how to start it (stage 1: "Start Ollama") |
| failed | plain reason, Try again |

**A demo (public mode) or an engine on another host.** The person looking cannot start an engine or add a model, so:
- The screen shows the state and Continue is always open.
- With no model to answer: "The AI model of this demo is not available right now." ("The AI model is not available right now." without public mode), "Saved questions still work. Try again later." and [Try again].
- No machine line, no "For smaller computers." or size, and for a remote engine no Download or Stop; a model it does not offer says so.
- Public mode also leaves out the explanation of Ollama, the link "Open AI setup" under a failed question and the pointer to README.md on Database; Files says the uploads are kept on this server.

## Settings

Parts: **AI** (the same list as above), **Appearance**, **Limits** (max rows, query timeout), **Superset** (not in public mode), **Advanced** (collapsed: share data values, longest answer, context size, AI time limit, repair attempts, processor threads, GPU layers, keep loaded, thinking, engine line). While the cloud is on, "Where questions are answered" comes first. Number fields show their default. "Reset to defaults" fills the fields; Save keeps them.

## Results

- Six or more zeros at the end of a fraction are not shown (`294937.5000000000000000000000` reads `294937.5`; `100.00` stays). The exact value is the cell's title; the SQL is untouched.
- A result that is one empty value says "no data"; an empty value among others says "null".
- At 48rem and below a long value wraps in its cell, and on the sign-in card the demo notice comes before the form. Text in a field is 1rem there, so that a phone does not zoom (`web/app.css:208-211`).

## Waiting

```
( total sales by month )
(o) Writing the query... 12 s, 120 characters so far
    Usually about 9 s on this computer.
    [Cancel]
```

Stages: "Starting..." -> "Waiting: the AI is answering another question..." -> "Reading your question..." -> "Writing the query..." -> "Running the query...". A second attempt shows "Trying another way...". The "Usually about" line needs 3 stored answers and hides once the counted seconds pass its number, so the app does not look stuck. Cancel works in every stage; the question stays in the box. "Run this SQL" has the same Cancel: the call is dropped, the screen says "Cancelled." and no late answer is drawn. After either Cancel the keyboard focus goes to the question box. A second question of the same user, while one runs, is refused: "Wait for the previous question to finish."

## Asking and answering

The card holds the result and one line; the rest is in Details (`web/answer.js:155-356`).

On the card, from top:

1. One badge: "Draft: check before you use the numbers", "Draft: not run", "Saved answer", "Cannot answer", "Not run" or "Failed". A question back has none. An answer the AI did not write, and that ran, has the one badge "Saved answer".
2. The warning for compare, growth, running, rank, never or without (after a question back, the first question counts too): "Questions like this are usually answered wrongly here. Ask someone who knows the data."
3. The refusal reason, or the result: a chart first when one fits, else the table. "Chart" and "Table" switch between them below 64rem; from 64rem they stand side by side. Then the row count and time.
4. The explanation, one line.
5. A draft that is not run: its SQL, the "Not run" note, "Copy SQL" and "Add my database". A reopened answer: "Results are not stored..." and "Run this SQL".
6. "See what was assumed" (drafts with assumptions), "Details and SQL" (below 80rem), and two thumbs.
7. For a cloud answer: "Sent to {Provider}, {model}: {in} tokens in, {out} out", with the cost when reported.

In Details, "About this answer", in this order:

- On a draft: "Draft from a small AI on this computer. It is often wrong. Have the SQL checked before you use the numbers." (for a cloud model "Written by {model} at {Provider}. Check the SQL and the numbers before using them.").
- **What the SQL does** (the heading is "SQL" when the SQL cannot be put in words): the sentence, the SQL, "Copy SQL", "Edit and run" ("Edit" with no connection), "Run this SQL" while editing, and the Superset link. The result of a run is drawn on the card.
- **Assumed** ("About this query" on a saved answer).
- **Used in this answer**, and "Choose tables and ask again" under a draft.
- **Keep the result** (closed beside the conversation, open in the drawer): "Download CSV", "Copy table", **This is correct**.
- **Technical facts**: rows and time of the result on the card, size sent to the model, tables sent, tokens and timings.

**This is correct** saves the question of a shown result of the first turn only; on a later turn "To save a question, ask it in a new chat." Then the button reads "Saved" and stays off, with "Saved. The same question is now answered without the AI." (or "Saved. It replaced an older saved question.") and the link "See saved questions", which gets the focus. The app remembers which answers were saved until the page is reloaded (`web/answer.js:55-80`).

A call that gets no answer shows "The app is not running. Start it, then try again." (a cancelled call does not). Sign out does not show it: it drops the key and goes to the sign-in screen.

# Cloud model screens (ADR 0002)

As installed every screen reads as above. The words depend on the workspace on screen: **Local** (cloud off, or the workspace kept on this computer), **Cloud**, or **Cloud with values** (both value boxes ticked). The exact sentences are in ADR 0002, sections 1, 2 and 11, and `ui_assets.rs` holds them.

## Card "Cloud AI" (AI setup)

From top to bottom: the problem line the server reports (warning); "Off. Every question is answered on this computer." or "On: {model} at {Provider}."; "Turn off"; "Cloud model" (the tested models) with "Turn on" or "Use this model", disabled with "Save a key for {Provider} first."; with no tested model only "No cloud model has been tested yet."; for OpenRouter and Ollama Cloud "Key stored" or "No key", a password box with "Save key" (emptied before the key is sent), "Remove key" and the advice to revoke it at the provider; "Cloud questions today: n of limit", tokens and reported cost of the last 30 days. "Working..." shows while an action runs. An account that is not the first one gets no button and no box.

"Turn on" opens a modal `dialog` with the text of section 1. **Keep on this computer** has the focus, so Enter keeps; Escape is the same; the focus returns to the button. When the box is taller than the window (a phone), it opens at its top with the focus on the title, so it is read from the start; Tab then goes to the buttons. The same holds for the other two-button boxes (the first paragraph takes the focus where there is no title).

## Settings

The card "Cloud AI" of AI setup says under today's usage: "The daily limit is shared by all accounts." A question to a cloud model waits in its own line, not in the line of the model on this computer.

While the cloud is on, a first card "Where questions are answered": "Answer this database on this computer only" (ticked unless the owner of the workspace unticked it) with its sentence under it, "Share data values with the AI" (moved here from Advanced) and "Also send sample values to the cloud model" (disabled while the first is ticked). Unticking the first, or ticking the last, asks first in the same kind of dialog ("Keep on this computer" or "Allow"). It counts after Save. "Reset to defaults" ticks the first and clears the last. Save sends the notice version and the stored switches the screen showed (`notice` and `shown` in `PUT /workspaces/{wid}/settings`), and the server refuses to let a database or sample values out when the service, the notice or one of those switches changed since (for example, closed in another tab): "The cloud settings changed. Reload this page, then save." Nothing on the screen is updated then, and nothing is saved: the workspace settings are sent first, and the AI options only after they are accepted. If the settings are accepted and the AI options then fail, the screen says "The workspace settings were saved. The AI options were not." with the server's error under it. Under the message a "Reload" button reads the stored settings and draws the screen with them.

## Chat and answers

- Under the question box: "{model} at {Provider}. Your question leaves this computer." (or "... question and sample values leave ..."). The app does not load the local model for such a workspace.
- The question carries the notice version, the model and whether sample values go, as the line said them, only then. On a refusal because the state changed, the error has a "Reload" button.
- Waiting: "Usually about {n} s."
- When the local model runs out of time or its reply is cut off, the first account reads which setting to raise; any other account reads "Ask the person who installed the app to raise ...". The same for a question that does not fit the context size, and for the time limit while the model is loaded or asked how it is. After an answer that cannot be used, another account reads "... or ask the person who installed the app to choose the other model." The same for the memory advice, for a cloud error that needs the key, the provider account or another model, and for the cloud problem on the AI setup screen: another account reads "Ask the person who installed the app to ...".
- Under an answer a cloud model wrote: "Written by {model} at {Provider}. Check the SQL and the numbers before using them." and "Sent to {Provider}, {model}: {in} tokens in, {out} out" with the cost when reported. A local draft keeps the "Draft from a small AI" line. Both lines are the first thing in Details.
- A workspace kept here with no local model ready: "This workspace is answered on this computer only, and no AI model is ready here. Set one up in AI setup, or untick the box in Settings." with links to both.
- With the cloud on, "Continue" and a new workspace need no local model.

The cloud screens were checked in Chromium on the fake cloud, at desktop and 360 px width ([report](analysis/e2e-cloud.md), at `b1433ed`; the two failures pass in its re-check at `0bc1177`). Not proven on screen (UNVERIFIED): the tokens and cost line with real figures and a provider's error text (both only with made-up values in the browser), the advice another account reads after a provider error, the "workspace changed while the question was being answered" message of Chat, the dark theme of the cloud screens, Safari, Firefox, a real phone and real providers. That check was before the new look.

## Not built

Asking back by rule before the model is called (PLAN.md 11.3, step 3), a Review section **Suggestions**, and a screen for virtual views. Views are saved through the API only (`API.md`), and no model is offered them today.

# Easier screens (PLAN.md 15)

Built, not yet checked in a browser, and not yet on the hosted demo.

## Delete a workspace

- Each row on Home has a Delete icon. Settings ends with a card "Delete this workspace": "Removes this workspace from the app. Your database is not touched." and the button "Delete workspace".
- Both open the box of "Delete a workspace" above, with the same texts. In public mode, for a connected workspace, one more line: "This is a demo. Without the sample password you cannot connect the sample again."
- Afterwards Home opens with "The workspace {name} was deleted.", and no workspace stays chosen.
- A workspace prepared for a visitor of the demo has no "Delete" and no way to remove its connection. The row, Settings and Database say: "This workspace was prepared for the demo and cannot be deleted, because the sample could not be connected again."

## Your tables

Title "Your tables", under it "Read each short description. Change what is wrong, then press Save. Then ask your question." (`web/review.js:66`).

- **List:** a search box "Find a table" and dense rows: table, what is in it, where the text came from ("You typed it", the file name, "Database comment", "Schema file comment", "Uploaded file"), number of columns. A mark says "Left out" or "Needs a description". A long name or description is cut in the closed row. Fifteen rows are in sight (twelve on a tall wide window), the rest scroll in place (`web/tables.css:15-17`, `110-112`).
- **An opened row:** "What is in {table}?", "What is it used for?", "Do not use this table in questions" and "Show on map". Under the first field "Where this text came from: ...".
- **Columns** of the picked table stand under the list ("Column", "Type", "What it is", "Text came from"); on a phone they are inside the opened row. "Leave columns out" shows the "Do not use" ticks (`web/review.js:129-171`).
- **Map:** from 80rem in a column beside the list, open; narrower, a closed fold after the columns (`web/tablemap.js:371-376`, `web/tables.css:146-153`).
- **Folds:** "How tables connect ({n})", "Your team's words ({n})" and "About this database"; on a phone one closed fold holds the three.
- A join says "Set in the database" or "Guess from a diagram" (with ", from the file {name}" when one is kept), "You typed this", "From the file {name}" or "From an uploaded file". Each has "This join is wrong" (ticked, it shows "Not used in questions") and "Confirmed"; a join that is not set in the database also has "Remove". Above the joins: "A wrong join is no longer suggested to the model. SQL that uses it is not refused."
- Your team's words: each has "Word", "Meaning" and "Remove"; "Add a word".
- Connected workspace, in "About this database": a card "New tables in the database?" with "Read the database again". The result says how many tables and joins were read, and what differs. A workspace filled from a schema file: a link "Add tables from a file".
- **Save bar**, fixed at the foot: "N tables need a description." (a press shows only those, and "Showing N without a description. Show all." takes it back) or "Every table has a description.", "Saving is safe. Your database is not changed.", "Go to Chat" and "Save changes".
- "Save changes" answers "Saved. The next question uses it." When someone saved meanwhile: "This was changed somewhere else, so nothing was saved. What you typed is still here: copy it, reload the page and change it again."
- A save that lists a table or a column twice is refused: "The document lists a table or a column twice."
- Leaving with unsaved changes asks: "You have changes that are not saved. Leave without saving?"

## Used in this answer

In Details of an answer with SQL, under "Used in this answer", one line for each table: its name, which is a button, and its description. A table opens in place:

```
ord_hdr  Order header, one row per order          From the file shop.csv   [Edit]
Columns named in this SQL
  o_dt     Date the order was placed              You typed this           [Edit]
  st_cd    No description yet                                              [Edit]
Joins
  ord_ln.o_id to ord_hdr.o_id   Foreign key       [ ] This join is wrong
```

- With `*` the heading is "All columns". The list is a reading aid, not part of the safety check. For a SQL text of more than 20,000 characters it says "This SQL is too long to list its names."
- "Edit" turns the text into a box with "Save" and "Cancel". A view is not changed here.
- After a saved change: "Saved. The next question uses it." and the button "Ask again", which asks the same question in a new chat.
- On a saved answer, in place of "Ask again": "A saved answer does not change. To get a new one, delete it under Saved and ask again."
- Changed meanwhile: "This was changed somewhere else. Close the table, open it and try again."
- A name that is no longer known reads "Not in the stored tables any more."
- With one table and no join: "How the tables join", "One table was enough, so nothing was joined."

## A draft that is not run

The card, "Edit" and "Copy SQL" give the SQL as the check printed it, which is what the app would send to a database. No row limit is written into it: the app applies the workspace's limit while it reads the rows. The draft says so: "The row limit is applied when the app runs the SQL. It is not part of this text." Older answers have only the model's own text.

## Add tables

Only for a workspace filled from a schema file (in public mode the first account only): on Database, reached also from "Your tables" ("Add tables from a file").

- Once a schema is stored, "What should this file do?" offers "Add tables from another file" (chosen; "Tables in the file are added or updated. All other tables stay.") and "Replace with another file" ("Tables that are not in the new file are removed, with their descriptions.").
- Under the two choices: "What you wrote is kept for tables and columns with the same name." and "A description of a column that is not in the new file is removed."
- After an upload that removed written descriptions with their columns, the result counts them: "2 descriptions were on columns that are not in this file any more."
- The button reads "Add tables" or "Replace all tables"; before the first file, "Use this schema".
- Replacing asks first: "Replace all tables? Tables that are not in this file are removed, with their descriptions."
- Result of adding: "{n} tables, {n} columns and {n} joins read." and "2 tables added, 0 updated, 6 kept."
- Another database type: "The stored tables are for PostgreSQL. Choose a file for the same database."

## Wording and small screens

- A row on Home says the next step: "Next: add the database", "Next: read the tables" or "Ask a question".
- The places are named "Your tables", "Files" and "Database".
- After the first read of a schema: "Start asking" and "Next: add files that explain the data (optional)".
- In a narrow window the four places of the bar stand at the bottom (see "Shell").
- Public mode: the sign-in page shows the whole demo notice. After sign-in one line shows, "Demo for sample data only. Type nothing private. Check dates in answers." with "More", which opens the whole notice.

# More help for the user (built)

The plan is PLAN.md section 16. The rules at the top of this file hold: CSS variables for the look, text through `textContent`, no inline script or style, light and dark, focus visible. At 48rem and below nothing scrolls sideways except inside a table.

## Starter questions

- One row above the question box of whole buttons; those that do not fit wait behind "More" ("Fewer" closes it), and a phone shows two at most before "More"; no chip is cut, and a first question longer than the row wraps inside its chip (`web/starters.js`). At most 6: up to 3 saved ones that still work, marked with a check (title "Checked question: ..."), then made ones. The headings "Checked questions" and "Try these" are for screen readers (`web/starters.js:90-102`). A press fills the box and puts the cursor there; it does not send.
- No usable table and nothing saved: no buttons.

## Picking tables

- Under the buttons of a question back: "Or choose the tables" (a list that opens). In Details of a draft: "Choose tables and ask again".
- Inside: a field "Find a table", a list with a box for each table (name, then its description), "Chosen: 2 of 4", and "Ask with these tables".
- Four ticked: the other boxes are off, with "Choose up to 4 tables."
- Nothing ticked: the button is off. No match: "No table matches." A refused name: "These tables changed. Reload the page."
- 360 px: name and description stack; the list scrolls inside its box, at most half the screen high.
- Keyboard: Tab to the summary, Enter opens; Tab to the field, then the boxes, Space ticks, Enter on the button asks; after asking, the focus goes to the question box.

## Download and copy

- "Download CSV" and "Copy table" in Details, under "Keep the result". After copy: "Copied", or "Copy failed".
- Cut result: "Download CSV (first 500 rows)".
- The file is named `answer-2027-01-01.csv` (the day of the download).
- No rows on screen (an old chat, a draft not run): no buttons.

## Chart

- Tabs "Chart" and "Table", the chart first; from 64rem both are shown and there are no tabs. The chart is absent when the rows do not fit the rule; nothing is said.
- Bars lie flat, so that labels stay readable; a column of dates is drawn as a line. Long labels are cut with the full text as title.
- More than one number column: a list "Show" chooses one.
- Under a cut result: "The chart shows the first 500 rows only." (a cut result over 50 rows has no chart).
- All values `null`: "No numbers to draw."
- The picture has a title in words ("Orders by status"); the table holds the same values for a screen reader.

## What the SQL does

- In Details, one sentence under the heading "What the SQL does", above the SQL. Example: "Adds up amount from payments, only rows filtered on paid_on, first 10."
- Nothing when the SQL cannot be read surely, and nothing on a blocked or failed answer.
- After an edit of the SQL the line follows the edited text, or hides.

## Thumbs

- Two icon buttons on the card, named "Good" and "Not good", in a group "Was this useful?"; the pressed one has `aria-pressed`. A second press takes it back ("Rating removed.").
- After "Good": "Marked good.", and where "This is correct" can be pressed, "To get this answer again without the AI, press This is correct." with "Show it", which opens Details.
- After "Not good": "Marked not good. Edit the SQL, or ask in other words."
- A failed save: "Not saved. Try again."

## Rename and pin

- Each row of the chat list has "Rename" and "Pin" (pressed when pinned). They are seen on the open chat, on hover and on keyboard focus.
- "Rename" turns the row into a field with "Save" and "Cancel". Enter saves, Escape cancels, focus returns to "Rename". Empty: "Type a name." Longer than 80 characters cannot be typed.
- Pinned chats are listed first under "Pinned". An 11th pin: "You can pin 10 chats. Unpin one first."

## Open in Superset

Built (PLAN.md 16.9) and checked against Superset 6.1.0. The link form and the place of the database number are not in Superset's documents, so another version may differ.

- Settings, card "Superset", saved with the same "Save": "Superset address" (hint: "https://, or http:// for localhost only."), "Database number in Superset", "Schema (optional)". Empty address and number: off. Not shown in public mode.
- Help text in the card: "Your database must be added in your Superset first. In Superset, open Datasets and choose your database in the Database filter. The page address then shows value:1 (or another number). That is the number to type here." Under it: "If Superset says the database could not be found, the number is wrong." (Seen on Superset 6.1.0, which shows the number in no column or box.)
- Second line in the card: "The SQL runs in Superset under your Superset sign-in and rights. This app's check does not apply there. The SQL text is put into the link's address, so it can stay in your browser history and in that Superset server's logs."
- A wrong value: the server's message by the form, nothing saved.
- In Details of an answer, under the SQL: the link "Open in Superset", opening a new tab. The same under the result of "Run this SQL". Hidden when the setting is off, on a refused or failed answer, and while the SQL is edited and not run.
- Beside the link, in muted text: "Runs under your Superset rights, without this app's check." A link that carries the SQL adds: "The SQL is put into the link's address, so it can stay in your browser history and in that Superset server's logs."
- SQL too long for a link: the link reads "Copy SQL and open SQL Lab". After a press: "Copied. Paste it into SQL Lab." If the copy fails: "Copying did not work. Select this text and copy it." and, under the button, the checked SQL in a read-only box.
- 360 px: the line wraps; no sideways scroll.

## How tables relate

Built (PLAN.md 17); the browser checks of 17.7 are still to be done.

**Table map**, on "Your tables", a card titled "How your tables connect" that opens and closes.

- The search box "Find a table" of the list also picks the table on the map (Enter); button "Back". No match: "No table with that name."
- Group heads: "{table} refers to" and "Refer to {table}".
- On a line: the columns, "cust_id → cust_id", and "guess", "confirmed" or "marked wrong". A foreign key has no word on the picture; the list says "foreign key".
- More than 8 on a side: "and {n} more", "Previous", "Next".
- Under the middle box, when it joins to itself: "Refers to itself: mgr_id → emp_id".
- No joins: "This table has no stored joins."
- A far end that is not stored: "not stored". An excluded table: "Excluded".
- Under the picture: the table's meaning (or "No description yet"), the button "Edit description", and the two lists.
- Each table in the list below has "Show on map".
- Status after a change: "{table}: refers to {n} tables, {n} refer to it."

**Answer map**, in "Used in this answer", under the "Used:" buttons. Title "How these tables join".

- Each line: "ord_ln.ord_id → ord_hdr.ord_id", then the kind, then "used here" or "not used here" when the SQL could be read.
- "The SQL also joins {a} to {b}. That join is not stored."
- "These are the stored joins. Which of them this SQL uses could not be read."
- "No stored join to the other tables here."
- More than 8 tables: the list without a picture.

**All tables** (step 2), the second view of the card, buttons "One table" and "All tables".

- "Schema", "Search tables", "Also show the tables they join to".
- Buttons "Zoom in", "Zoom out", "Fit"; at 360 px "Show diagram" and "Hide diagram".
- Hint: "Drag to move. Arrows move, + and - zoom, 0 fits."
- Over the limit: "{n} tables. Choose a schema or search to show 100 or fewer."
- Head of the tables without a join: "No joins".
- Under the picture: "Solid line: foreign key or confirmed. Dashed: guess. Dotted: marked wrong. The arrow points at the table referred to."
- Status: "{n} tables and {n} joins shown." after a filter; for a chosen table the counts of the table map, and "No table chosen." when it is let go (press it again, or Escape). No match: "No table matches."
- A chosen table has its columns written over each table it joins to: the first pair, then "+{n}".
- The list holds each shown table with its joins, "refers to" and "referred to by", with "(not shown)" or "(not stored)" where the far table is not drawn; 50 joins at most for a table, then "and {n} more joins".
- A wide card has the picture and the list side by side. A narrow one has "Show diagram" above the list, and the picture opens between the two.
- A join marked wrong is drawn but does not decide a column. Several joins between the same two tables are one line, dotted if any is marked wrong, else dashed if any is a guess.
