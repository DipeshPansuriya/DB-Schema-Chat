# DB-Schema-Chat - Product Requirements

**Version:** 0.5 | **Date:** 2027-01-01 | **Owner:** DipeshPansuriya | **Status:** Draft. Section 7 says what is built.

## 1. Summary
People who know the business but not SQL ask their database questions in plain language. They teach the app what the schema means (upload and review), connect a read-only user, and get SQL, explanation and results. **The app promises saved questions:** a checked question is saved and then answered again without the AI. A new question gets a draft that someone must check (PLAN.md 11.7, 11.10).

## 2. Goals
- G1: From empty workspace to first correct answer using only the screens.
- G2: No path lets the app change data.
- G3: Every answer shows its SQL, assumptions and model.
- G4: The AI is local by default: a 1-2 GB model on the CPU of this computer, picked from a built-in list, with nothing to type. A cloud model is an opt-in (ADR 0002).

Non-goals: a cloud model that is on by default or was not measured, a shared AI server, writing or changing data, dashboards, scheduled reports, NoSQL, cross-database joins.

## 3. Users
- **Business user:** asks questions, reads tables, may not read SQL.
- **Data owner / developer:** uploads schema material, corrects meanings and joins, checks SQL. In the prototype one person can be both.

## 4. Requirements

| ID | Requirement | Acceptance | Priority |
|---|---|---|---|
| FR-01 | Register and sign in by email | duplicate email refused | P0 |
| FR-02 | Workspaces, private to their owner | other users get 404 | P0 |
| FR-03 | Save a connection (PostgreSQL, SQL Server) | writable account refused; password never shown again | P0 |
| FR-04 | Introspect tables, columns, keys, comments | shown on Review | P0 |
| FR-05 | Upload DDL, CSV/JSON dictionary, MD/TXT/DOCX, Mermaid, DBML | merged, with a report of what was skipped | P0 |
| FR-06 | Upload PDF and ER image | stored, not read (no local model reads them) | dropped |
| FR-07 | Review and edit meanings, joins, glossary; exclude tables and columns | excluded items never reach the model or a query | P0 |
| FR-08 | Ask in plain language | SQL, explanation, assumptions, result table | P0 |
| FR-09 | Clarifying question with options | decided by rules, no model call; max 2 rounds, then stated assumptions | P0 |
| FR-10 | Follow-up questions | uses conversation context | P0 |
| FR-11 | Edit SQL and re-run | same guard applies | P1 |
| FR-12 | Mark an answer correct; it becomes an example | used in later prompts | P1 |
| FR-13 | AI model for the computer, limits per workspace | applies to next question | P0 |
| FR-14 | Query audit log | includes blocked attempts | P0 |
| FR-15 | Built-in model list with download, checksum and machine check | for the local models: no provider, address or key on any screen | P0 |
| FR-16 | Reporting views: suggested, reviewed, expanded before the guard | nothing is created in the database | P0 |
| FR-17 | Saved queries answer repeats without the model | zero model calls | P1 |
| FR-18 | Visible waiting stages, queue place, Cancel | cancel stops the AI | P0 |
| FR-19 | Say what the small AI is bad at | as PLAN.md 9.6 | P0 |
| FR-20 | Nothing leaves this computer unless the first account turns on a cloud model and the workspace's owner allows it | as installed: PLAN.md 9.9, answers with the internet off. Cloud: ADR 0002, sections 5 and 11 | P0 |
| FR-21 | Start a workspace from a SQL schema file, with no database connection (added 2027-01-01) | SQL is checked against the file and shown as a draft that is not run; nothing is executed; no saving of questions until connected (ADR 0006) | P1 |

### 4.1 Planned, not built (PLAN.md 16, added 2027-01-01)

Local models stay the default, no new package is added, public mode keeps its limits and the safety check does not change. Dark mode with a switch (asked again) is already built.

| ID | Requirement | Acceptance | Priority |
|---|---|---|---|
| FR-22 | Starter questions for each workspace | made by rule from saved questions and the stored schema; no model call; a press does not send | P1 |
| FR-23 | Choose the tables a question is about | 1 to 4 tables that are not excluded; used for that question | P1 |
| FR-24 | One automatic retry when the SQL is refused or fails | the setting exists; 1 becomes the default only if a measurement shows more right answers without more wrong ones | P1 |
| FR-25 | Help the small model with row limits on SQL Server | a clearer repair line; the safety check is unchanged; measured | P2 |
| FR-26 | Download the rows as CSV and copy the table | the rows on screen only; a cell that starts like a formula stays text | P1 |
| FR-27 | Bar or line chart of a number result | up to 50 rows; the table stays | P2 |
| FR-28 | First steps for a new user, and a sample workspace | checklist from the real state; sample without rows, not in public mode | P2 |
| FR-29 | A plain line that says what the SQL does | built from the SQL by rule; absent when unsure | P2 |
| FR-30 | Rate an answer | good or not good, kept with the chat, own chats only; saving stays "This is correct" | P2 |
| FR-31 | Rename and pin chats | pinned first, at most 10 | P2 |
| FR-32 | Open the checked SQL of an answer in a Superset the person already runs (PLAN.md 16.9) | address and database number set per workspace; SQL Lab opens with the SQL filled in and nothing run; no Superset login stored; not in public mode | P2 |

### 4.2 Planned, not built (PLAN.md 17, added 2027-01-01)

The app draws these itself, with no new package and no server change. Each picture has the same facts as text.

| ID | Requirement | Acceptance | Priority |
|---|---|---|---|
| FR-33 | See how tables relate: a map round one table on "Your tables", and a small map under an answer | key columns and kind of each join; no join is drawn that is not stored; keyboard and screen reader reach the same facts; readable at 360 px in light and dark | P1 |
| FR-34 | One diagram of the whole schema with zoom and drag | after FR-33; at most 100 tables drawn, above that the person filters by schema or search | P2 |

## 5. Non-functional
- Security: PLAN.md D4 to D6.
- Performance: query timeout 30 s default; AI answers may take 20-120 s on an office PC (not measured on such a PC); memory at least 8 GB for the Light model and 12 GB for Standard (PLAN.md 11.8).
- Privacy: result rows never sent to a model; no model or service outside this computer unless allowed as in FR-20; sample values go to a cloud model only with a second tick.
- Accessibility: keyboard usable, labelled inputs, readable in light and dark.
- UI: one task per screen, plain words, no dense dashboards.

## 6. Success measure
Promised question types: at least 80% correct and at most 10% wrong per set on the default local model (PLAN.md 9.7); zero successful writes from the attack corpus. (Phase 1 record with Claude Haiku: 11 of 12.)

**Not met.** At the gate (PLAN.md 11.3, step 7) the two local models got 10 of 34 simple questions right and none of 36 complex ones. The owner then narrowed the promise to saved questions (section 1).

## 7. State of the requirements (2026-12-31)

Read from the code: at commit `936a1ab`, and for the cloud part and FR-20 at `0bc1177`. FR rows not named here are built.

| ID | State |
|---|---|
| FR-08 | built; on a free answer the app writes "Read from: ..." and no assumptions |
| FR-09 | **not built** (PLAN.md 11.3, step 3). The app asks only "What is this about?" when nothing in a large schema matches |
| FR-12 | built as saved queries (FR-17). Saved questions are not put into prompts |
| FR-16 | part: views can be saved and checked through the API and are added before the guard. No suggestions, no screen, and no model is offered a view |
| FR-18 | built without a queue place: the screen says the AI is answering another question |
| FR-20 | built in code; the run with the network off is still to do. No cloud model is offered yet |
| FR-21 | built (2027-01-01) and measured on the PostgreSQL samples: no right answer lost without a connection, but drafts are weak (each built-in model about 10 of 34 simple questions right, none of 36 complex ones; [results](analysis/local-models-no-connection.md)). SQL Server is not measured. The browser check is open. In public mode only the first account may give a schema file (at most 128 KB) |

**Easier screens are built** (PLAN.md 15), read from the code at `b7adab1`. The browser check is open, and they are not yet on the hosted demo.

| What | State |
|---|---|
| Delete a workspace from its card and from Settings (FR-02). In public mode the account of a prepared workspace cannot delete it or remove its connection | built |
| Where each description came from, with the file name; a filter for tables without one (FR-07) | built |
| The tables and columns an answer's SQL names (a reading aid, not a safety check) | built |
| Change a description from an answer, then ask again (a saved answer does not change) | built |
| Mark a join wrong: not sent to the model, SQL that uses it is not refused (FR-07) | built |
| Add tables from another schema file, or replace all after a warning (FR-21); in public mode the first account only | built |

**The admin part is built** (PLAN.md 12), beyond the table of section 4:

| What | State |
|---|---|
| The cookie alone does not sign in (with FR-01) | built |
| The first account adds people, turns them off and on, gives new passwords; everyone changes their own | built |
| Delete a workspace from the screen; read the queries of a deleted one | built |
| Other accounts reach only database servers the first account uses | built |
| A command resets a forgotten password | built |

The admin part is closed. Security review: no Critical or High (PLAN.md 12.7), one new Low (R-1), fixed (`a337d01`) with one accepted limit, not read again. Screen checks in a real browser: 26 pass, 2 fail, 1 not run; the fails are fixed (`0a4af0e`) and pass in a browser at `b1433ed`. The model measurement after it is unchanged: 20 of 68. Still open: the cancel of a long statement on a live server (UNVERIFIED) and the items of PLAN.md 11.10.

**Cloud models (ADR 0002):** the server, the screens and the measuring harness are built, for OpenRouter and Ollama Cloud, with the local model as the default. Security review and second reading (by reading only): no Critical or High, the one Medium is closed, nothing blocks offering a model. The screens were checked in a browser against a fake cloud. The local model measures the same as before: 20 of 68. **No model is offered:** none is measured (ADR 0002, T5 and T6; T5 needs the owner's capped key). No real https exchange and no real provider answer (UNVERIFIED).
