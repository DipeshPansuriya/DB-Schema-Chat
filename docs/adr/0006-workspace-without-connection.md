# ADR 0006: a workspace without a database connection

Date: 2027-01-01. Status: accepted and **built**; its quality is **measured** on the PostgreSQL samples (section 8). The question of section 4 is answered. What was built, and where it differs from the design, is in section 11. Task list: [PLAN.md 14](../PLAN.md#14-a-workspace-without-a-connection-built-and-measured).

## Answer first

- A person gives a SQL schema file and says whether it is for PostgreSQL or SQL Server. The app reads it into the same stored shape that a live schema read produces, and everything after that (review, uploads, table selection, the model, the guard) is used as it is.
- The app writes the SQL, checks it with the guard against that schema, and shows it as **not run**. It runs nothing, because there is no database. The feature is done only when its quality is a measured number.

## 1. Context

The request (2027-01-01): a connection is not compulsory. A person may give the schema and details without sharing a connection, and the app has to write the query from them.

When this was designed, every step needed a connection (the table and "What already fits" describe the code of that time):

| Where | What it required then |
|---|---|
| `crates/dbsc-web/src/ask.rs:719` | `connection::open`, else `NO_CONNECTION` |
| `crates/dbsc-web/src/sources.rs:255` | a saved connection before any upload, else `NO_SCHEMA` |
| `crates/dbsc-knowledge/src/ddl.rs:49` | the dialect of a connected database, to read a SQL file |
| `crates/dbsc-knowledge/src/import.rs:51` | uploads only describe tables that already exist; they never create one |
| `crates/dbsc-web/src/ask.rs:542` | the SQL Server name rule read at connect; without it the guard refuses every statement |
| `web/app.js:1233` | "Connect a database before you ask your first question." |

What already fits:

- The guard never talks to a database (`crates/dbsc-core/src/database.rs:239`, the trait `TargetDatabase::guard`). It needs table names, column names, column types and the dialect (`database.rs:113` `AllowedObjects`).
- The catalog is one stored document of the shape `KnowledgeModel` (`crates/dbsc-core/src/knowledge.rs:10`). Table selection, the prompt, the Review screen and the uploads read that shape only.
- The SQL file reader already splits a file into statements, bounds each one, parses it in the right dialect and drops SQL Server storage clauses (`ddl.rs:101`, `ddl.rs:207`, `ddl.rs:268`). It reads `CREATE TABLE` only for foreign keys today, because columns come from the database.
- The app samples no values and counts no rows when it reads a schema (`crates/dbsc-db/src/schema.rs:18`). So a schema file that gives the same tables, columns, types, keys and comments gives the model the **same prompt** as a connection.

## 2. Where the schema comes from

### Options

| Option | For | Against |
|---|---|---|
| **A. SQL DDL file, parsed into the catalog shape** (chosen) | every database tool can export it; carries types, primary keys, foreign keys and (PostgreSQL) comments; the parser and its limits exist | new code to read columns and keys; parts of a dialect may not parse |
| B. A column list as CSV or JSON (table, column, type) | simple to parse; a person can make it with one query on `information_schema` | keys and comments are often missing; a second format to explain |
| C. No schema source: hand names and free text to the model | almost no code | the guard cannot check names; the screens that work on the schema have nothing to show; a second path through `ask` |

### Decision

**A now. B as a second step**, only if people cannot give DDL: a CSV `schema,table,column,type,pk,references`, with the export query shown on the screen, read into the same shape. The data dictionary CSV (`table,column,meaning,joins_to,values`) has no types and stays a details file. JSON and DBML uploads stay details files. Option C is rejected.

- New route `PUT /workspaces/{wid}/schema?dialect=postgres|sqlserver`, multipart `file`. It replaces the schema of the workspace from **one** file. It is not a side effect of `POST sources`, so a details file never changes which tables exist. Refused with 409 `HAS_CONNECTION` when a connection is saved.
- New function in `crates/dbsc-knowledge/src/ddl.rs`, beside `import` (`ddl.rs:42`): SQL text and dialect in, `KnowledgeModel` and report out.
- The result is written to `catalog`, then merged into `knowledge` with `merge` (`crates/dbsc-knowledge/src/merge.rs:15`), as `introspect` does (`crates/dbsc-web/src/connection.rs:237`). Descriptions and "Do not use" ticks survive a new upload.
- `catalog` gets a column `source` (`file` or `read`), added at start like the other late columns (`crates/dbsc-core/src/store.rs:25`). It is for the screen only.
- Details uploads (dictionary, description, diagrams, SQL keys and comments) then work as today: the check at `sources.rs:255` becomes "the workspace has a catalog".
- A file in which no table can be read is refused (`BAD_FILE`) and changes nothing.

### Reading rules (they make the shape equal to a live read)

1. PostgreSQL: a name written without quotes is stored in lower case. SQL Server: as written.
2. A table without a schema is `public` (PostgreSQL) or `dbo` (SQL Server), the defaults of the guard (`crates/dbsc-guard/src/rules.rs:886`). Of a three-part name the last two parts count.
3. Types are written as the live read writes them. PostgreSQL: as `format_type` (`int` and `serial` become `integer`, `varchar(60)` becomes `character varying(60)`, `decimal` becomes `numeric`, `timestamptz` becomes `timestamp with time zone`; a type of the user's own is kept with its schema). The guard reads these names (`rules.rs:259`). SQL Server: the forms of `crates/dbsc-db/src/sqlserver.rs` (`nvarchar(50)`, `decimal(10,2)`, else the bare name). A type the reader does not know is kept as written; the guard then takes the column to be neither text nor number.
4. Primary keys from the column or table definition **and** from `ALTER TABLE ... ADD CONSTRAINT` (the form of a `pg_dump` file). Foreign keys become joins with origin `fk`.
5. `COMMENT ON` gives meanings.
6. Lines that start with `\` are psql commands and are left out before a PostgreSQL file is split; otherwise one of them takes the next statement with it.
7. Data, grants, roles, settings and indexes are ignored and only counted. The report names every `CREATE TABLE` or `ALTER TABLE` that was not read.
8. A table whose column list the reader cannot see in full (a partition, `INHERITS`, `LIKE`, a computed column without a type) is left out and named, never stored in part.

### What is missing compared with a live read

| Missing | Effect |
|---|---|
| Row counts, sample values | none: the app uses neither today. Value lists still come from the dictionary upload |
| Real types | same as live when the file is current; a type alias the reader does not know is treated with more caution |
| Keys | only what the file declares. A file with columns only gives no joins: add them with a diagram or dictionary |
| Views | `CREATE VIEW` is not read (it names no column types). A question that a connected workspace answers from a database view is answered from the tables |
| SQL Server comments (`sp_addextendedproperty`) | not read in the first version: add meanings with the dictionary |
| Database errors | the app never learns that a query fails on the database; the repair loop sees guard refusals only |
| The check before a run that the schema is unchanged | nothing runs. An old file gives SQL for an old schema |

## 3. Dialect, asking, checking

### Dialect

The person chooses PostgreSQL or SQL Server with the file. Nothing is guessed from the text. It is stored as `dialect` in the catalog document, and replacing the file can change it. Guessing was rejected: simple DDL reads the same in both, and a wrong guess gives SQL that fails on the person's database.

For SQL Server the name rule cannot be read. The app takes names as **not case sensitive**, the default of SQL Server. A connection added later brings the real rule.

### Asking

```mermaid
flowchart TD
  Q[Question] --> C{Saved connection?}
  C -->|yes| L[As today: model, guard, run]
  C -->|no| S{Catalog there?}
  S -->|no| N[422 NO_CONNECTION: connect, or add a schema file]
  S -->|yes| M[Model writes one SQL] --> G[Guard against the catalog]
  G -->|allowed| R[status not_run: SQL shown, nothing executed]
  G -->|refused| B[status blocked; repair if repairs are on]
```

- `Target` (`ask.rs:547`) holds the connection secret as an option. The database object for the guard comes from the dialect (`connection.rs:74`). `Target::run` (`ask.rs:593`) ends after an accepted guard when there is no secret. With no secret and no connection there is nothing that could execute.
- `AskResponse` gets the status **`not_run`**: `sql`, `explanation` (`Read from: ...`), `columns` and `rows` empty, `ms` 0, `reason` empty. `answered` keeps meaning "ran and returned a result". A flag on `answered` was rejected: a client that ignores the flag would show an empty result as a real one.
- The guard's rules do not change. The SQL shown is the text that was written, as today; what the app adds at run time (row limit, time limit, hidden columns left out of `*`) is not part of it. The screen says to run it with a read-only account.
- Repair works as today with the guard's reason; there are no database errors. The prompt text is not changed.
- History: the message stores `status` `not_run`, the SQL and the explanation; reopening shows the same card. The query history gets one line with verdict `not_run` ("Checked, not run"); a refusal stays `blocked`. `typical_seconds` (`ask.rs:276`) counts `not_run` with `answered`.
- `POST run` stays `NO_CONNECTION`. The screen hides "Run this SQL" and keeps "Edit" and "Copy".
- `GET examples` and `viewProblems` check against the dialect of the catalog when there is no connection (`connection.rs:79`). Saving a view still needs a connection.
- `GET /workspaces` and `GET /workspaces/{wid}` (`workspaces.rs:72`, `workspaces.rs:125`) add `schemaSource` (`database`, `file` or null) and `dialect`.

## 4. Saved questions without a connection (answered 2027-01-01: B)

**Answer.** The project owner chose saved questions only once a database is connected (option B). Option A is not built. The options are kept below as they were put.

Today a save runs the SQL once (`crates/dbsc-web/src/examples.rs:205`). The app promises saved questions, and a free answer is only a draft ([PLAN.md 11.10](../PLAN.md#1110-where-the-project-stands-2026-12-31)).

| Option | What it means | Cost and risk | Undo |
|---|---|---|---|
| **A. Save, marked "never run by this app"** (recommended) | after the person ticks "I ran this on my database and the result is right"; the guard checks it; answered later without the AI, as `not_run` with that mark | one more builder task. Risk: a wrong query is saved and repeated. Without A this workspace has drafts only, and the app's main promise does not reach it | delete the saved question |
| B. Not until a connection exists | as today (`NO_CONNECTION`) | none | A can be added later |
| C. Save without any tick or mark | looks like a checked question | rejected: it would claim a check that did not happen | |

The first version is built as **B**. A is a separate last task, built only on a yes.

With A: `examples` gets `ran` (1 for all existing rows). When a connection is added, nothing is run in bulk. The next time the question is asked it is guarded and run as every saved question is (`ask.rs:913`); on success `ran` becomes 1; if the guard or the database says the SQL is wrong, the question goes to the model with "A saved query for this question no longer works.", as today.

A workspace that **had** a connection and lost it keeps its saved questions. They are answered as `not_run` saved answers, under A and B alike.

## 5. Adding and removing a connection

- **Adding.** `PUT connection` deletes the stored catalog (`connection.rs:202`), as today. The file schema is therefore never used for a run. Until the schema is read, a question answers `NO_SCHEMA`. The screen reads it right after saving.
- **Reconciling.** The live read wins for tables, columns, types, keys and dialect. What people and uploads wrote is kept by name (`merge`). `introspect` also returns `differences`: tables and columns only in the stored schema, only in the database, types that changed, and joins that are gone (at most 50 each), compared before the merge. The screen lists them once. This works for every re-read, not only for a first one after a file.
- **Removing.** New route `DELETE /workspaces/{wid}/connection`: it erases the saved connection with its password (`secure_delete`), at the person's own click with a confirm box. It refuses with 409 `BUSY` while a question or run goes on. The last schema read stays, marked `read` with its date, and the workspace asks without a connection. Nothing in any database is touched.
- **Back to a file.** With no connection, `PUT schema` replaces the schema.

## 6. What stays true

- The guard checks every statement that is shown as usable. No new path executes anything; a workspace without a connection has no secret to execute with.
- A file is untrusted data. It is parsed and never executed. The limits of today apply: 2 MB for SQL (`import.rs:15`), 20,000 statements and the per-statement size check (`ddl.rs`), one upload per user and 4 in the app, off the request workers.
- Cloud rules of [ADR 0002](0002-model-sources-local-default-cloud-opt-in.md) are unchanged. Table and column names from a file are schema data: they leave this computer only where the cloud is on **and** the workspace's owner allowed it. The notice, `localOnly` true by default and the gate stay as they are. A file gives no sample values.
- One model call at a time on this computer, one at a cloud model.
- Sign-in, ownership, CSRF header and the `STALE` check (`ask.rs:672`) apply to the new routes and to `not_run` answers.

## 7. The screen

Follows [DESIGN.md](../DESIGN.md): one task per screen, one main action, plain words, all file and model text through `textContent`.

- **Connection** (`web/app.js:387`): two choices at the top, "I can connect the database" (today's form) and "I have no connection, only the schema".
- The second choice: "Database the SQL is for" (PostgreSQL, SQL Server), a drop area for one SQL file, and the button "Use this schema". Above it: "No database is connected, so the app cannot run the SQL or check it against your data. You get a draft to check and run yourself." After the upload: how many tables and joins were read, and what was not read.
- Where the AI on this computer answers, also: "In our test with a connected PostgreSQL sample, each built-in model got about 10 of 34 simple questions right and none of 36 complex ones." The numbers of the new mode replace this once measured (section 8). SQL Server questions are not measured, and the screen says so for SQL Server.
- Setup steps (`app.js:327`) read AI, Schema, Upload, Review, Ask. The workspace tile (`app.js:369`) reads "Schema file, not connected" and opens Chat.
- **Chat:** empty state "No database is connected. A new question gets SQL as a draft, checked against your schema and not run." The answer card has the badge "Draft, not run", "Read from: ...", the SQL **open** (it is the answer here), "Copy" and "Edit", and under it: "Not run: no database is connected. Check the SQL, then run it with an account that can only read." No result table, no "This is correct" (until option A).
- History names the verdict "Checked, not run".

## 8. Measurement

Owner: database. Status, 2027-01-01: the harness mode is built (`f5c7f01`: `--no-connection`, `--schema-file`, `--score-sql`). **Measured on 2027-01-01** ([results](../analysis/local-models-no-connection.md)): of 34 simple questions Light got 10 and Standard 9 right, of 36 complex ones neither got any, and both numbers are the same connected without views. No PostgreSQL set lost a right answer without a connection.

- The harness (`samples/model_test.py`) gets `--no-connection`: same question sets, workspaces without a connection, schema from the sample's DDL file, the same dictionary, description and diagram uploads.
- The app returns SQL with `not_run`. The **harness** runs it against the sample database, as the read-only account `dbsc_ro` itself, in a read-only transaction with a statement time limit and the row limit of a run, and scores it with the same comparer. Only SQL that the guard accepted is run. A database error counts as "Database error".
- A connected run of the same commit is made beside it. With `--record-prompts` both ways, the prompts must be equal except for the blocks of database views; no model is needed for this.
- **Done means:** the numbers of both runs are written in `docs/analysis/`, and the screen states them. Where the file mode is more than 2 right answers below the connected run in a set, the cause is found and fixed first.
- SQL Server: its reader is checked by comparing the file's model with a live read of the sample. The 12 `shop` questions are measured on it too (2027-01-01, [results](../analysis/local-models-no-connection.md#sql-server)): connected without views Light 4 and Standard 3 right, without a connection 3 and 3.

## 9. The hosted demo

This mode needs a model. Phase A of the [demo](0005-hosted-demo.md) had none; phase B, with a small model, was deployed on 2027-01-01. The owner-only rule below was built after the image of that deploy, so it reaches the demo with a later release. In public mode `PUT schema` is for the owner alone; nothing else of the demo changes. Before it is opened to other accounts, the stored catalog is counted in the limits of an account.

**Decision record, 2027-01-01: the owner only on the hosted demo.** The owner may start a workspace from a schema file there and gets drafts that are not run; invited visitors get 422 `DEMO_LIMIT` before their file is read. The file is at most 128 KB, as an uploaded SQL file of the demo (the worst file of that size takes about 32 MB to read, one of 512 KB about 127 MB), and the stored knowledge at most 768 KB. The stored catalog is not counted: one account with at most 5 workspaces bounds it.

**Decision record, 2027-01-01: removing a connection in public mode.** This design did not say whether public mode allows `DELETE connection`. As built, the route is allowed there for every account, on its own workspace, while `PUT schema` is the owner's alone. A reading of the built code judged this acceptable. The screen there offers no removal, and the schema file to the owner only.

## 10. Out of scope, and risks

Not in this design: running SQL anywhere without a connection, reading a database backup or dump with data, views from DDL, SQL Server comments, several schema files, other databases than the two, a local scratch database built from the file (it would execute an uploaded file).

| Risk | Answer |
|---|---|
| The parser does not know a DDL form (vendor clauses, computed columns, partitions) | the table is named in the report and left out; the guard then refuses a query that names it. Fixtures from real export tools |
| A very large schema | the table selection that exists (at most 9,000 characters; 4 picked tables and their neighbours) applies unchanged; with no declared keys it has no paths to follow |
| The file is old or for another database | the screen shows the file name and date; the app cannot detect it |
| A person reads a draft as checked | its own status, badge and wording; no result table |
| Types written differently from the live read | type parity tests on both sample databases |

## 11. As built (2027-01-01)

| Part | Commits |
|---|---|
| Schema reader; only real type sizes are kept, and type text is cleaned before it enters the prompt | `19d5df3`, `beae4a7` |
| Sample schema files and live reads (`samples/schema-only/`) | `23b8bad` |
| Store, routes, `not_run`, saved-question check, removing a connection | `ec758fc`, `0632322`, `f2b1546`, `d02cdcf`, `15de14d` |
| Screens | `8a23f80` |
| Harness mode | `f5c7f01` |

The contract is [API.md](../API.md#a-workspace-without-a-connection) and the screens are [DESIGN.md](../DESIGN.md#without-a-connection); where their wording differs from sections 3 and 7, they are right.

- **Store:** `catalog` got two columns, `source` and `file_name`. Rows from before count as `read`.
- **Workspace routes:** `schemaSource` and `dialect` are left out, not null, while no schema is stored.
- **Removing a connection** also cuts back the store's write-ahead file and keeps the database's name rule with the schema read from it.
- **Not read from a file, by design:** views; PostgreSQL partitions, `INHERITS`, `LIKE`, `OF` a type and `CREATE TABLE AS`; SQL Server comments stored as extended properties; computed columns (the table is left out and named). An `ALTER TABLE` that drops, renames or changes the type of something is named as skipped and not applied.
- **Limits of a file:** 2 MB, 20,000 statements, 2,000 tables, 40,000 columns and joins. UTF-16 with a byte-order mark is read.
- **Samples:** from a file, `shop` gives 5 tables and 23 columns (its view is a table only in a live read); `bigshop` gives 69 tables, 326 columns and 101 joins.
- **Checks:** reviewed, low points fixed. The builder checked the screens in a browser, at desktop and 360 px width, with seeded rows. A real `not_run` answer from a model in a browser is not yet checked, and the browser check of the whole flow has not started.

## Consequences

- A person can try the app with a schema file and no login to their database.
- One new status, two new routes (`PUT schema`, `DELETE connection`), one new column, and one new reader. The guard, the prompts and the table selection are not changed.
- The rule of [ADR 0004](0004-security-fix-round.md) that only a schema read writes the catalog is widened: a schema file may write it while no connection is saved. A catalog from a file is never used for a run.
- The app gains a mode whose answers it can never check. That is why it is measured first and says so on screen.
