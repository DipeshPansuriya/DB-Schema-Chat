# DB-Schema-Chat - Screens

The files are in `web/` and are built into the program. Plain HTML, one served style sheet (`/app.css`), two served scripts (`/app.js` with hash routes, `theme.js`), one SVG favicon. `/app.js` and `/app.css` are each joined from several files when the program is built (`crates/dbsc-web/src/lib.rs`, in this order):

- script: `core.js`, `cloud.js`, `shell.js`, `workspaces.js`, `schema.js`, `review.js`, `models.js`, `superset.js`, `settings.js`, `answer.js`, `names.js`, `chat.js`, `saved.js`, `admin.js`, `starters.js`, `clarify.js`, `chats.js`, `results.js`, `guide.js`, `explain.js`, `feedback.js`, `main.js`
- style: `app.css`, `results.css`, `chat.css`, `guide.css`

The files are one script, not modules: a name is unique across them, and each ends with a new line. No framework, web font, icon library or CDN. One main action per screen. All database and model text is inserted with `textContent`, never `innerHTML`. The CSP is `default-src 'self'; frame-ancestors 'none'`, so no inline script or style. `crates/dbsc-web/tests/ui_assets.rs` holds these rules. The narrow-window layout of Admin and the message for a stopped app (`0a4af0e`) passed in a browser at `b1433ed` ([report](analysis/e2e-cloud.md), rows I1 and I2). The one badge of a saved answer (`0a4af0e`) is covered by those tests only (UNVERIFIED on screen).

## Look

Calm and spacious. Tokens are CSS variables at the top of `app.css`: one accent (indigo), surface and line colours, good/warn/bad, spacing scale `--s1..--s7`, type scale `--fs-s..--fs-xxl`, system font stack. Colours use `light-dark()`: the theme follows the system, and the Auto/Light/Dark switch sets `data-theme` (saved in `localStorage` as `dbsc-theme`). Focus is always visible; motion stops under `prefers-reduced-motion`. Icons are a few line paths drawn in `app.js`.

## Shell

Left sidebar: workspace switcher, Chat, Your tables, Files, Connection, History, Settings, Saved; then Admin, which shows with no workspace chosen too; theme switch, email and Sign out at the bottom. AI setup is not in the sidebar; Settings links to it ("Open AI setup"). While the cloud is on, a line under the workspace switcher says where questions go (see "Cloud model screens"). Below 48rem it becomes a top bar. Until a workspace has its first conversation, the setup screens show the steps Connect, Upload, Review, Ask.

| Screen | Shows | Main action |
|---|---|---|
| Sign in | product line and three safety facts beside an email and password card; the create-account tick shows only while an account can be made (the first account, or `AllowRegistration=true`), else "New accounts are closed on this computer." | Continue |
| Workspaces | cards: name, table count, "Connected", "Connected, schema not read" or "Not connected" (connected and read opens Chat, else Connection) | Create workspace |
| Connection | type, host, port, database, user, password, TLS options; success note, or a red note with the write rights found; with a saved connection, "Read the schema again" (no password asked) | Test and save |
| Files | drop area, list of files with what each added or skipped; note that says who reads the uploads (see "Cloud model screens") | Upload |
| Your tables | description; searchable table cards with meaning, usage, columns, "Do not use" tick; joins with where each came from and "This join is wrong"; glossary; sticky save. No screen for virtual views | Save changes |
| Chat (home) | conversation, pinned composer, under it "{model name} AI, on this computer" (or "AI not set up", "AI engine not running"). Under a shown result of the first turn: "This is correct", then the button reads "Saved" and stays off, with "Saved. The same question is now answered without the AI." (or "Saved. It replaced an older saved question.") and the link "See saved questions", which gets the focus; on a later turn "To save a question, ask it in a new chat." A free answer (one the AI wrote) is a draft: its badge is "Draft" in place of "Answered", and under its SQL and result: "Draft from a small AI on this computer. It is often wrong. Have the SQL checked before you use the numbers." When its question holds compare, growth, running, rank, never or without as a whole word, also a warning: "Questions like this are usually answered wrongly here. Ask someone who knows the data." (after a question back, the first question counts too). A saved answer that ran has one badge, "Saved answer" (green), no "Assumed" heading over its line about the saved query, and none of these texts | Ask |
| Settings | built-in model list with state and Download, row and query-time sliders; collapsed Advanced: sharing switch, longest answer, context size, AI time limit, repair attempts, processor threads, GPU layers, keep loaded, thinking, engine line, "Reset to defaults". Only the first account can change the AI settings and the models | Save |
| History | audit entries, newest first: verdict badge ("Ran", "Blocked", "Error", "Stopped", or "No result" with "Still running, or the app stopped before it finished."), time, model, reason, coloured SQL, Copy | - |
| Saved | the questions marked correct; under the heading "To change one, delete it and ask again in a new chat."; "Works for any month" or "Works for any year"; "Saved 12 Mar 2026. Runs the query exactly as saved." or "... Only the dates of the month (year) change."; "No longer works: reason" with "If you hid this table or column in Schema knowledge, show it again. Else delete this question and ask again."; SQL collapsed, under a pattern's "{from}, {to} and {next} are filled with the dates of the period you ask about."; "Nothing saved yet." when empty | Delete (asks once; accessible name "Delete saved question: {question}") |
| Admin (`#/admin`) | "My workspaces" (name, number of tables, "Delete"); "Deleted workspaces" (name, or "Workspace 7" when none was kept; date; number of queries; "Show queries" opens `#/admin/deleted/{id}`, the lines as on History, with "Back to Admin"); "My password" (current, new). For the installer only, "People who can sign in" and "Server"; another account's page neither draws them nor asks their routes | Change |

## Without a connection

A schema file can stand in for a connection ([ADR 0006](adr/0006-workspace-without-connection.md), [API.md](API.md#a-workspace-without-a-connection)).

- **Connection:** a line says where the stored schema came from (file name and date, or the database). With no saved connection two choices: "I can connect the database" and "I have no connection: use a schema file" (database type, one SQL file, "Use this schema"). The result says how many tables, columns and joins were read; what was left out or not understood is in lists that open. A refused file says what to do next.
- **Adding a connection later:** a warning above the form says that the live read replaces the file's schema. What differs is listed after the read.
- **Removing a connection:** "Remove the connection" asks first and says what is erased and what stays.
- **Chat:** an answer has the badge "Draft, not run", its SQL open with "Edit" and "Copy", and "Not run: this workspace has no database connection. Check the SQL, then run it with an account that can only read." No result, no run, no save. History says "Checked, not run"; Saved says that saving works once a database is connected.
- **Public mode** offers the schema file to the owner only (128 KB), and the removal to nobody.
- **An engine on another host** (not public mode): texts about the model say "another computer" in place of "this computer".

## Admin, the installer's sections

- **People who can sign in:** a table with email, since when, number of workspaces and state ("Can sign in" or "Turned off"), and "Turn off" or "Turn on" per row; the installer's row is marked "Installer" and has no button. Below 48rem each person is one block (email, "Since:", "Workspaces:", state, button) with no header row, so the email stays beside the button. Below it "Add a person" (email) and "Give a new password" (choose a person; hidden while there is nobody but the installer).
- A new password shows once, with "Copy" and "Give it to the person. They can change it under Admin." It is kept nowhere: leaving the screen drops it.
- **Server:** "New accounts from the sign-in screen": "Closed", or the warning "Open: anyone on this computer can make an account"; and the data folder path. Below 48rem each value stands under its label. Nothing here is edited.
- A turned-off account reads "This account is turned off." on the sign-in screen (the server's message).

## Delete a workspace

"Delete" on a row of "My workspaces" opens a box (a modal `dialog`):

- **Deleted:** the saved connection with its password, the uploaded files, the schema knowledge and views, the schema as read, conversations and messages, saved questions.
- **Kept:** the history lines, and the name of the workspace and the date. "Your database is not touched. This cannot be undone."
- The button "Delete workspace" stays off until the workspace's name is typed. Enter deletes only then; Escape and "Cancel" close the box, and the focus returns to "Delete".
- While a question runs: "A question is still running. Wait until it has ended, then delete."
- After the delete the screen is drawn again (picker and lists), with "The workspace {name} was deleted." A workspace with queries shows under "Deleted workspaces".

## Chat screen

```
Chat                                          [conversation v] [+ New chat]
                                                      ( show sales last month )
[Needs your input]  Which date should "last month" use?
                    ( Order date )  ( Ship date )
                                                                 ( order date )
[Draft]     Total sales for November 2026, cancelled orders left out.
            Assumed: sales = qty x rate less discount
            > Show SQL   (coloured SQL)  [Run this SQL] [Edit] [Copy]
            [ result table: sticky header, numbers right ]   6 rows in 4 ms

[ Ask a question about your data...                                   (^) ]
Light AI, on this computer - Enter to ask, Shift+Enter for a new line
```

States: empty (the line "Saved questions give checked answers. A new question gets a draft that you must check."; then, above the question box, up to 3 saved questions that still work, newest first, under the heading "Checked questions", else three example questions from table names with no heading; they fill the box, they do not send), working (spinner and skeleton, Cancel, and "Starting...", then "Waiting: the AI is answering another question... 4 s", "Reading your question... 4 s", "Writing the query... 4 s, 120 characters so far", "Trying another way... 4 s" for a second attempt, or "Running the query... 4 s"; "Usually about 9 s on this computer." under it when the app knows the usual time, until the counted seconds pass it), running your own SQL ("Run this SQL": spinner, "Checking and running..." and Cancel; after Cancel "Cancelled." in place of the result), clarify (accent border, quick replies), cannot answer, blocked and failed (red border, reason in plain words), model or database unreachable (message above the composer, the typed question is kept; with the engine stopped the error adds "Ollama is the program that runs the AI on this computer. Your saved questions still work."). Saved conversations hold no rows, so the answer card offers to run the SQL again. SQL is collapsed by default. A collapsed "Details" shows prompt size, tables sent, tokens and timings. A cut result says "Cut at N rows.".

# Local model screens (PLAN.md 9 and 11)

No screen takes an address or a model name. The only keys are those of the card "Cloud AI". Context size is only under Settings, Advanced; token counts only under an answer's "Details". No dashboard.

## AI setup (first step)

Setup steps are **AI, Connection, Files, Check, Ask** ("Schema" in place of "Connection" for a workspace filled from a schema file). AI is for the whole computer: a new workspace opens it until a model is chosen; the same list is a card in Settings.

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
- The step shows the state and Continue is always open; in the setup steps AI counts as done.
- With no model to answer: "The AI model of this demo is not available right now." ("The AI model is not available right now." without public mode), "Saved questions still work. Try again later." and [Try again].
- No machine line, no "For smaller computers." or size, and for a remote engine no Download or Stop; a model it does not offer says so.
- Public mode also leaves out the explanation of Ollama, the link "Open AI setup" under a failed question and the pointer to README.md on Connection; Files says the uploads are kept on this server.

## Settings

Three parts (a fourth, first, while the cloud is on: see below): **AI** (the same list as above), **Limits** (max rows, query timeout), **Advanced** (collapsed: share data values, longest answer, context size, AI time limit, repair attempts, processor threads, GPU layers, keep loaded, thinking, engine line). Number fields show their default. "Reset to defaults" fills the fields; Save keeps them.

## Results

- Six or more zeros at the end of a fraction are not shown (`294937.5000000000000000000000` reads `294937.5`; `100.00` stays). The exact value is the cell's title; the SQL is untouched.
- A result that is one empty value says "no data"; an empty value among others says "null".
- Below 48rem a long value wraps in its cell, and on the sign-in card the demo notice comes before the form.

## Waiting

```
( total sales by month )
(o) Writing the query... 12 s, 120 characters so far
    Usually about 9 s on this computer.
    [Cancel]
```

Stages: "Starting..." -> "Waiting: the AI is answering another question..." -> "Reading your question..." -> "Writing the query..." -> "Running the query...". A second attempt shows "Trying another way...". The "Usually about" line needs 3 stored answers and hides once the counted seconds pass its number, so the app does not look stuck. Cancel works in every stage; the question stays in the box. "Run this SQL" has the same Cancel: the call is dropped, the screen says "Cancelled." and no late answer is drawn. After either Cancel the keyboard focus goes to the question box. A second question of the same user, while one runs, is refused: "Wait for the previous question to finish."

## Asking and answering

- Answer card: the explanation and assumptions; SQL collapsed under "Show SQL"; **This is correct** saves the query; a saved answer is labelled "Saved answer" and needs no wait.
- A call that gets no answer shows "The app is not running. Start it, then try again." (a cancelled call does not). Sign out does not show it: it drops the key and goes to the sign-in screen.
- A free answer has the badge "Draft"; under it: "Draft from a small AI on this computer. It is often wrong. Have the SQL checked before you use the numbers."
- For compare, growth, running, rank, never, without: "Questions like this are usually answered wrongly here. Ask someone who knows the data."
- Empty state: "Saved questions give checked answers. A new question gets a draft that you must check.", then the saved questions under "Checked questions".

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
- Under an answer a cloud model wrote: "Written by {model} at {Provider}. Check the SQL and the numbers before using them." and "Sent to {Provider}, {model}: {in} tokens in, {out} out" with the cost when reported. A local answer keeps the "Draft from a small AI" line.
- A workspace kept here with no local model ready: "This workspace is answered on this computer only, and no AI model is ready here. Set one up in AI setup, or untick the box in Settings." with links to both.
- With the cloud on, "Continue" and a new workspace need no local model.

The cloud screens were checked in Chromium on the fake cloud, at desktop and 360 px width ([report](analysis/e2e-cloud.md), at `b1433ed`; the two failures pass in its re-check at `0bc1177`). Not proven on screen (UNVERIFIED): the tokens and cost line with real figures and a provider's error text (both only with made-up values in the browser), the advice another account reads after a provider error, the "workspace changed while the question was being answered" message of Chat, the dark theme of the cloud screens, Safari, Firefox, a real phone and real providers.

## Not built

Asking back by rule before the model is called (PLAN.md 11.3, step 3), a Review section **Suggestions**, and a screen for virtual views. Views are saved through the API only (`API.md`), and no model is offered them today.

# Easier screens (PLAN.md 15)

Built, not yet checked in a browser, and not yet on the hosted demo.

## Delete a workspace

- Each card on Workspaces has a small "Delete" under it. Settings ends with a card "Delete this workspace": "Removes this workspace from the app. Your database is not touched." and the button "Delete workspace".
- Both open the box of "Delete a workspace" above, with the same texts. In public mode, for a connected workspace, one more line: "This is a demo. Without the sample password you cannot connect the sample again."
- Afterwards the Workspaces screen opens with "The workspace {name} was deleted.", and no workspace stays chosen.
- A workspace prepared for a visitor of the demo has no "Delete" and no way to remove its connection. The card, Settings and Connection say: "This workspace was prepared for the demo and cannot be deleted, because the sample could not be connected again."

## Your tables

The tab is named "Your tables", the heading "What the app knows". Under it: "Correct anything that is wrong, then save."

- Under each meaning, one quiet line says where it came from: "You typed this", "From the file {name}", "From an uploaded file" (no name kept), "Comment in the database", "Comment in the schema file", or "No description yet".
- A join says "Foreign key" or "Guess from a diagram" (with ", from the file {name}" when one is kept), "You typed this", "From the file {name}" or "From an uploaded file". Each has "This join is wrong"; ticked, it shows "Not used in questions". Above the joins: "A wrong join is no longer suggested to the model. SQL that uses it is not refused."
- A button "Show tables without a description ({n})".
- Glossary: each word has "Remove".
- Connected workspace: a card "New tables in the database?" with "Read the database again". The result says how many tables and joins were read, and what differs.
- A workspace filled from a schema file: a link "Add tables from a file".
- "Save changes" answers "Saved. The next question uses it." When someone saved meanwhile: "This was changed somewhere else, so nothing was saved. What you typed is still here: copy it, reload the page and change it again."
- A save that lists a table or a column twice is refused: "The document lists a table or a column twice."
- Leaving with unsaved changes asks: "You have changes that are not saved. Leave without saving?"

## Used in this answer

Under an answer with SQL, one line with a button for each table: "Used: ord_hdr ord_ln". A table opens in place:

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

## A draft that is not run

"Show SQL", "Edit" and the copy button give the SQL as the check printed it, which is what the app would send to a database. No row limit is written into it: the app applies the workspace's limit while it reads the rows. The draft says so: "The row limit is applied when the app runs the SQL. It is not part of this text." Older answers have only the model's own text.

## Add tables

Only for a workspace filled from a schema file (in public mode the first account only): on Connection, reached also from "Your tables" ("Add tables from a file").

- Once a schema is stored, "What should this file do?" offers "Add tables from another file" (chosen; "Tables in the file are added or updated. All other tables stay.") and "Replace with another file" ("Tables that are not in the new file are removed, with their descriptions.").
- Under the two choices: "What you wrote is kept for tables and columns with the same name." and "A description of a column that is not in the new file is removed."
- After an upload that removed written descriptions with their columns, the result counts them: "2 descriptions were on columns that are not in this file any more."
- The button reads "Add tables" or "Replace all tables"; before the first file, "Use this schema".
- Replacing asks first: "Replace all tables? Tables that are not in this file are removed, with their descriptions."
- Result of adding: "{n} tables, {n} columns and {n} joins read." and "2 tables added, 0 updated, 6 kept."
- Another database type: "The stored tables are for PostgreSQL. Choose a file for the same database."

## Wording and small screens

- A workspace card says the next step: "Next: connect the database", "Next: read the schema" or "Ready to ask".
- The tabs and setup steps are "Your tables", "Files", "Connection" and "Check".
- After the first read of a schema: "Start asking" and "Next: add files that explain the data (optional)".
- In a narrow window the side bar is one row with a "Menu" button.
- Public mode: the sign-in page shows the whole demo notice. After sign-in one line shows, "Demo for sample data only. Type nothing private. Check dates in answers." with "More", which opens the whole notice.

# More help for the user (planned, not built)

The plan is PLAN.md section 16. The rules at the top of this file hold: one CSS look with its colour tokens, text through `textContent`, no inline script or style, light and dark, focus visible. Below 48rem nothing scrolls sideways except inside a result table. Theme following the system and the Auto, Light and Dark switch are already built and stay as they are.

## Where each part sits

```
Chat                           [conversation v] [Rename] [Pin] [+ New chat]

  Empty chat:
    What do you want to know about Shop?
    Checked questions   ( ... ) ( ... ) ( ... )
    Try these           ( How many rows are in orders? ) ( Count orders per status )

  Answer:
    [Draft]  Read from: public.orders.
    What the SQL does: counts rows of orders for each status, sorted by the count.
    > Show SQL
    [Table] [Chart]
    [ rows ]
    6 rows in 4 ms        [Download CSV] [Copy table]
    [This is correct]     Was this useful?  (Good) (Not good)
    > Used in this answer     [Choose tables and ask again]
```

## Starter questions

- Heading "Checked questions" for saved ones, "Try these" for made ones; at most 6 buttons together. A press fills the box and puts the cursor there; it does not send.
- No usable table: no buttons and no heading.

## Picking tables

- Under the buttons of "What is this about?": "Or choose the tables" (a list that opens).
- Inside: a field "Find a table", a list with a box for each table (name, then its description), "Chosen: 2 of 4", and "Ask with these tables".
- Four ticked: the other boxes are off, with "Choose up to 4 tables."
- Nothing ticked: the button is off. No match: "No table matches." A refused name: "These tables changed. Reload the page."
- 360 px: name and description stack; the list scrolls inside its box, at most half the screen high.
- Keyboard: Tab to the summary, Enter opens; Tab to the field, then the boxes, Space ticks, Enter on the button asks; after asking, the focus goes to the question box.

## Download and copy

- "Download CSV" and "Copy table" beside the row count. After copy: "Copied", or "Copy failed".
- Cut result: "Download CSV (first 500 rows)".
- The file is named `answer-2027-01-01.csv` (the day of the download).
- No rows on screen (an old chat, a draft not run): no buttons.

## Chart

- Two buttons "Table" and "Chart", Table pressed first. The chart is absent when the rows do not fit the rule; nothing is said.
- Bars lie flat below 48rem, so that labels stay readable; long labels are cut with the full text as title.
- More than one number column: a list "Show" chooses one.
- Under a cut result: "The chart shows the first 500 rows only." (a cut result over 50 rows has no chart).
- All values `null`: "No numbers to draw."
- The picture has a title in words ("Orders by status"); the table holds the same values for a screen reader.

## First steps

A card "First steps" above the workspaces, with a tick for each done item:

1. "Make a workspace" (or "Try the sample shop", or in a demo "Open Shop demo").
2. "Connect a database or add a schema file".
3. "Ask a question".
4. "Check an answer and press This is correct".

It is a list that opens and closes, and is gone when all are done. Under the sample button: "Tables and descriptions only, no rows. The SQL is written but not run." If making it fails: the server's message under the button.

## What the SQL does

- One line starting "What the SQL does:", in muted text, above "Show SQL". Example: "adds up amount from payments, only rows filtered on paid_on, first 10."
- Nothing when the SQL cannot be read surely, and nothing on a blocked or failed answer.
- After an edit of the SQL the line follows the edited text, or hides.

## Thumbs

- "Was this useful?" with two buttons "Good" and "Not good", shown with an icon and the word; the pressed one has `aria-pressed`. A second press takes it back.
- After "Good", where "This is correct" is shown: "To get this answer again without the AI, press This is correct."
- After "Not good": "Edit the SQL, or ask in other words."
- A failed save: "Not saved. Try again."

## Rename and pin

- "Rename" and "Pin" (or "Unpin") act on the open chat; both are off when no chat is open.
- "Rename" turns the chat list into a field with "Save" and "Cancel". Enter saves, Escape cancels, focus returns to "Rename". Empty: "Type a name." Longer than 80 characters cannot be typed.
- Pinned chats are listed first under "Pinned". An 11th pin: "You can pin 10 chats. Unpin one first."
- 360 px: the head of the chat wraps; the list takes the full width, the buttons stand under it.

## Open in Superset

Built (PLAN.md 16.9) and checked against Superset 6.1.0. The link form and the place of the database number are not in Superset's documents, so another version may differ.

- Settings, card "Superset", saved with the same "Save": "Superset address" (hint: "https://, or http:// for localhost only."), "Database number in Superset", "Schema (optional)". Empty address and number: off. Not shown in public mode.
- Help text in the card: "Your database must be added in your Superset first. In Superset, open Datasets and choose your database in the Database filter. The page address then shows value:1 (or another number). That is the number to type here." Under it: "If Superset says the database could not be found, the number is wrong." (Seen on Superset 6.1.0, which shows the number in no column or box.)
- Second line in the card: "The SQL runs in Superset under your Superset sign-in and rights. This app's check does not apply there. The SQL text is put into the link's address, so it can stay in your browser history and in that Superset server's logs."
- A wrong value: the server's message by the form, nothing saved.
- On an answer, under the SQL: the link "Open in Superset", opening a new tab. The same under the result of "Run this SQL". Hidden when the setting is off, on a refused or failed answer, and while the SQL is edited and not run.
- Beside the link, in muted text: "Runs under your Superset rights, without this app's check." A link that carries the SQL adds: "The SQL is put into the link's address, so it can stay in your browser history and in that Superset server's logs."
- SQL too long for a link: the link reads "Copy SQL and open SQL Lab". After a press: "Copied. Paste it into SQL Lab." If the copy fails: "Copying did not work. Select this text and copy it." and, under the button, the checked SQL in a read-only box.
- 360 px: the line wraps; no sideways scroll.

## How tables relate

Built (PLAN.md 17); the browser checks of 17.7 are still to be done.

**Table map**, a card at the top of "Your tables" that opens and closes.

- Title "Table map". Search box "Show a table" with the table names as suggestions; button "Back". No match: "No table with that name."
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
