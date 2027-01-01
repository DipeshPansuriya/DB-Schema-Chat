# A new look: one simple layout in two styles (built, release pending; see sections 10 and 11)

## 1. What was asked and decided

The project owner looked at the running app on 2027-01-01. He asked for more work on look, feel and ease of use:

- It looks plain, not modern.
- There is too much on one screen, above all the answer card in Chat.
- It is hard to know the next step.
- Chat should feel like a chat app.

His words: "need simple to use easily end user can understand and start".

Decided:

1. Two sample looks first. They were made as static pages and approved. A compact pass on them followed. This plan uses the compact pages as the target.
2. One simple layout, two styles. Every person gets the same screens and the same three steps to start. The style, "Calm" or "Friendly", is switched in Settings, like light and dark.
3. Apply it, with Calm as the default.

Added after he saw the samples: "we need to compact and there are too many blank space are there we have to fully utlise cross check designe". So:

- Compact is the default density.
- Wide screens use their full width. There is no narrow column in the middle.
- A design cross-check is a step of its own before the build is called done.

Compact means less empty space. It does not mean more controls in the first view. Each screen still has one filled button, plain words, and the result first.

## 2. What exists today, and what changes

Facts read in the code:

- The screen is plain JavaScript and CSS in `web/`, joined into one script and one style sheet (`crates/dbsc-web/src/lib.rs:41-77`).
- All database and model text is written as text, never as HTML (`web/core.js:2`, `web/core.js:32-36`).
- The page allows no inline script or style: `default-src 'self'` (`crates/dbsc-web/src/http.rs:259-264`, `web/index.html`).
- A saved theme is applied before the first paint (`web/theme.js:2-6`).
- One side bar holds the brand, the workspace picker, the links of a workspace, the theme switch and sign out (`web/shell.js:27-74`). On a narrow window it folds behind a "Menu" button.
- A page is at most 54rem wide, Chat 56rem (`.page` and `.page.chat` in `web/app.css`). This is the blank space.

| Screen | Today | New | Files |
|---|---|---|---|
| Shell | Side bar with up to nine links (`web/shell.js:21-25`) | Slim top bar, about 48 px: Home, Chat, Your tables, More. A bottom bar on a phone | `shell.js`, new `shell.css` |
| Sign in | Pitch and card (`web/workspaces.js:3-24`) | Same content, new style, compact | `workspaces.js`, `guide.css` |
| Home | "Workspaces": tiles, first-steps card with 4 points, create form (`web/workspaces.js:27-55`, `web/guide.js:37-66`) | "Ask your data a question": three steps in one row, one filled button, workspaces as a compact list or tight grid with their facts | `workspaces.js`, `guide.js`, `guide.css` |
| Chat | Title, a drop-down of earlier chats, Rename, Pin, New chat, messages, question box (`web/chat.js`) | Chat list at the left, messages, fixed question box with starter questions, Details at the right on wide screens | `chat.js`, `chats.js`, `starters.js`, `chat.css` |
| Answer card | Badge, explanation, assumed lines, SQL meaning, SQL block, link, table or chart, "This is correct", thumbs, used tables, table choice, model note, facts, all in one column (`web/chat.js`) | Draft mark, result, one plain line, quiet tabs, thumbs. The rest is in Details | `answer.js`, `names.js`, `explain.js`, `results.js`, `feedback.js`, `superset.js`, `answermap.js` |
| Your tables | "What the app knows": map, then one large card per table, joins, glossary, Save (`web/review.js:41-242`) | A dense table list, with the table map and the whole-schema diagram beside it on wide screens | `review.js`, `tablemap.js`, `diagram.js`, `map.js`, `map.css` |
| Files, Database | Cards in one column (`web/schema.js:104`, `web/schema.js:202`) | Same functions, cards in two columns on wide screens | `schema.js` |
| Saved, History | One card per entry (`web/saved.js:7`, `web/saved.js:64`) | Dense rows that open | `saved.js` |
| Settings, AI setup | Long column (`web/settings.js:8`, `web/models.js:205`) | Two columns on wide screens. Settings gets "Appearance" | `settings.js`, `models.js`, `cloud.js` |
| Admin | Cards and a table (`web/admin.js:190`) | Same, compact | `admin.js` |

Five-part setup steps (AI, Connection, Files, Check, Ask) are shown today on setup screens and in an empty chat (`web/shell.js:77-91`). They become the same three steps as on Home.

## 3. Design decisions

### 3.1 One layout

Top bar, from left: brand, Home, Chat, Your tables, More. The workspace is named under the page title, as in the sample, and its link goes to Home to switch. On a narrow window the four links move to a bar at the bottom, and the brand stays at the top.

"More" holds: Files, Database (today "Connection"), Saved, History, AI setup, Settings, Admin, and the signed-in email with Sign out. It closes on Escape, on a press outside and on a change of screen.

- Chat and Your tables need a workspace. Take the one in the address, else the last one visited (a number kept in the browser), else the only one. With none, they go to Home.
- Without a workspace, More shows Settings (Appearance only), Admin and Sign out.
- The line that says questions go to a cloud (`web/shell.js:46-49`) stays visible at the top of every page, also on a phone. It is a privacy promise, so it never goes into a menu.
- The demo notice stays above the screen, one line.
- "Home" is today's `#/workspaces`. No address changes, so old links still work.

### 3.2 Style, theme and density

- Every colour, size, space, corner, shadow and font is a CSS variable. Screen files use variables only.
- `<html data-style="friendly">` stands beside `data-theme`. Calm is the default and needs no attribute.
- The choice is stored like the theme, under `dbsc-style`, and read in `theme.js` before the first paint. Only the exact value `friendly` is accepted.
- Light and dark stay as they are (`light-dark()` and `data-theme`).
- The switch is in Settings, in an "Appearance" card: Style (Calm, Friendly) and Theme (Auto, Light, Dark). With no workspace, More > Settings opens a screen with this card alone. The sign-in screen keeps its theme switch.

Density variables. The values are the compact ones from the samples:

| Variable | Calm | Friendly |
|---|---|---|
| Space steps `--s1` to `--s7` (px) | 4, 8, 8, 12, 16, 16, 20 | 4, 8, 14, 14, 16, 40, 56 |
| Text, small to largest `--fs-s` to `--fs-xxl` (px) | 13, 14, 16, 18, 20 | 14, 15, 17, 20, 22 |
| Corners `--r1`, `--r2`, `--r3` (px) | 6, 8, 10 | 8, 12, 16, and pill buttons |
| `--tap` (buttons, fields), mouse | 32 px | 32 px |
| `--tap`, touch or 40rem and below | 40 px | 44 px |
| `--row` (list and table rows) | about 32 px | about 32 px |
| `--bar-h` (top bar) | 48 px | 48 px |
| Line height `--lh` | 1.45 | 1.45 |

In CSS these are written in rem. Text in fields is 1rem on a phone, so that the phone does not zoom. The space steps of Friendly above step 5 are not used by the compact samples: give them the Calm values.

Friendly differs in colour, corners, weight, font and, slightly, text size. It uses the same layout.

A "Comfortable" density: **do not offer it now.** The variables make it a small addition later. Today it would be one more choice for the person and would double the screens to check.

Colour values come from the approved samples. Text must keep a contrast of 4.5 to 1, and control borders 3 to 1, in both styles and both themes. The app's `--good`, `--bad` and code colours have no sample value: pick them per style and check them the same way.

### 3.3 Full width

- From 80rem (1280 px) content uses the window, with a gutter of 12 px (Friendly 14 px), up to 100rem.
- Running text is held to about 75 characters a line inside its column. Tables, lists, charts and maps take the full column.
- Between 48rem and 80rem: two columns where they fit, else one.
- Below 48rem: one column.

### 3.4 The answer card

New order:

1. One mark when needed: "Draft: check before you use the numbers", "Saved answer", "Not run" or the refusal. Nothing on a saved answer that ran.
2. Warnings that protect the person: the refusal reason, and the "usually answered wrongly" warning.
3. The result: chart or table. Chart first when a chart is possible (today the table comes first, `web/results.js:209`). From 64rem (1024 px) chart and table stand side by side, and the Chart and Table tabs are hidden.
4. The row count, and the "only the first N rows" mark.
5. One plain line. It is the explanation the app has today. No new text is generated for this plan.
6. Quiet tabs: Chart, Table, Details and SQL. Then the two thumbs. From 80rem the Details panel is always open, so the card has no Details button.
7. For an answer that used a cloud: the line that says where it was sent. It stays on the card.

A draft that cannot run keeps its SQL on the card, because there the SQL is the answer.

Where every function of today's card goes:

| Today | New place |
|---|---|
| Status and "Saved answer" badges | Card, top |
| Refusal reason and "Read the schema again" | Card |
| Question back with option buttons | Card |
| "Or choose the tables" under a question back | Card, folded |
| Explanation line | Card, under the result |
| "Assumed" lines | Details. The card shows "See what was assumed" when there are any |
| "What the SQL does" | Details, first block |
| Show SQL, Edit, Done, Copy | Details. "Edit and run" opens the editor there |
| "Run this SQL" and its Cancel | Details. The new result is drawn in the card |
| Open in Superset, with its warning line | Details, under the SQL |
| Result table | Card |
| Chart, and the "Show" series picker | Card |
| Row count, time, "Cut at N rows" | Card, one small line |
| Download CSV, Copy table | Details, "Keep the result" |
| "This is correct", and "ask it in a new chat" | Details, "Keep the result" |
| Not-run notes and the row-limit note | Card, short. Full note in Details |
| "Results are not stored" | Card |
| Thumbs and their words | Card. "Press This is correct" opens Details |
| "Used:" tables, descriptions with Edit, "This join is wrong", join map, "Ask again" | Details, "Used in this answer" |
| "Choose tables and ask again" | Details |
| Draft note, and "Written by (model) at (place)" | Details, last lines. The mark on the card stays |
| Cloud "Sent to, tokens, cost" | Card, one small line |
| Model facts, today a fold called "Details" (`web/answer.js:39-52`) | Details, fold renamed "Technical facts" |
| Waiting stages, time, Cancel | Card while waiting |
| No model or engine, cloud changed, Reload | Above the question box, as today |

One code point: the thumbs look for the "This is correct" button inside the card and expect it to be filled (`canSave` in `web/feedback.js`). This must follow the button to its new place. The button becomes a quiet one.

### 3.5 Where Details stands

- From 80rem: a right panel beside the conversation, about 22rem to 26rem, titled "About this answer". It is always open. It shows the selected answer, and the newest answer is selected. A press on an older answer card selects it, and so does the keyboard: each older card has a "Show details" button that is seen on focus and hover. The selected card has a marked border.
- Below 80rem: a drawer, a `<dialog>`, from the right on a tablet and from the bottom on a phone. It closes on Escape and gives the focus back.
- Each answer builds its own Details element once. The panel or drawer shows that element, so an edit, a run or an open fold is not lost when another answer is selected.

### 3.6 The chat arrangement

- From 80rem: three columns. Earlier chats (220 px), the conversation, Details.
- From 66rem to 80rem: chats and conversation.
- Below 66rem: one line "Earlier chats" that folds out.
- The chat list has "New chat", Pinned and Recent. Rename and Pin act on a row. This replaces the drop-down (`web/chat.js`, `web/chats.js`). A long name is cut with "..." and keeps the full name as its title. Row buttons show on the open row, and on keyboard focus.
- The person's question is a bubble at the right. The answer is at the left with a small mark.
- The question box is fixed at the bottom. Starter questions stand in one row above it. A press fills the box and does not send, as today.
- Enter sends, Shift+Enter makes a new line. The line below the box keeps saying where the question goes.

### 3.7 Home

- Title "Ask your data a question", and one short line.
- Three steps in one row: 1 Add your database, 2 Check your tables, 3 Ask a question. The current one is marked. A press on a step goes there.
- One filled button, by state:
  - No workspace: "Try the sample shop". Second, quiet: "Add my own database".
  - A workspace that is not ready: "Add the database".
  - A ready workspace: "Ask a question".
- "Add my own database" opens the name field in place, then goes to the Database screen, or to AI setup when no AI is ready, as today (`web/workspaces.js:48-54`).
- Workspaces: one compact row each: name, number of tables, last question, state, next step and Delete. The last question comes from the chat list the first-steps guide already reads (`web/guide.js:8-16`).
- "Check an answer and press This is correct" leaves the steps. It is offered at the answer.
- AI setup is not a step. When no AI is ready, one line says so with a link.
- Adding files is optional and stands inside step 2.

### 3.8 Your tables

- One dense table: name, what is in it, where the text came from, number of columns, marks. A row is about 32 px. Opening a row shows the fields and columns in place. A long description is cut in the row and full when opened.
- Search and "without a description" stay above the list.
- From 80rem the map stands in a column at the right and stays in view. It switches between "one table" and the whole-schema diagram as today. Below 80rem the map is a fold above the list.
- "How tables connect" and "Your team's words" are folds under the list, with their counts.
- The save bar is fixed at the bottom. "Save changes" is the one filled button.
- The whole-schema diagram with zoom, drag and keys (`web/diagram.js`, `web/tablemap.js`, `web/map.css`) was committed just before this plan. It must keep working. Only its place and outer size change. Check it again in the narrower column.

### 3.9 Wording

Change only words on the screen. Server messages and stored values stay.

| Today | New |
|---|---|
| "Workspaces" screen title | "Ask your data a question" |
| "What the app knows" (`web/review.js:48`) | "Your tables" |
| "Connection" (`web/shell.js:23`) | "Database" |
| "Meaning", "Usage" | "What is this table?", "What is it used for?" |
| "Do not use in questions" | "Leave out of questions" |
| "Excluded" | "Left out" |
| "Joins" | "How tables connect" |
| "Foreign key" | "Set in the database" |
| "Glossary", "Term" | "Your team's words", "Word" |
| "Schema file, not connected" | "From a file, no database" |
| "Connected, schema not read" | "Connected, tables not read yet" |
| "Next: read the schema" | "Next: read the tables" |
| "Draft" | "Draft: check before you use the numbers" |
| "Draft, not run" | "Draft: not run" |
| "Needs your input" | "One question first" |
| "Show SQL" | "Details and SQL" |
| "What the SQL does:" | "What it does:" |
| "Cut at N rows." | "Only the first N rows." |
| "AI engine not running" | "The AI is not running" |

Keep "Workspace" and "SQL". Home says once: "A workspace is one database."

Take care: the screen finds the server's words "Read the schema again" to add a link (`web/core.js:139-141`). Keep that match as it is.

### 3.10 Empty states

Each says what is missing and the one next step.

| Where | Text and action |
|---|---|
| Home, no workspace | "Start with the sample shop, or add your own database." Buttons as in 3.7 |
| Chat, new | "What do you want to know about (name)?" with starter questions |
| Chat, no database | "No database is connected. You get SQL as a draft, not run." Link "Add my database" |
| Chat, no AI | Today's words, above the question box, with the setup link |
| Details, no answer | "Ask a question to see how it was worked out." |
| Your tables, none | "No tables yet. Add your database first." |
| Saved, History, Files, chat list | One line: "Nothing saved yet.", "Nothing has been run yet.", "No files yet.", "No earlier chats." |

### 3.11 What must not be lost

- Every function in the table of 3.4.
- New chat, open, rename, pin, unpin.
- The warning before leaving with changes that are not saved (`web/review.js:19-20`).
- The cloud notice line, the consent dialog and the values question, word for word.
- Create and delete a workspace, and the reason why a demo workspace cannot be deleted.
- Read the database again, read the schema again, upload and remove files, the glossary, join marks.
- Saved list, history, deleted workspaces and their queries, people, password, sign out.
- Keyboard use, visible focus, reduced motion.
- The page's security rules: no inline script or style, no outside fonts, images or scripts. The samples use inline styles for their bars. Do not copy that: keep the SVG chart.

### 3.12 Space use, measured

These are part of "done". Measure in the browser on the built app.

1. At 1280 and 1600 px wide, content boxes span at least 90% of the window width, on every screen after sign-in.
2. At 1280 x 800, a first answer with its chart or table, and the question box, are visible without scrolling. The result may have up to 10 rows. Make the upright chart lower (today 260 px, `web/results.js:123`) if needed.
3. At 1280 x 800, Your tables shows at least 15 closed rows.
4. At 1280 x 800, Home with three workspaces shows the steps, the button and all three without scrolling.
5. The top bar is 48 px or less. Closed rows are 28 to 36 px. Card padding is 12 to 16 px. Gaps are 8 to 12 px.
6. At 360 px every control is at least 40 px high, and no screen scrolls sideways.

Line 1 is about width. With only a few workspaces or tables, the bottom of a screen stays empty. That is expected: do not add boxes or controls to fill it.

### 3.13 Design cross-check

Done by a person who did not build the screen, before "done":

- One grid: left edges line up across the bar, the title and the content.
- One space scale and one type scale: no size or colour written outside the variables.
- One look for each part: button, field, card, badge, list row, tab, fold.
- One filled button per screen.
- Long names of tables, columns, files, chats and workspaces are cut or wrapped, and the full name can be read. Try a 60-character table name, a 200-character description and a name in another script.
- The two styles show the same words in the same places.
- The app is compared with the approved samples, screen by screen.

## 4. "Try the sample" must show a real result

Today "Try the sample shop" makes a workspace with no rows and no connection (`crates/dbsc-web/src/workspaces.rs:182-207`). The first try gives SQL only. This is the largest gap in "just try it". It is not a matter of looks.

What the app can do today:

- It queries two databases only: PostgreSQL and SQL Server (`crates/dbsc-core/src/database.rs:10-13`, `crates/dbsc-db`).
- SQLite is already a dependency, bundled, but for the app's own store (`Cargo.toml`, `rusqlite`).
- Every statement goes through one safety check with a dialect for each database: its own function list, printer, rules and size weights (`crates/dbsc-guard`, about 6,500 lines).

| Option | What the person sees | Cost | Risk |
|---|---|---|---|
| **A. A prepared example answer (recommended first)** | In the sample workspace, "See an example answer": a chart, a table and SQL, marked "Example, not from your data". Made-up rows written into the screen code. No AI call, nothing stored, no Run, no thumbs | Small. One new screen file, no server change | Low. It shows the shape of an answer, not that this AI can answer. The mark must be clear |
| B. A built-in read-only SQLite sample, through the same safety check | Real questions, real SQL, real rows, no install | Large, roughly 1,500 to 2,500 lines with tests (an estimate). A third database kind in the safety check, a SQLite function list, printer and rules, a read-only runner with time and row limits, prompt rules for the AI, new test cases, a model measurement | High. It widens the part of the app that protects data. It needs its own security review |
| C. Rows in a file, answered by a small engine inside the app | Real rows, no database | Very large. A second query engine to write and keep | High. Wrong numbers that look right |

One shortcut was looked at and is not offered: running the PostgreSQL form of the SQL on SQLite. The two read dates, division and text differently, so results could be wrong without any error.

Recommendation: build A now. Take B only as its own decision, if live answers on the sample matter enough.

## 5. Tasks and lanes

### 5.1 Tasks

Size: S, M, L. "Security look" says what a reviewer checks.

| Order | Task | Kind | Files | Done when | Size | Security look | Who |
|---|---|---|---|---|---|---|---|
| 0a | Split for lanes, no change in look: move `show()` and `sqlBlock` out of `ask()` into `answer.js` as `answerCard(...)`; split `app.css` by lane; split `ui_assets.rs` by lane; add empty `example.js` | Move | `chat.js`, `answer.js`, `*.css`, `lib.rs`, tests | All screen tests pass, the screens look as before | M | Text is still written as text | 1 builder |
| 0b | Variables for two styles, two themes and compact density | Style | `app.css`, `theme.js` | Both styles and themes show on old screens; contrast checked | M | Stored value is checked; no inline style | same builder |
| 0c | Shell: top bar, bottom bar, More, last workspace, Appearance screen | Screen | `shell.js`, `main.js`, `shell.css`, `core.js` (icons) | Every address opens; More works by keyboard; no side bar | M | Sign out still drops the key; cloud line always visible | same builder |
| 1 | Home and sign-in | Screen | `workspaces.js`, `guide.js`, `guide.css` | 3.7; space lines 1 and 4 | M | Sign-in unchanged; demo offers no sample | Builder A |
| 2 | Chat frame: three columns, chat list, drawer, question box, starters | Screen | `chat.js`, `chats.js`, `starters.js`, `clarify.js`, `chat.css` | 3.5 and 3.6; lines 1, 2 and 6 | L | Chat names as text; question box sends once | Builder B |
| 3 | Answer card and Details | Screen | `answer.js`, `names.js`, `explain.js`, `results.js`, `feedback.js`, `superset.js`, `answermap.js`, `results.css`, `answermap.css` | 3.4 table, row by row | L | Only checked SQL goes to Superset; CSV rules kept; Run still goes through the check | Builder C |
| 4 | Your tables | Screen | `review.js`, `tablemap.js`, `diagram.js`, `map.js`, `map.css`, `tables.css` | 3.8; lines 1, 3 and 6; diagram works by mouse, touch and keys | M | Saving keeps the same request and version check | Builder D |
| 5 | Other screens | Screen | `schema.js`, `settings.js`, `models.js`, `cloud.js`, `saved.js`, `admin.js`, `pages.css` | Two columns on wide; Appearance card; all old functions | M | Password and key fields unchanged; texts about what leaves the computer unchanged | Builder E |
| 6 | Example answer (option A) | Screen | `example.js`, its style in `chat.css` | Clearly marked; no request is sent; not in a demo | S | No API call, nothing stored | Builder B, after task 2 |
| 7 | Cross-check, browser check, fixes | Check | none | Section 3.13 and section 7 pass | M | | QA and a second reviewer |
| 8 | Update `docs/DESIGN.md` and link this file from `docs/PLAN.md` | Docs | docs | Matches the app | S | | after task 7 |

Overall size: large. Most of it is tasks 2 and 3.

### 5.2 Lanes

**First, alone: tasks 0a, 0b, 0c.** Nothing else starts before they are in.

**Then five lanes at once:** A (task 1), B (tasks 2 and 6), C (task 3), D (task 4), E (task 5).

Rules for lanes:

- A file belongs to one lane. Nobody edits another lane's file. Ask its owner.
- After task 0, nobody else edits `lib.rs`, `core.js`, `shell.js`, `main.js`, `app.css`, `shell.css`, `index.html`, `theme.js` or `ui_assets.rs`. A needed change goes to the builder of task 0.
- B and C meet at one function. `answerCard(context, question, answer)` returns `{ turn, details }`. B places both, C fills them. Agree on `context` in task 0a: chat number, the chat's first-turn and reply state, `askAgain`, and the known tables.
- `review.js` holds helpers that Chat uses (`sourceLabel`, `joinLabel`, `editState`, `mayLeave`). D does not change their names or arguments.
- `results.js` draws the charts and also serves the maps (`resultsSvg`, `resultsLabel`). C does not change those two.
- Files must stay joined in an order where a value is defined before it is used (`crates/dbsc-web/tests/ui_assets.rs`, `SCRIPTS`).

### 5.3 Tests that hold screen texts

The tests in `crates/dbsc-web/tests/ui_*.rs` look for exact words and code lines. Task 0a moves each screen's checks out of `ui_assets.rs` into one file per lane. Cross-cutting checks (no inline script, no HTML parsing, theme, focus, file order) stay in `ui_assets.rs`.

| Lane | Test files it may edit |
|---|---|
| A | `ui_home.rs` (new), `ui_guide.rs` |
| B | `ui_chat.rs`, `ui_chat_frame.rs` (new) |
| C | `ui_results.rs`, `ui_superset.rs`, `ui_answermap.rs`, `ui_answer.rs` (new) |
| D | `ui_map.rs`, `ui_map_helpers.rs`, `ui_diagram.rs`, `ui_tables.rs` (new) |
| E | `ui_rest.rs` (new) |

Known tests that must change:

- The phone "Menu" button (`v10_a_phone_has_a_one_row_menu...`): task 0c.
- Tests that read the first `@media (max-width: 48rem)` block as all phone rules (`narrow_css` in `ui_assets.rs`): task 0a, because the split makes several blocks.
- "Show SQL", the drop-down "Earlier chats", "What the app knows" and the menu names (`v9_plain_words...`, `v3_...`, `v4_...`): with the lane that changes the words.
- "What the SQL does:" in `ui_guide.rs` belongs to `explain.js`. Lane C makes the change there and lane A's tester is told. To avoid two editors, task 0a moves that one check to `ui_answer.rs`.

A changed test still checks the same promise. A promise is not removed to make a test pass.

## 6. The public demo

- No "Try the sample shop" and no example answer: the server makes no sample workspace there. The filled button on Home opens the prepared workspace, which is connected and has rows.
- The demo notice stays, one line with "More".
- No Superset link or card.
- New accounts are closed, and the sign-in screen says so.
- AI setup and the engine line offer nothing a visitor cannot do.
- Words say "this server" where they say "this computer" today (`web/core.js:19`).
- The style and theme choice works for a visitor. It is kept in the visitor's browser only.

## 7. Browser check list

First five minutes, as a new person, on an empty install:

1. Home says what to do and shows three steps and one filled button.
2. "Try the sample shop" opens Chat with starter questions.
3. The example answer shows a chart and is clearly marked. A real question gives a draft with SQL.
4. "Your tables": open a table, change a description, save.
5. "Add my own database" reaches the Database screen.
6. With no AI ready, the person is told and has one link.

Then:

- A new chat, a Home with no workspace, a search with no match.
- 200% zoom, and a touch screen if one is at hand.
- Each style (Calm, Friendly) with each theme (light, dark, auto), at 1280 x 800 and 360 px. Also 1600 px.
- The space lines of 3.12, with the measured numbers written down.
- Keyboard only: skip link, bar, More, chat list, rename, pin, question box, tabs, drawer open and Escape, diagram keys, save.
- Every row of the table in 3.4, with a connected database: a free answer, a saved answer, a question back, a refused one, a cut result, an edited run, a cancel.
- Every item of 3.11.
- A long table name, a long chat name, a long file name.
- The browser console shows no blocked script or style.
- The public demo form of section 6.
- Safari, Firefox and a real phone have not been checked for the samples. Check at least one phone.

## 8. Open questions for the project owner

The build can start on the recommended answers.

| Question | Recommended first answer |
|---|---|
| 1. Sample without rows | A: a marked example answer now. A real built-in sample (B) as a later, separate decision |
| 2. A "Comfortable" spacing choice (the samples have the switch, to compare) | Not now |
| 3. "Edit and run" SQL: inside Details, or a button on the card | Inside Details |
| 4. Chart first when a chart fits | Yes |
| 5. The word "Workspace" | Keep it, and explain it once on Home |
| 6. A nicer plain line, such as "Counted the customers in each city", instead of the text the app writes today | Keep today's text. Writing better lines is its own task |

## 9. After the foundation

Tasks 0a, 0b and 0c are in. This section is the contract for the five lanes.

### Targets

The target is the approved sample pages, Calm and compact, not something like them. Take sizes, spacing, colours, corners, borders and fonts from the variables. Never write a new number where a variable exists. A size the samples have and no variable holds (a column width, an avatar of 1.75rem) is copied exactly from the sample.

| Lane | Line |
|---|---|
| A (Home, sign-in) | Target = the sample page `home.html`; take values from the variables, never new numbers |
| B (chat frame, example) | Target = the sample page `chat.html` (chat list, log, question box); take values from the variables, never new numbers |
| C (answer card, Details) | Target = the sample page `chat.html` (answer bubble and "About this answer"); take values from the variables, never new numbers |
| D (Your tables) | Target = the sample page `tables.html`; take values from the variables, never new numbers |
| E (other screens) | Target = the shared parts of `tables.html` and `home.html` (cards, rows, fields, two columns); take values from the variables, never new numbers |

### File order

Script: `core`, `popup`, `cloud`, `shell`, `workspaces`, `schema`, `review`, `models`, `superset`, `settings`, `answer`, `names`, `chat`, `saved`, `admin`, `starters`, `clarify`, `chats`, `results`, `guide`, `explain`, `feedback`, `map`, `tablemap`, `diagram`, `answermap`, `example`, `main`.

Style sheet: `app` (shared, frozen), `shell` (frozen), `results`, `chat`, `guide`, `tables`, `pages`, `map`, `answermap`.

Frozen: `lib.rs`, `core.js`, `popup.js`, `shell.js`, `main.js`, `app.css`, `shell.css`, `index.html`, `theme.js`, `ui_assets.rs`, `tests/common/screen.rs`.

### The answer card

`answerCard(context, question, answer)` in `answer.js` returns `{ turn, details }`. `turn` is the question bubble and the answer. `details` is an element, empty today; lane C moves the parts of 3.4 into it. Today `chat.js` appends it under the turn; lane B puts it into the panel or the drawer, and shows nothing for an empty one. The fields of `context` are listed at the top of `answer.js`: `id`, `workspace`, `cloud`, `known`, `chat` (`number`, `replyTo`, `before`), `question`, `send`, `askAgain`, `isFirst`.

### Variables

| Variable | What it is |
|---|---|
| `--bg` | page |
| `--surface` | bar, cards, fields |
| `--sunken` | hover, code, quiet ground |
| `--line` | dividers and card edges |
| `--line-strong` | edges of controls |
| `--text`, `--muted` | text and quiet text |
| `--accent`, `--accent-text`, `--accent-soft` | the one strong colour, text on it, its soft ground |
| `--good`, `--good-soft` | success line (a "good" badge uses the accent) |
| `--warn`, `--warn-soft` | drafts and cautions |
| `--bad`, `--bad-soft` | errors and removals |
| `--code-fn` | function names in SQL |
| `--you`, `--you-text` | the person's bubble |
| `--nav-on`, `--nav-on-text` | the current place in the bar |
| `--avatar-bg`, `--avatar-text` | the mark beside an answer |
| `--chats-bg` | ground of the chat list |
| `--shadow` | cards, menus, the question box |
| `--s1` to `--s7` | space steps |
| `--fs-s`, `--fs-m`, `--fs-l`, `--fs-xl`, `--fs-xxl` | text sizes |
| `--r1`, `--r2`, `--r3` | corners: fields, panels, cards |
| `--r-btn`, `--r-avatar`, `--r-you`, `--r-bubble`, `--r-ask` | corners of buttons, mark, the two bubbles, question box |
| `--font`, `--mono`, `--head-weight`, `--lh` | type |
| `--focus`, `--stroke` | focus outline, icon line |
| `--bar`, `--bar-end` | height and end of a chart bar |
| `--tap` | height of buttons and fields |
| `--row` | height of a table row |
| `--bar-h` | height of the top bar |
| `--bottom` | what the bottom bar of a phone covers; sticky things use `bottom: var(--bottom)` |

### The shell

- Menu: `.topbar` (id `side`). Above 52rem it stands at the left: `.side-top` (`.brand`, `.mark`, `.brand-name`, `.side-toggle`), `.side-nav` with `.side-group`, `.side-head`, `.side-end`, then `.account.side-account` (`.email`, Sign out). Groups: Home, Chat; "Your data": Your tables, Database, Files; "Kept": Saved, History; at the bottom AI setup, Settings, Admin.
- Width: `--side` is 13.5rem, or 3.5rem with icons only (`:root[data-menu=rail]`). `data-menu` is `open` or `rail`: the stored choice `dbsc-menu`, else open from 90rem.
- Phone (52rem and below): unchanged, `.nav`, `.more`, `.more-button`, `.menu` as the bottom bar.
- Cloud line: `.cloudline` in `#cloud`, between the menu and `#view`; on a wide window it is sticky at the top and `--bar-h` is its height (else 0).
- The page: `#view` is the container `page`. A rule about the room of a screen asks `@container page (...)`, a script `pageQuery('(min-width: 72rem)')`. Viewport media queries remain for the phone forms.
- Workspace: `workspaceLine(workspace)` gives the line "Workspace: NAME (change)"; `titleRow(title, workspace)` gives the title with that line beside it, and `head()` takes it in place of the words: `head(titleRow('Your tables', workspace), lead)`. `workspace` is what `GET /workspaces/{id}` answers. Lane B calls it on Chat, lane D on Your tables, lane E on Database, Files, Saved, History, Settings and AI setup of a workspace. Lane A needs none.
- Page: `#view` holds `.page`; Chat adds `.chat`. The page uses the whole width; `.page.chat` still has its old limit in `chat.css`.
- Titles: `head(title, lead, ...actions)` gives `.page-head`.
- Steps: `stepList(hrefs, current, done)` gives `ol.steps`; `STEPS` holds the words. Home uses it.
- Appearance: `appearanceCard()`, already placed on Settings and on `#/settings`.
- Buttons: `primary` (one a screen), none (outlined), `ghost` (the samples' "quiet"), `small`, `chip`.
- Icons in `core.js`: `home`, `chat`, `schema`, `more`, `plug`, `upload`, `history`, `settings`, `chip`, `logo`, `copy`, `edit`, `pin`, `up`, `down`, `close`, `trash`, `search`, `chevron`, `download`, `chart`, `panel`, `external`, `info`, `play`, `send`, `plus`, `check`, `alert`, `out`, `admin`.

### Tests

| File | Holds |
|---|---|
| `ui_assets.rs` | rules for every screen, the shell, the file order |
| `ui_home.rs`, `ui_guide.rs` | lane A |
| `ui_chat.rs`, `ui_chat_frame.rs` | lane B |
| `ui_answer.rs`, `ui_results.rs`, `ui_superset.rs`, `ui_answermap.rs` | lane C |
| `ui_tables.rs`, `ui_map.rs`, `ui_map_helpers.rs`, `ui_diagram.rs` | lane D |
| `ui_rest.rs` | lane E |
| `ui_popup.rs` | the shared popup parts, the side menu |

### Shared popup parts

In `web/popup.js`, for every screen. Help goes behind `info`, adding and changing go through `editPopup`.

| Call | Gives |
|---|---|
| `info(text)` | a `span` with a round "!" button. `text` is a string or a list of paragraphs |
| `editPopup({ title, body, save, changed, saveLabel, extra, opener })` | a promise: the label of the button that saved, or `null` when closed without saving |
| `toast(text, undo)` | the message element; `undo` is optional and may be async |

Rules:
- Words go in as text, never as HTML. No `style` is written on an element (the security header refuses it).
- `info`: accessible name "More about this". Escape or a press outside closes it. Do not put it inside a `label`.
- `editPopup`: `body` is a node or a list of nodes. `save` may be async; throw to keep the popup open, the error is shown in it. `changed()` true makes Escape, the cross, Cancel and leaving the screen ask first. `extra` is `[{ label, save }]`. Draw the screen again after the promise, not inside `save`. The focus goes to the first field and back to `opener`. On a phone it is a sheet from the bottom.
- `toast`: one at a time, gone after 8 seconds, shown inside an open dialog when there is one.

### Wide top bar

Replaced by the side menu (section 11): there is no top bar on a wide window.

From 80rem the bar shows Database, Saved and History after Your tables, and "More" keeps Files, AI setup, Settings, Admin, the address and Sign out. Below 80rem they are all under "More" as before.

## 10. As built

State at commit `ae94762`, read in the code; the `path:line` notes are as of that commit. The rows after the table are later changes. Sections 1 to 9 are the plan as written. The screens are described in [DESIGN.md](DESIGN.md). The browser check list of section 7 and the measured figures of 3.12 are not repeated here. Section 11 replaces several rows of this table.

| Plan point | Result | What and why |
|---|---|---|
| 2 The setup steps become the three steps of Home | Differently | They stand on Home and in the chat of a workspace with no chat yet, not on the setup screens |
| 3.1 Top bar, More, bottom bar, which workspace, cloud line | As planned | The phone switch is at 52rem, as the samples have it (`web/shell.css:52`); other narrow rules stay at 48rem |
| 3.1 Workspace named under the page title, not in the bar | As planned | "Workspace: NAME (change)" (`web/shell.js:75-78`) |
| 3.2 Two styles, light and dark, compact, Appearance card | As planned | No "Comfortable" spacing. Text in fields is 1rem at 48rem and below (`web/app.css:208-211`). Contrast was not checked for this table |
| 3.3 Full width | Differently | Pages use the whole window and have no upper limit of 100rem (`web/shell.css:21`). Two columns start at 64rem (`web/pages.css:5`) |
| 3.4 Answer card order and where each function went | As planned | A reopened answer also has "Run this SQL" on the card, and a draft that is not run has "Copy SQL" and "Add my database" (`web/answer.js:313-324`) |
| 3.4 Nothing on a saved answer that ran | Differently | It keeps one "Saved answer" badge, so that the person sees it is a checked one (`web/answer.js:267-268`) |
| 3.4 Draft note in the last lines of Details | Differently | It is the first thing in Details and in no fold, so it is read without opening anything (`web/answer.js:328-332`). The mark on the card stays |
| "This is correct" after a reload | Limit | The app remembers which answers were saved only until the page is reloaded: a stored chat does not say it (`web/answer.js:55-63`) |
| 3.5 Details panel and drawer | As planned | The panel is at least 20rem, or 26% of the window (`web/chat.css:84`) |
| 3.6 Chat arrangement | Mostly | On a narrow window the chat list folds out from "Earlier chats". A phone leaves out the line under the question box when the model is on this computer (`web/chat.css:114`) |
| 3.7 Three steps on Home, and a press on a step | Differently | The steps show only while no workspace is ready, and are not links on Home; the button beside them is the way on (`web/guide.js:59`) |
| 3.7 Workspace rows, recent and saved questions | As planned | A recent question says when its chat was last asked in ("10 minutes ago", "Yesterday"). A workspace row is one line on a wide screen; long text is cut with dots and kept in its title |
| 3.8 Opened row shows fields and columns in place | Differently | On a wide screen or tablet the columns stand under the list; on a phone they are in the row (`web/review.js:154-162`) |
| 3.8 Map below 80rem is a fold above the list | Differently | The fold stands after the columns of the picked table, as in the sample (`web/tables.css:146-153`) |
| 3.9 Wording | Mostly | "What is this table?" became "What is in NAME?". The ticks still say "Do not use". "Meaning" stays for your team's words, and "Joins" in "Used in this answer". A question back has no badge. "AI engine not running" is unchanged (`web/chat.js:123`) |
| 3.10 Empty states | Mostly | Chat with no database has its own words, and "Add my database" is on the draft, not in the empty chat (`web/chat.js:252-254`) |
| 3.12 Space use | Partly | Database, Files and Saved have little content and stay above the blank-space target; nothing was added to fill them. No figure is recorded here |
| 4 Example answer (option A) | As planned | The app knows the sample workspace by its name, with no connection (`web/example.js:7-10`) |
| 4 Options B and C | Not built | A separate decision |
| 3.4 The one plain line of the card | As planned | A sentence made from the checked SQL; "Read from: ..." stays in Details and is the line only when no sentence can be made |
| 3.4 Result headings and chart labels | Added | The short description (28 characters at most) of a column the SQL shows as it is and that one used table alone has; a new name, a calculation or a name two tables have is the name in words. The real name is the title; downloads and copies keep it |
| 3.4 Row count and time | Differently | Under "Technical facts" in Details. A cut result, and "No rows.", stay on the card |
| An earlier chat opened again | Added | With a connection the SQL of its latest answer is run once by itself, by the same run as "Run this SQL", when the chat is opened by a press in the app; one opened from its address alone, and older answers, keep the button |
| 3.8 Folds of Your tables on a phone | Differently | "How tables connect", "Your team's words" and "About this database" stand behind one closed fold |

## 11. Redesign after the first review

The project owner looked at the released new look on a wide window (about 1915 x 910) and asked for a friendlier design. State at commit `e87dbb3`, read in the code; not checked in a browser for this section. The screens are described in [DESIGN.md](DESIGN.md).

| What was asked | What was built |
|---|---|
| The sign-in screen is not good | One centred block with a card of a fixed width; the demo notice is one line, which says the owner of the server can see what is entered, with "More" |
| Put help behind an info icon; add and change in a popup | Shared parts in `web/popup.js`: a "!" help button, a dialog to add or change, a short message with "Undo". Used on Your tables, Database, Settings and the help lines of other screens |
| Tables and columns with their link types, in a different view | Your tables as cards with column icons and link chips ("many to one"), a panel for the picked table with a picture from column to column and a sentence for each link, "See all links" in a dialog, a sheet on a phone |
| Think differently, make it friendlier | Home starts with one big ask box and tiles that ask at once; workspaces as cards. Chat asks under its heading in a new chat, with large starter tiles, and keeps the newest answer by the question box; "Show the result", and words before SQL. Database, Saved, History, Settings, AI setup and Admin as cards. Database, Saved and History stand in the top bar on a wide window (replaced by the side menu) |

What differs now from sections 2, 3.4 to 3.8 and 3.12:

| Plan point | Now |
|---|---|
| 2 The screen table: compact rows for Your tables, Saved and History; long columns in two for the rest | Cards |
| 3.4 and 3.5 Details | In words first: "What this answer used", assumed lines, "Keep the result"; the SQL is folded under "Show SQL". A card without rows has one filled button, "Show the result" |
| 3.6 Chat | The conversation stands at the foot of its column. With no answer the right panel is not shown. A new chat has the question box under its heading and large starter tiles; a conversation has three small questions over the box (two on a phone) |
| 3.7 Home | With a ready workspace: the ask box, which says where the question goes, not a line that says all is ready. The three steps show only while none is ready. Workspaces are cards, with a "New workspace" card |
| 3.8 One dense table, the map at the right, a save bar | Cards and a panel; the one-table map is gone, the diagram of all tables is in the "All links" dialog. There is no "Save changes" button: each popup and each link button saves at once, with "Undo" |
| 3.9 "Set in the database" as the word for a foreign key | Your tables says "From the database", "You confirmed it" or "Guess" |
| 3.11 The warning before leaving with changes that are not saved | Asked by an open popup with changes |
| 3.12 Space lines 3 and 4 (15 table rows; steps and three workspaces on Home) | Made for rows and steps; they no longer describe the screens |
| 3.13 One filled button per screen | Exception: each Saved card has its own filled "Run"; in Chat each answer without its rows has "Show the result" |

Look checks now include a window of 1920 x 910, next to 1280 x 800, 1600 px and 360 px.
