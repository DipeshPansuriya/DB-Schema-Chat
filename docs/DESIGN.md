# DB-Schema-Chat - Screens

The files are in `web/` and are built into the program. Plain HTML, one served style sheet (`/app.css`), two served scripts (`/app.js` with hash routes, `theme.js`), one SVG favicon. `/app.js` and `/app.css` are each joined from several files when the program is built (`crates/dbsc-web/src/lib.rs:366-407`, in this order):

- script: `core.js`, `popup.js`, `cloud.js`, `shell.js`, `workspaces.js`, `schema.js`, `review.js`, `models.js`, `superset.js`, `settings.js`, `answer.js`, `names.js`, `chat.js`, `saved.js`, `admin.js`, `starters.js`, `clarify.js`, `chats.js`, `results.js`, `guide.js`, `explain.js`, `feedback.js`, `map.js`, `tablemap.js`, `diagram.js`, `answermap.js`, `example.js`, `main.js`
- style: `app.css`, `shell.css`, `results.css`, `chat.css`, `guide.css`, `tables.css`, `pages.css`, `map.css`, `answermap.css`

The files are one script, not modules: a name is unique across them, and each ends with a new line. No framework, web font, icon library or CDN. One filled button per screen, with an exception: each card of Saved has its own filled "Run" (and in Chat each answer without its rows has "Show the result"). All database and model text is inserted with `textContent`, never `innerHTML`. The CSP is `default-src 'self'; frame-ancestors 'none'`, so no inline script or style. `crates/dbsc-web/tests/ui_assets.rs` holds these rules. The screens follow the new look ([NEW-LOOK.md](NEW-LOOK.md); the redesign after the first review is in its section 11). The `path:line` notes in this file are as of commit `e87dbb3`. The redesigned screens have not been checked in a browser for this file. The narrow-window layout of Admin and the message for a stopped app passed in a browser at `b1433ed` ([report](analysis/e2e-cloud.md), rows I1 and I2), before the new look.

## Look

Two styles share one layout and the same words: **Calm** (the default, teal accent) and **Friendly** (berry accent, rounder corners and buttons, heavier headings, slightly larger text). Every colour, space, corner, shadow and font is a CSS variable at the top of `app.css`; screen files use the variables (`web/app.css:4-72`). Spacing is compact, with larger buttons and fields on touch or at 40rem and below (`web/app.css:73-76`). There is no roomy density. Pages use the whole width of the window; running text is held to about 75 characters a line.

Colours use `light-dark()`: the theme follows the system unless a person chose Light or Dark. **Settings**, card **Appearance**, has "Style" (Calm, Friendly) and "Theme" (Auto, Light, Dark). A choice applies at once, is kept in this browser only (`dbsc-style`, `dbsc-theme`) and is put on before the first paint by `theme.js` (`web/shell.js:4-29`). The sign-in screen has the theme switch only. With no workspace, Settings shows only what needs no workspace, Appearance among it. Focus is always visible; motion stops under `prefers-reduced-motion`. Icons are a few line paths drawn in `core.js`; Your tables has its own few (`web/review.js:57-72`).

## Shell

Above 52rem a menu stands at the left, as high as the window, and every place is one press away: **Home**, **Chat**; "Your data": **Your tables**, **Database**, **Files**; "Kept": **Saved**, **History**; at the bottom **AI setup**, **Settings**, **Admin**, then the signed-in email and **Sign out** (`topBar` in `web/shell.js`). Admin is there for every account, since it also holds your own password and deleted workspaces. The button beside the name narrows the menu to icons only (13.5rem or 3.5rem); the names stay for screen readers and show under the pointer. The choice is kept in this browser (`dbsc-menu`, `open` or `rail`); with none, names show from 90rem and icons below it. Opened on a smaller window it pushes the page, and screens arrange themselves by the width of the page (`@container page`), not of the window.

At 52rem and below nothing of this changes the phone: the brand stays at the top, and a bar at the bottom holds **Home**, **Chat**, **Your tables** and **More** (Files, Database, Saved, History, AI setup and Settings of the workspace, then Admin, the email and Sign out). More closes on Escape, on a press outside, when the focus leaves it and on a change of screen.

A screen that needs a workspace uses the one in the address, else the last one visited, else the one Home would ask in or the one that needs its next step; with no workspace it goes to Home (`web/guide.js`).

The menu has no workspace box. The workspace is named by the page title, "Workspace: NAME (change)", and "(change)" goes to Home (`web/shell.js:84-86`). While the cloud is on, a line at the top of the page says where questions go; it is outside the menu, so a narrow menu cannot hide it (see "Cloud model screens"). The three steps, **Add your database**, **Check your tables**, **Ask a question**, stand on Home while no workspace is ready, and in the chat of a workspace that has no chat yet.

| Screen | Shows | Main action |
|---|---|---|
| Sign in | one centred block: product line, three safety facts and a small picture of an answer beside a fixed-width email and password card; the create-account tick shows only while an account can be made, else "New accounts are closed on this computer." In public mode, the demo line "Demo for sample data only. Type nothing private: the owner of this server can see what you enter." with "More" (`web/workspaces.js:12-32`, `web/guide.css:4`) | Continue |
| Home (`#/workspaces`) | see "Home" | Ask; with no ready workspace, try the sample or add the database |
| Database and Files (`connect`, `upload`) | see "Database and Files" | Connect a database, Upload |
| Your tables | see "Your tables" | changes are saved one popup or one press at a time |
| Chat | see "Chat screen" | Ask |
| Settings | see "Settings" | Save |
| AI setup | see "AI setup" | Continue |
| History | cards, newest first: a verdict badge ("Ran", "Blocked", "Error", "Stopped", "Checked, not run" or "No result"), when, written by, the reason, a short piece of the SQL, "Show SQL" (opens a box over the page) and Copy. "No result" adds "Still running, or the app stopped before it finished." (`web/saved.js:76-104`) | - |
| Saved | cards of the questions marked correct, those that stopped working first: the question, workspace and day, "Works for any month" or "Works for any year", "Run", "Show SQL", Copy, "Delete" (asks once). The box of "Show SQL" says "Saved 12 Mar 2026. Runs the query exactly as saved." or "... Only the dates of the month (year) change." One that no longer works says why and what to do, and has no Run. "Nothing saved yet." when empty (`web/saved.js:7-73`) | Run |
| Admin (`#/admin`) | cards side by side: "My workspaces" (name, number of tables, "Delete"), "Deleted workspaces" (name, date, number of queries, "Show queries"), "My password"; for the installer only also "Server" and "People who can sign in" (`web/admin.js:208-221`) | Change |

Database, Files, Saved, History, Settings, AI setup and Admin use cards that stand side by side on a wide window and in one column on a phone (`web/pages.css`).

## Shared popup parts

`web/popup.js` holds three parts for every screen. Words go in as text, and no `style` is written on an element.

- **Help button** `info(text)`: a round "!" named "More about this". A press opens a short explanation; Escape or a press outside closes it (`web/popup.js:31-55`). Help that used to stand as lines on the screens is behind it.
- **Edit popup** `editPopup(...)`: a dialog to add or change something, with "Cancel" and "Save" (or the screen's own word). An error keeps it open and is shown in it. Escape, the cross, "Cancel" and leaving the screen ask first when something would be lost: "Close without saving? Your changes are lost." The focus goes to the first field and back to the opener (`web/popup.js:89-161`).
- **Toast** `toast(text, undo)`: one short message at the foot, with "Undo" where the change can be taken back. It goes after 8 seconds, and stays while the pointer or the keyboard is on it (`web/popup.js:60-85`).

## Home

- **With a ready workspace** (`web/guide.js:78-136`): one large box, "Ask your data a question", with a "!" beside the title. In it: the workspace (a list when more than one is ready, else its name), the question field and "Ask". A line under the field says where the question goes, in the words of the line under Chat's box. Enter or "Ask" opens Chat and sends the question; until that line is known, it only takes the words to Chat's box. Under it up to 4 starter tiles, saved questions first, then ones made from the tables; a press asks in the same way. A workspace filled from a file says "Tables from a file: you get the SQL, not the numbers."
- **With no ready workspace** (`web/guide.js:140-158`): the three steps (not links), then with no workspace "Try the sample shop" and "Add my own database", and "The sample shop has made-up tables and no rows, so you see the SQL but no numbers."; with a workspace, "Next: read your tables." or "Next: add your database." with its button. A demo makes no sample.
- **Your workspaces** (`web/workspaces.js:49-71`): one card each: name, a state badge ("Sample", "From a file", "Not connected", "Not read yet" or "Ready"), number of tables, last question and when, a button with the next step ("Next: add the database", "Next: read the tables" or "Ask a question"), a "Your tables" link once usable, and a delete button.
- **New workspace** card, once a workspace is ready (`web/workspaces.js:74-79`): "Add my own database" opens the name field in place ("A workspace is one database."), then goes to Database, or to AI setup when no AI is ready; and "Try the sample shop".
- **Recent questions** (5) open that chat. **Saved questions** (4) have "Run again", which sends the question in Chat (`web/workspaces.js:165-177`).
- With no AI ready: "No AI model is ready." with a link to AI setup (not in public mode).

## Database and Files

"Database" and "Files" are one page; the title follows the address, and "Files" opens it scrolled to the files (`web/schema.js:211-315`).

- **Connected:** a status card "Connected to {database} on {host}" with the day the tables were read, type, port, user and TLS; "Read the tables again", "Change" and, not in public mode, "Remove the connection" (`web/schema.js:106-120`).
- **Not connected:** two large choices, "Connect a database" and, for a person who may load a schema file, "Add tables from a file", which opens its card on the same page (`web/schema.js:278-302`).
- **The connection form is a popup** ("Connect a database" or "Change the connection"), with "Test and save"; after it the tables are read. The password is typed anew each time and never shown (`web/schema.js:123-151`). A refused account with write rights is said in the popup.
- **Files:** "Add a file that explains your data" (drop area, a note that says who reads the uploads, "Upload"; the kinds of file are behind "!") and "Files you added" with what each added or skipped (`web/schema.js:165-207`).
- **Tables the app knows (n):** their names, with "Next: check your tables" (`web/schema.js:154-162`).

## Without a connection

A schema file can stand in for a connection ([ADR 0006](adr/0006-workspace-without-connection.md), [API.md](API.md#a-workspace-without-a-connection)).

- **Database:** a line says where the stored schema came from (file name and date). The card "Add tables from a file" takes the database type and one SQL file ("Use this schema"). The result says how many tables, columns and joins were read; what was left out or not understood is in lists that open. A refused file says what to do next (`web/schema.js:37-102`).
- **Adding a connection later:** the connection popup warns that the live read replaces the file's schema. What differs is listed after the read.
- **Removing a connection:** "Remove the connection" asks first and says what is erased and what stays.
- **Chat:** an answer has the badge "Draft: not run", its SQL on the card with "Copy SQL" and "Add my database", and "Not run: this workspace has no database connection."; "Check the SQL, then run it with an account that can only read." stands directly under that SQL on the card and under the SQL in "Show SQL" (`web/answer.js`). No result, no run, no save. History says "Checked, not run"; Saved says that saving works once a database is connected.
- **Public mode** offers the schema file to the owner only (128 KB), and the removal to nobody.
- **An engine on another host** (not public mode): texts about the model say "another computer" in place of "this computer".

## Admin, the installer's sections

- **People who can sign in:** a table with email, since when, number of workspaces and state ("Can sign in" or "Turned off"), and "Turn off" or "Turn on" per row; the installer's row is marked "Installer" and has no button. On a narrow window each person is one block. Below it "Add a person" (email) and "Give a new password" (choose a person; hidden while there is nobody but the installer).
- A new password shows once, with "Copy" and "Give it to the person. They can change it under Admin." It is kept nowhere: leaving the screen drops it.
- **Server:** "New accounts from the sign-in screen": "Closed", or the warning "Open: anyone on this computer can make an account"; and the data folder path. Nothing here is edited.
- A turned-off account reads "This account is turned off." on the sign-in screen (the server's message).

## Delete a workspace

The delete button on a card of Home, "Delete" on a row of "My workspaces", or "Delete workspace" in Settings, opens a box (a modal `dialog`, `web/admin.js:7-48`):

- **Deleted:** the saved connection with its password, the uploaded files, the schema knowledge and views, the schema as read, conversations and messages, saved questions.
- **Kept:** the history lines, and the name of the workspace and the date. "Your database is not touched. This cannot be undone."
- The button "Delete workspace" stays off until the workspace's name is typed. Enter deletes only then; Escape and "Cancel" close the box, and the focus returns to the opener.
- While a question runs: "A question is still running. Wait until it has ended, then delete."
- After the delete the screen is drawn again, with "The workspace {name} was deleted." A workspace with queries shows under "Deleted workspaces".
- In public mode, for a connected workspace, one more line: "This is a demo. Without the sample password you cannot connect the sample again." A workspace prepared for a visitor of the demo has no delete and no way to remove its connection; it says why: "This workspace was prepared for the demo and cannot be deleted, because the sample could not be connected again."

## Chat screen

Three columns from a page of 72rem (the width beside the menu): earlier chats, the conversation, and "About this answer" (the third is not shown while there is no answer). Below that the third is a drawer (from the bottom at 52rem and below); Escape closes it. On a page of 66rem and below the chats fold out from one line, "Earlier chats" (`web/chat.js:1-4`, `web/chat.css:109-149`).

- **Chat list:** "New chat", then Pinned and Recent. Each row has Rename and Pin (`web/chats.js:19-33`). The title of the conversation is the chat's name, or "New chat", with the workspace line. `#/w/{id}/ask?chat={number}` opens that chat.
- **Conversation:** once there is something to read it stands at the foot of its column, so the newest answer is by the question box (`web/chat.js:312-316`). A reopened chat says "Earlier chat.", with "!" for why its rows are not there.
- **Draft note:** on a draft it is the first thing in "About this answer", outside any fold.
- **Which answer:** the newest is selected. A press on an older one selects it, and "Show details" on it is seen on hover and focus (`web/chat.js:52-105`).
- **Question box:** in a new chat right under the heading, with the large starter tiles under it; once there is something to read, fixed at the bottom with starter questions in one row above it. Under it "{model name} AI, on this computer" (or "AI not set up", "The AI is not running") and a "!" that says "Press Enter to ask. Shift+Enter starts a new line."; a phone leaves this line out for the model on this computer (`web/chat.js:143-154`). When new questions cannot be answered it says so: "New questions cannot be answered now. Saved questions still work."
- **New chat:** "What do you want to know about {workspace}?", with "!" for how saved questions and drafts differ, and large starter tiles under "Try these". A tile says whether it is a checked answer and which table it reads. A press fills the box; it does not send. A conversation has no large tiles, only the row of small questions (`web/chat.js:288-336`, `web/starters.js:97-133`).
- **Example answer:** the sample workspace has "See an example answer": a made-up chart, table and SQL marked "Example, not from your data". It sends nothing, stores nothing and has no Run and no thumbs. A workspace counts as the sample by its name, with no connection; a demo has none (`web/example.js:7-10`).

States: working (spinner and skeleton, Cancel, and the stages under "Waiting"), running SQL (spinner, "Checking and running..." and Cancel; after Cancel "Cancelled." in place of the result), clarify (the question in bold, quick replies, "Pick one, or type your own answer below." and "Or choose the tables"), cannot answer, blocked and failed (reason in plain words), model or database unreachable (message above the question box, the typed question is kept). Saved conversations hold no rows, so with a connection the SQL of the latest answer is run once by itself when a chat is opened by a press in the app (the chat list, or a recent question on Home); a chat opened from its address alone, leaving the chat or sending a question stops that run; older answers, and a run that gives no rows, have "Show the result" on the card. A cut result says "Only the first N rows." on the card; the row count and time are under "Technical facts". The one line under a result is a sentence made from the checked SQL, and a column heading is the short description of a column the SQL shows as it is, from one table only, else the name in words.

# Local model screens (PLAN.md 9 and 11)

No screen takes an address or a model name. The only keys are those of the card "Cloud AI". Context size is only under Settings, Advanced; token counts only under an answer's "Technical facts" (and, for a cloud model, the "Sent to" line). No dashboard.

## AI setup (first step)

AI is for the whole computer. It is not one of the three steps: a new workspace opens this screen until a model is ready to use, and it stays under More > AI setup. The page has a line that says where the AI runs and two cards side by side on a wide window, "AI on this computer" (the models, and the machine line) and "Cloud AI"; "Continue" stands under them (`web/models.js:206-239`).

| State of a model | What its row shows |
|---|---|
| not installed | size, licence link, Download |
| downloading | bar, "640 of 1,900 MB", Stop. Leaving the screen does not stop it |
| verifying | "Checking the file..." |
| ready | "Ready", selectable |
| too little memory | greyed, with the memory it needs |
| not enough disk | the free space it needs and what is free |
| engine not running | one banner above the models with why, "Start Ollama on this computer, then try again." and [Try again] |
| failed | plain reason, Try again |

**A demo (public mode) or an engine on another host.** The person looking cannot start an engine or add a model, so:
- The screen shows the state and Continue is always open.
- With no model to answer: "The AI model of this demo is not available right now." ("The AI model is not available right now." without public mode), "Saved questions still work. Try again later." and [Try again].
- No machine line, no "For smaller computers." or size, and for a remote engine no Download or Stop; a model it does not offer says so.
- Public mode also leaves out the explanation of Ollama, the link "Open AI setup" under a failed question and the pointer to README.md in the connection popup; Files says the uploads are kept on this server.

## Settings

A grid of cards, with "Save" for the whole form (`web/settings.js:193-249`):

- **AI:** a badge that says which AI answers, "Change" (a popup "Choose the AI model"; a choice applies at once) and "Open AI setup".
- **Where questions are answered:** only while the cloud is on (see below).
- **Limits:** max rows and query timeout, each a slider with a number and its default.
- **Appearance.**
- **Account:** the email and "Change password" (a popup).
- **Open results in Superset** (not in public mode): "On" or "Not set up", and "Set up" or "Change" (a popup; its "Save" saves the link alone).
- **Delete this workspace.**
- **Advanced** (closed, across the width): share data values (while the cloud is off), longest answer, context size, AI time limit, repair attempts, processor threads, GPU layers, keep loaded, thinking, engine line, and "Reset to defaults", which fills the fields; Save keeps them.

Only the first account can change the AI settings and the models.

## Results

- Six or more zeros at the end of a fraction are not shown (`294937.5000000000000000000000` reads `294937.5`; `100.00` stays). The exact value is the cell's title; the SQL is untouched.
- A result that is one empty value says "no data"; an empty value among others says "null".
- At 48rem and below a long value wraps in its cell, and on the sign-in card the demo notice comes before the form (`web/guide.css:111-117`). Text in a field is 1rem there, so that a phone does not zoom (`web/app.css:241-243`).

## Waiting

```
( total sales by month )
(o) Writing the query... 12 s, 120 characters so far
    Usually about 9 s on this computer.
    [Cancel]
```

Stages: "Starting..." -> "Waiting: the AI is answering another question..." -> "Reading your question..." -> "Writing the query..." -> "Running the query...". A second attempt shows "Trying another way...". The "Usually about" line needs 3 stored answers and hides once the counted seconds pass its number, so the app does not look stuck. Cancel works in every stage; the question stays in the box. A run of SQL has the same Cancel: the call is dropped, the screen says "Cancelled." and no late answer is drawn. After either Cancel the keyboard focus goes to the question box. A second question of the same user, while one runs, is refused: "Wait for the previous question to finish."

## Asking and answering

The card holds the result and one line; the rest is in "About this answer" (`web/answer.js:167-392`).

On the card, from top:

1. One badge: "Draft: check before you use the numbers", "Draft: not run", "Saved answer", "Cannot answer", "Not run" or "Failed". A question back has none. An answer the AI did not write, and that ran, has the one badge "Saved answer".
2. The warning for compare, growth, running, rank, never or without (after a question back, the first question counts too): "Questions like this are usually answered wrongly here. Ask someone who knows the data."
3. The refusal reason, or the result: a chart first when one fits, else the table. "Chart" and "Table" switch between them below 64rem; from 64rem they stand side by side.
4. The explanation, one line.
5. A draft that is not run: its SQL, the "Not run" note, "Copy SQL" and "Add my database".
6. Where the card has no rows and the database can give them: the button "Show the result" (`web/answer.js:330-360`).
7. "See what was assumed" (drafts with assumptions), "Details and SQL" (while there is no side panel), and two thumbs.
8. For a cloud answer: "Sent to {Provider}, {model}: {in} tokens in, {out} out", with the cost when reported.

"About this answer" says it in words first and folds the SQL:

- On a draft: "Draft from a small AI on this computer. It is often wrong. Have the SQL checked before you use the numbers." (for a cloud model "Written by {model} at {Provider}. Check the SQL and the numbers before using them.").
- **What this answer used:** one sentence that says what the SQL does, then the tables used (see "Used in this answer").
- **Assumed** ("About this query" on a saved answer).
- "Choose tables and ask again" under a draft.
- **Keep the result** (open): "Download CSV", "Copy table", **This is correct**.
- The Superset link, when set.
- **Show SQL** (closed): the SQL, "Copy SQL", "Edit and run" ("Edit" with no connection), and "Run this SQL" while editing. The result of a run is drawn on the card.
- **Technical facts** (closed): rows and time of the result on the card, size sent to the model, tables sent, tokens and timings.

**This is correct** saves the question of a shown result of the first turn only; on a later turn "To save a question, ask it in a new chat." Then the button reads "Saved" and stays off, with "Saved. The same question is now answered without the AI." (or "Saved. It replaced an older saved question.") and the link "See saved questions", which gets the focus. The app remembers which answers were saved until the page is reloaded (`web/answer.js:67-92`).

A call that gets no answer shows "The app is not running. Start it, then try again." (a cancelled call does not). Sign out does not show it: it drops the key and goes to the sign-in screen.

# Cloud model screens (ADR 0002)

As installed every screen reads as above. The words depend on the workspace on screen: **Local** (cloud off, or the workspace kept on this computer), **Cloud**, or **Cloud with values** (both value boxes ticked). The exact sentences are in ADR 0002, sections 1, 2 and 11, and `ui_assets.rs` holds them.

## Card "Cloud AI" (AI setup)

From top to bottom: the problem line the server reports (warning); "Off. Every question is answered on this computer." or "On: {model} at {Provider}."; "Turn off"; "Cloud model" (the tested models) with "Turn on" or "Use this model", disabled with "Save a key for {Provider} first."; with no tested model only "No cloud model has been tested yet."; for OpenRouter and Ollama Cloud "Key stored" or "No key", a password box with "Save key" (emptied before the key is sent), "Remove key" and the advice to revoke it at the provider; "Use so far": "Cloud questions today: n of limit", tokens and reported cost of the last 30 days, with "The daily limit is shared by all accounts." behind "!". "Working..." shows while an action runs. An account that is not the first one gets no button and no box (`web/models.js:89-204`).

"Turn on" opens a modal `dialog` with the text of section 1. **Keep on this computer** has the focus, so Enter keeps; Escape is the same; the focus returns to the button. When the box is taller than the window (a phone), it opens at its top with the focus on the title, so it is read from the start; Tab then goes to the buttons. The same holds for the other two-button boxes (the first paragraph takes the focus where there is no title).

## Settings, with the cloud on

A question to a cloud model waits in its own line, not in the line of the model on this computer.

The card "Where questions are answered": "Answer this database on this computer only" (ticked unless the owner of the workspace unticked it) with its sentence under it, "Share data values with the AI" (moved here from Advanced) and "Also send sample values to the cloud model" (disabled while the first is ticked). Unticking the first, or ticking the last, asks first in the same kind of dialog ("Keep on this computer" or "Allow"). It counts after Save. "Reset to defaults" ticks the first and clears the last. Save sends the notice version and the stored switches the screen showed (`notice` and `shown` in `PUT /workspaces/{wid}/settings`), and the server refuses to let a database or sample values out when the service, the notice or one of those switches changed since (for example, closed in another tab): "The cloud settings changed. Reload this page, then save." Nothing on the screen is updated then, and nothing is saved: the workspace settings are sent first, and the AI options only after they are accepted. If the settings are accepted and the AI options then fail, the screen says "The workspace settings were saved. The AI options were not." with the server's error under it. Under the message a "Reload" button reads the stored settings and draws the screen with them.

## Chat and answers

- Under the question box: "{model} at {Provider}. Your question leaves this computer." (or "... question and sample values leave ..."). The app does not load the local model for such a workspace.
- The question carries the notice version, the model and whether sample values go, as the line said them, only then. On a refusal because the state changed, the error has a "Reload" button.
- Waiting: "Usually about {n} s."
- When the local model runs out of time or its reply is cut off, the first account reads which setting to raise; any other account reads "Ask the person who installed the app to raise ...". The same for a question that does not fit the context size, and for the time limit while the model is loaded or asked how it is. After an answer that cannot be used, another account reads "... or ask the person who installed the app to choose the other model." The same for the memory advice, for a cloud error that needs the key, the provider account or another model, and for the cloud problem on the AI setup screen: another account reads "Ask the person who installed the app to ...".
- Under an answer a cloud model wrote: "Written by {model} at {Provider}. Check the SQL and the numbers before using them." and "Sent to {Provider}, {model}: {in} tokens in, {out} out" with the cost when reported. A local draft keeps the "Draft from a small AI" line. The first is the first thing in "About this answer".
- A workspace kept here with no local model ready: "This workspace is answered on this computer only, and no AI model is ready here. Set one up in AI setup, or untick the box in Settings." with links to both.
- With the cloud on, "Continue" and a new workspace need no local model.

The cloud screens were checked in Chromium on the fake cloud, at desktop and 360 px width ([report](analysis/e2e-cloud.md), at `b1433ed`; the two failures pass in its re-check at `0bc1177`). Not proven on screen (UNVERIFIED): the tokens and cost line with real figures and a provider's error text (both only with made-up values in the browser), the advice another account reads after a provider error, the "workspace changed while the question was being answered" message of Chat, the dark theme of the cloud screens, Safari, Firefox, a real phone and real providers. That check was before the new look.

## Not built

Asking back by rule before the model is called (PLAN.md 11.3, step 3), a Review section **Suggestions**, and a screen for virtual views. Views are saved through the API only (`API.md`), and no model is offered them today.

# Easier screens (PLAN.md 15)

## Your tables

A bar, the tables as cards, and the picked table beside them (`web/review.js:442-584`).

- **Bar:** the title with the workspace line, "Find a table or column" (Enter opens the named table), "N need a description" (a press shows only those; "Show all tables" takes it back), "See all links", "Team words (n)", "About this database" and "Go to Chat". There is no "Save changes" button: every change is saved at once.
- **Cards** (`web/review.js:420-439`): table name, number of columns or "Not used", the description with a pen to change it (or "Add a description"), the columns with an icon for key, link, date, number or text, and a chip for each link, for example "→ customers · many to one". With more than 12 tables a card shows no column rows, and one chip with the number of links.
- **The picked table** (`web/review.js:374-417`): the table with the most links at first. Name, "Change" (or "Add"), description and where it came from, "Used for". Then "Links (n)": a picture that joins column to column, and one line in words for each link. Then "Columns (n)" with type, description, source and a pen. With more than 12 tables four links are listed, and "n more: see all links".
- **Phone** (60rem and below): cards in one column, and a card opens the table as a sheet over the screen, with "← All tables".
- **Popups** (`web/review.js:193-268`):
  - A table: "What is in {table}?", "What is it used for? (optional)", "Do not use this table in questions", and "Save and do the next one" while another table has no description.
  - A column: "What is in this column?", its stored values, "Do not use this column in questions".
  - "Team words": "Word" and "Meaning" rows, "Add a word", "Remove".
  - "About this database": the description; for a connected workspace "Read the database again"; for a workspace from a file "Add tables from a file".
- Under each "Do not use" tick, always in sight: "Keeps it out of questions here. It does not protect the data." The full text is behind the "!" beside the tick and in the head of the picked table: "\"Do not use\" keeps a table or column out of questions in this workspace. It does not cover database views that read it, and it does not change what the database account can read. To protect data, do not grant it to that account." (`web/review.js:53`, [ADR 0004](adr/0004-security-fix-round.md)).
- **Saving** (`web/review.js:101-130`, `176-186`, `271-285`): a popup's "Save", or a press on a link button, saves at once and says "Saved. The next question uses it." (or what the press did) with "Undo". When someone saved meanwhile, nothing is saved: "This was changed somewhere else, so nothing was saved. What you typed is still here: copy it, reload the page and change it again."

### Links

How a link is shown is worked out from the stored joins (`web/tablemap.js:224-253`).

- **Grouped:** only a key of several columns is one link with all its column pairs: joins of the same two tables, direction and standing whose columns on both sides all differ and whose columns pointed at are the whole key of that table. Any other two joins (a billing and a shipping address, say) are two links, each with its own buttons.
- **Kind:** "one to one" when a stored join says so, or when the columns the link starts from are the whole key of their table. Every other link is "many to one" (read from the other table: "one to many").
- **Standing:** "From the database" (a foreign key), "You confirmed it", or "Guess" (every other join, whatever file or person it came from; the file name is shown beside it).
- **Words:** for example "Many orders → one customer". The words for one row come from a description that says "one row per ...", else the table's name.
- **Buttons** (`web/review.js:287-316`): "Yes it is right" on a guess; "Not sure" on a confirmed link, which makes it a guess again; "This is wrong", after which the link reads "Marked wrong: not used" and has "Use it again"; "Remove" on a link that is not from the database. Each saves at once, with "Undo".
- **Picture** (`web/tablemap.js:289-349`): the picked table's key and link columns; on a wide panel the tables it looks up stand left and those that point to it right, else above and below. A crow's foot marks the "many" end, one bar the other; a guess is dashed. At most four linked tables are drawn on a side; a press on a box picks that table. The same facts are in the lines under it.
- **See all links:** a dialog of nearly the whole window with the map of all tables (filters by schema and name, zoom, drag and keys) and the links in words with their buttons beside it; on a phone the links come first (`web/review.js`, `web/diagram.js`).
- A wrong join is no longer suggested to the model; SQL that uses it is not refused.

## Used in this answer

In "About this answer", under "What this answer used", one line for each table the SQL names: its name, which is a button, and its description (`web/names.js:318-424`). A table opens in place:

```
ord_hdr  Order header, one row per order          From the file shop.csv   [Edit]
Columns named in this SQL
  o_dt     Date the order was placed              You typed this           [Edit]
  st_cd    No description yet                                              [Edit]
Joins (!)
  ord_ln.o_id to ord_hdr.o_id   Set in the database   [ ] This join is wrong
```

- With `*` the heading is "All columns". The list is a reading aid, not part of the safety check. For a SQL text of more than 20,000 characters it says "This SQL is too long to list its names."
- "Edit" turns the text into a box with "Save" and "Cancel". A view is not changed here.
- After a saved change: "Saved. The next question uses it." and the button "Ask again", which asks the same question in a new chat.
- On a saved answer, in place of "Ask again": "A saved answer does not change. To get a new one, delete it under Saved and ask again."
- Changed meanwhile: "This was changed somewhere else. Close the table, open it and try again."
- A name that is no longer known reads "Not in the stored tables any more."
- With one table and no join: "How the tables join", "One table was enough, so nothing was joined."

## A draft that is not run

The card, "Edit" and "Copy SQL" give the SQL as the check printed it, which is what the app would send to a database. No row limit is written into it: the app applies the workspace's limit while it reads the rows. The draft says so under "Show SQL": "The row limit is applied when the app runs the SQL. It is not part of this text." Older answers have only the model's own text.

## Add tables

Only for a workspace filled from a schema file (in public mode the first account only): on Database, reached also from Your tables ("About this database", "Add tables from a file").

- Once a schema is stored, "What should this file do?" offers "Add tables from another file" (chosen; "Tables in the file are added or updated. All other tables stay.") and "Replace with another file" ("Tables that are not in the new file are removed, with their descriptions.").
- Under the two choices: "What you wrote is kept for tables and columns with the same name." and "A description of a column that is not in the new file is removed."
- After an upload that removed written descriptions with their columns, the result counts them: "2 descriptions were on columns that are not in this file any more."
- The button reads "Add tables" or "Replace all tables"; before the first file, "Use this schema".
- Replacing asks first: "Replace all tables? Tables that are not in this file are removed, with their descriptions."
- Result of adding: "{n} tables, {n} columns and {n} joins read." and "2 tables added, 0 updated, 6 kept."
- Another database type: "The stored tables are for PostgreSQL. Choose a file for the same database."

## Wording and small screens

- The places are named "Your tables", "Files" and "Database".
- After the first read of a schema: "Start asking" and "Next: add files that explain the data (optional)".
- On a phone the four places stand at the bottom (see "Shell").
- Public mode: the sign-in card shows one line of the demo notice with "More", which opens the whole notice; after sign-in one line shows, "Demo for sample data only. Type nothing private. Check dates in answers." with "More" (`web/core.js:24-25`, `web/workspaces.js:31`).

# More help for the user (built)

The plan is PLAN.md section 16. The rules at the top of this file hold: CSS variables for the look, text through `textContent`, no inline script or style, light and dark, focus visible. At 48rem and below nothing scrolls sideways except inside a table.

## Starter questions

- One row above the question box of whole buttons; at most three (two on a phone) show before "More" ("Fewer" closes it), and fewer when they do not fit; no chip is cut, and a first question longer than the row wraps inside its chip (`web/starters.js:43-95`). At most 6: up to 3 saved ones that still work, marked with a check (title "Checked question: ..."), then made ones. The headings "Checked questions" and "Try these" are for screen readers (`web/starters.js:119-128`). A press fills the box and puts the cursor there; it does not send.
- A new chat shows the same questions as large tiles (see "Chat screen"); a phone shows three. Home has up to 4 (see "Home").
- No usable table and nothing saved: no buttons.

## Picking tables

- Under the buttons of a question back: "Or choose the tables" (a list that opens). In "About this answer" of a draft: "Choose tables and ask again".
- Inside: a field "Find a table", a list with a box for each table (name, then its description), "Chosen: 2 of 4", and "Ask with these tables".
- Four ticked: the other boxes are off, with "Choose up to 4 tables."
- Nothing ticked: the button is off. No match: "No table matches." A refused name: "These tables changed. Reload the page."
- 360 px: name and description stack; the list scrolls inside its box, at most half the screen high.
- Keyboard: Tab to the summary, Enter opens; Tab to the field, then the boxes, Space ticks, Enter on the button asks; after asking, the focus goes to the question box.

## Download and copy

- "Download CSV" and "Copy table" in "About this answer", under "Keep the result". After copy: "Copied", or "Copy failed".
- Cut result: "Download CSV (first 500 rows)".
- The file is named `answer-2027-01-01.csv` (the day of the download).
- No rows on screen (an old chat, a draft not run): no buttons.
- One row and one column holding a number: it is shown large with its heading under it; its table is under "Keep the result", with the two buttons.

## Chart

- Tabs "Chart" and "Table", the chart first; from 64rem both are shown and there are no tabs. The chart is absent when the rows do not fit the rule; nothing is said.
- Bars lie flat, so that labels stay readable; a column of dates is drawn as a line. Long labels are cut with the full text as title.
- More than one number column: a list "Show" chooses one.
- Under a cut result: "The chart shows the first 500 rows only." (a cut result over 50 rows has no chart).
- All values `null`: "No numbers to draw."
- The picture has a title in words ("Orders by status"); the table holds the same values for a screen reader.

## What the SQL does

- In "About this answer", one sentence under "What this answer used". Example: "Adds up amount from payments, only rows filtered on paid_on, first 10."
- Nothing when the SQL cannot be read surely, and nothing on a blocked or failed answer.
- After an edit of the SQL the line follows the edited text, or hides.

## Thumbs

- Two icon buttons on the card, named "Good" and "Not good", in a group "Was this useful?"; the pressed one has `aria-pressed`. A second press takes it back ("Rating removed.").
- After "Good": "Marked good.", and where "This is correct" can be pressed, "To get this answer again without the AI, press This is correct." with "Show it", which opens "About this answer".
- After "Not good": "Marked not good. Edit the SQL, or ask in other words."
- A failed save: "Not saved. Try again."

## Rename and pin

- Each row of the chat list has "Rename" and "Pin" (pressed when pinned). They are seen on the open chat, on hover and on keyboard focus.
- "Rename" turns the row into a field with "Save" and "Cancel". Enter saves, Escape cancels, focus returns to "Rename". Empty: "Type a name." Longer than 80 characters cannot be typed.
- Pinned chats are listed first under "Pinned". An 11th pin: "You can pin 10 chats. Unpin one first."

## Open in Superset

Built (PLAN.md 16.9) and checked against Superset 6.1.0. The link form and the place of the database number are not in Superset's documents, so another version may differ.

- Settings, card "Open results in Superset", popup with its own "Save": "Superset address" (hint: "https://, or http:// for localhost only."), "Database number in Superset", "Schema (optional)". Empty address and number: off. Not shown in public mode.
- In the popup: "Your database must be added in your Superset first." with "!" for where to find the number: "... open Datasets and choose your database in the Database filter. The page address then shows value:1 (or another number). That is the number to type here." and "If Superset says the database could not be found, the number is wrong." (Seen on Superset 6.1.0, which shows the number in no column or box.)
- Also in the popup: "The SQL runs in Superset under your Superset sign-in and rights. This app's check does not apply there. The SQL text is put into the link's address, so it can stay in your browser history and in that Superset server's logs."
- A wrong value: the server's message in the popup, nothing saved.
- In "About this answer", the link "Open in Superset", opening a new tab. The same under the result of "Run this SQL". Hidden when the setting is off, on a refused or failed answer, and while the SQL is edited and not run.
- Beside the link, in muted text: "Runs under your Superset rights, without this app's check." A link that carries the SQL adds: "The SQL is put into the link's address, so it can stay in your browser history and in that Superset server's logs."
- SQL too long for a link: the link reads "Copy SQL and open SQL Lab". After a press: "Copied. Paste it into SQL Lab." If the copy fails: "Copying did not work. Select this text and copy it." and, under the button, the checked SQL in a read-only box.
- 360 px: the line wraps; no sideways scroll.

## How tables relate

Built (PLAN.md 17, redrawn after the first review of the new look); the browser checks of 17.7 are still to be done. On Your tables see "Links" above. The one-table map with "Show on map" is gone.

**Answer map**, in "Used in this answer", under the tables. Title "How these tables join".

- Each line: "ord_ln.ord_id → ord_hdr.ord_id", then the kind, then "used here" or "not used here" when the SQL could be read.
- "The SQL also joins {a} to {b}. That join is not stored."
- "These are the stored joins. Which of them this SQL uses could not be read."
- "No stored join to the other tables here."
- More than 8 tables: the list without a picture.

**Diagram of all tables**, in the dialog "All links".

- "Schema", "Search tables", "Also show the tables they join to".
- Buttons "Zoom in", "Zoom out", "Fit"; in a narrow box "Show diagram" and "Hide diagram".
- Each table is a box with its columns (more than 12 tables: its keys and link columns). A line goes from column to column, with a crow's foot and "many" at the many end and two bars and "1" at the one end. A guess is dashed; a link marked wrong is not drawn.
- The links are written in words beside the map. A press on a table or a line shows its links only; "Show all links" brings all back. On a phone the search and "Show diagram" come first, and the list holds the links of the searched tables, at most ten until "Show all {n}" is pressed. Each table box is reached with Tab and opened with Enter.
- Behind "!": "Solid line: foreign key or confirmed. Dashed: guess. A link marked wrong is not drawn. A crow's foot marks the many end, two bars the one end. Press a table or a line to read its links." and "Drag to move. Arrows move, + and - zoom, 0 fits. Ctrl or Command with the wheel zooms."
- Over the limit: "{n} tables. Choose a schema or search to show 100 or fewer."
- No match: "No table matches."
