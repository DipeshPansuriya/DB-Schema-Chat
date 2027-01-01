# DB-Schema-Chat

Ask your database a question in plain language. Upload the schema, ER diagram and description, connect a
**read-only** user, pick a model that runs on your computer, and get the SQL, a short explanation and the result.
It is for people who know their database, can check SQL, and want to re-run checked questions without writing
the query again.

**Status: early.** The app promises saved questions. A new question gets a **draft** that you must check.
On two small sample databases the built-in AI got 10 of 34 simple questions right and none of 36 complex ones.
Read [Before you connect a real database](#before-you-connect-a-real-database) first: with PostgreSQL use a
throw-away copy only, with SQL Server a copy or a replica only.

## What works today
- Accounts, workspaces and an admin page.
- Connect to PostgreSQL or SQL Server with a read-only login; an account that can write is refused.
- Upload a schema, data dictionary, description and Mermaid ER diagram; review and correct what the app knows.
- See where each description came from and which tables and columns an answer's SQL names, change a description there, and mark a wrong join.
- Start a workspace from a schema file, with no database connection: the app then gives SQL drafts that are not run. A further file can add tables.
- Ask and chat; the app can ask you to clarify; a guard checks each statement before it runs.
- Mark an answer correct to save it. A saved question runs the same checked query again without the AI.
- Two built-in local models through Ollama.
- A [public mode](#public-hosted-mode) for a small hosted demo.

## What does not work yet
- No cloud model is offered. The cloud screens exist but the cloud cannot be turned on.
- No MySQL.
- Pictures and PDF files are not read.
- SQL Server accuracy is not measured. The model tests were run with PostgreSQL only.
- The Windows setup and run files have not been run on a Windows computer.
- A right answer to a new question is not promised.

## Requirements
- Rust 1.100 or later and a C compiler (SQLite and the TLS library are built from source). On macOS the Xcode
  command line tools, on Linux `cc`, on Windows the MSVC build tools.
- [Ollama](https://ollama.com) on the same computer, for the AI.
- At least 8 GB of memory for the Light model, 12 GB for the Standard model.
- A PostgreSQL or SQL Server database you are allowed to query, or the sample databases below (Docker).

## Install and run
```sh
git clone https://github.com/DipeshPansuriya/DB-Schema-Chat.git
cd DB-Schema-Chat
```

| | Mac, Linux | Windows |
|---|---|---|
| Setup (once) | `./setup.command` | `setup.bat` |
| Run | `./run.command` | `run.bat` |

Setup checks for Rust and a C compiler and names what is missing; it installs no program. It makes `.env` with a new
random `APP_MASTER_KEY` (an existing value is never changed), downloads the packages in `Cargo.lock` from crates.io
and builds the app. It is safe to run again. Keep `.env`: saved passwords cannot be read without the key.

Then open `http://127.0.0.1:5080` (**not** `localhost`), tick "I am new: create my account" and pick the model under
AI setup. `DBSC_PORT` chooses another port.

## Usage example
1. Create a workspace and connect your database with a read-only login.
2. Upload the schema files (see `samples/shop/` for examples).
3. Ask, for example, "How many customers are there in each city?"
4. Check the result, and read the SQL: in "About this answer" (on a smaller window, **Details and SQL** on the answer), open **Show SQL**. If both are right, choose **This is correct** there to save the question.

### Sample databases (optional)
`docker-compose.yml` starts a PostgreSQL (port 55432) and a SQL Server (port 51433) with the sample shop data.
Set `DEMO_PG_PASSWORD`, `DEMO_MSSQL_SA_PASSWORD` and `DEMO_RO_PASSWORD` in `.env`, then `docker compose up -d`.
The file uses `pull_policy: never`, so first `docker pull` the two images it names. The read-only user is `dbsc_ro`.

## Configuration
Set in `.env` (copy of `.env.example`); read once at start.

| Name | Meaning |
|---|---|
| `APP_MASTER_KEY` | required; 32 random bytes, base64 |
| `EnginePort` | Ollama port on `127.0.0.1` (empty: 11434) |
| `AllowRegistration` | `true` lets more accounts register; the first account can always be created |
| `CloudDailyLimit` | cloud calls per day for the whole installation (empty: 100) |
| `DEMO_*` | passwords for the sample databases only |
| `BindAddress` | IP address to listen on (empty: `127.0.0.1`); any other needs `PublicHost` |
| `PublicHost` | one host name, no scheme or port; turns on public mode |
| `OwnerEmail`, `OwnerPassword` | public mode: the first account, made at the first start; remove the password afterwards |

## Where your data goes
**As installed:** everything stays on this computer. The AI runs here, and every workspace is set to "Answer this database on this computer only". This app sends nothing to another computer, apart from queries to your own database. Ollama, the program that runs the AI, is separate and makes its own internet connections, which this app does not control and which were not examined.  
**In this version no cloud model is offered yet**, so the cloud cannot be turned on. No cloud model has been measured, and the cloud work is paused. What follows is how it would work once one is offered.  
**If the first account turns on a cloud model** (OpenRouter or Ollama Cloud): each workspace still stays on this computer until its owner allows the cloud for it. For every free question of such a workspace the app sends the question, the names, types and joins of the tables it picks, their meanings, the description and glossary, and in a follow-up the earlier question and SQL. These texts are sent as written, so a name or value typed into them is sent too. Result rows, the database address and login, and the SQL of views are never sent. Saved questions are still answered here.  
**Sample values go only with a second tick** ("Also send sample values to the cloud model", per workspace, off unless its owner ticks it; "Share data values with the AI" must be on too): then its lists of column values go too.  
With a cloud model a company outside this computer writes the SQL that is checked and run. It passes the same guard, and the conditions under "Before you connect a real database" apply in full.  
**Limits of the cloud part:**

- The daily limit of cloud calls (`CloudDailyLimit` in `.env`, default 100) is one for all accounts: one account can use it up.
- Cloud questions of all accounts wait in one line and are sent one at a time, so one account's questions delay the others'.
- Turning the cloud on first checks the key with a real call to the provider. It sends the key and no workspace data, and `CloudDailyLimit=0` does not stop it. A check that is cancelled, or overtaken by a change in another tab, leaves no line in the app's record of cloud calls.
- A provider key that was replaced or removed can stay, sealed (encrypted), in the app store's write-ahead file (`store.db-wal`) until the database next writes that file back (a checkpoint). Revoke an old key at the provider.
- The connection trusts the certificates this computer trusts. A company proxy, or an administrator of this computer who adds an own root certificate, can read the traffic.
- What was sent cannot be taken back. The provider charges for each call, and its terms decide what it keeps. Set an OpenRouter account to zero data retention only ("ZDR only").

## Accounts and workspaces
The Admin page (under More) shows your workspaces, your deleted workspaces with their queries, and lets you change your password. The first account also sees who can sign in there: it can add a person, turn an account off and on, give a new password, and read the server settings. After "Give a new password" the first account knows that password and could sign in as that person, so the person should change it at once (Admin, My password). Turning an account off, a new password, a password change and sign-out also stop what that sign-in had already asked for: no SQL is sent for it after that. A statement already in the database ends by itself.

To delete a workspace, use the bin button on its card on Home, "Delete workspace" in its Settings or Delete on the Admin page, and type its name. The saved connection with its password, the uploaded files, the schema knowledge and views, the schema as read, conversations, messages and saved questions are deleted. The history lines and the workspace's name and date are kept. Your database is not touched. This cannot be undone.

Forgot the password, and you have the files: `./run.command --reset-password <email>` prints a new one once and ends. It opens no port and starts no engine. Every sign-in of that account ends. If the app is running and says to wait after failed sign-ins, stop it and start it again (the count is in its memory).

## Public (hosted) mode
Setting `PublicHost` serves the app under that one host name, behind a proxy that ends TLS. The app itself speaks plain
http and must be reachable through the proxy only. In this mode nobody can register (the first account adds people),
a sign-in ends after 24 hours, and each account has small limits on workspaces, files, storage, chat turns and query
time. It is meant for a demo with sample data and invited people, **not** for real data. The files in
[deploy/](deploy/README.md) describe such a demo in two steps: first without a model (saved questions only), then with a small
model (`qwen2.5-coder:1.5b`) on the processor, in an engine container of the demo's own. The hosted demo runs with the model.
New questions get drafts, as above.
Details: [docs/API.md](docs/API.md) and [ADR 0005](docs/adr/0005-hosted-demo.md).

## Limits on requests
- **Failed sign-ins.** On one computer, 5 for an email within 15 minutes lock that email for 15 minutes. In public mode,
  5 for an email from one client address lock that address for that email, and 100 from all addresses together lock
  the email for every address, each for 15 minutes.
- **Uploads.** On one computer each account has one at a time and the app 4, one of them kept for the first account.
  In public mode the first account has one place and all other accounts share one. A further upload is refused
  (409 `BUSY`). A file that has not arrived within 60 seconds gives its place up.
- **Sizes.** Request bodies are limited per route, a workspace keeps at most 100 saved questions, and too many requests
  for the saved list at once are answered 429. The values are in [docs/API.md](docs/API.md).

## Models
The chosen model and how it runs (longest answer, context size, time limit, repair attempts, keep loaded, threads, GPU layers, thinking) are one set for the whole computer, under Settings, Advanced; the engine port is the setting `EnginePort` in `.env`. Max rows, query timeout and data sharing stay per workspace. GPU layers 0 keeps the model on the processor. Upgrading an existing data folder needs nothing: old provider settings are ignored.

`generate_series` is limited to 100,000 values (`MaxSeriesLength`), and its limits must be written in the query (or counted from today). On your own PostgreSQL also cap temporary files for the read-only user, so that no query can fill the disk: `ALTER ROLE <user> SET temp_file_limit = '1GB';` (run as superuser).

Model test on the sample questions: `./model-test.command --help` (needs Python 3).

## Before you connect a real database

**PostgreSQL: use a separate, throw-away copy only.** Never the live primary, and not a replica anyone depends on.
A security review did not pass PostgreSQL: a statement can use a large amount of server memory, and rules in the app
cannot fully prevent it. The database setup has to carry that risk.

**SQL Server: a copy or a replica only, never the live primary.** It passed the review on that condition.

A few forms of date and timestamp values written as text can give wrong rows on PostgreSQL.

**PostgreSQL: all six of these**
1. Its own server or container with a hard memory limit and nothing else on it. A restart or the loss of it hurts nobody, and the data can be loaded again. A crash of the server ends every session and empties `UNLOGGED` tables.
2. `vm.overcommit_memory=2` on its host, so that a greedy statement gets "out of memory" instead of a kill (not tested here).
3. On the role: `temp_file_limit`, `work_mem` and a `CONNECTION LIMIT` clearly above 4 (for example 8 or more): the app runs up to 4 statements at once, and a cancel needs one more connection. For example, run as superuser: `ALTER ROLE <user> SET temp_file_limit = '1GB';`. A `statement_timeout` on the role has no effect on runs: the app sets its own for each run, up to 300 seconds.
4. A new login with `SELECT` only on the needed tables or views, with column grants for sensitive columns ("Do not use" on the "Your tables" screen is not a database permission). No user or extension function that the account can execute (check what `PUBLIC` grants), and no operator or cast that wraps a function running with its owner's rights (`SECURITY DEFINER`).
5. TLS on, with the certificate checked ("Trust the server certificate without checking it" off). `AllowRegistration` left off.
6. Whoever reads the answers knows the date and timestamp warning above.

Version 16 or newer is advised; the app does not check the version.

**SQL Server**
- A copy or a replica with its own memory limit (`max server memory`). **Never the live primary.**
- A new login with `SELECT` only on the needed tables or views, with column grants for sensitive columns.
- The login's default schema is `dbo`.
- TLS on, with the certificate checked.
- Resource Governor where the edition has it, and a maximum size for `tempdb`.
- Read-committed snapshot, or a replica.
- `AllowRegistration` left off.
- No large `xml` values in the granted tables. The app refuses a result column of type `xml`; the database still reads the values.
- Not measured: how SQL Server takes many levels of sub-queries that the app accepts, and how much memory many copies of a value use. The copy or replica condition carries this.

### What the app does not promise

**The app does not promise a right answer to a new question.**

Use it like this. Save the questions that someone who knows your data has checked. A saved question gives the same checked query again, with fresh numbers, and for another month or year if the question names one. No AI is used for it. It is only as right as the check that was done.

A new question gets a **draft**. Do not use its numbers until someone has checked the SQL. In our test on two small sample databases the built-in AI got 10 of 34 simple questions right and none of 36 complex ones. On simple questions, a third to a half of the results it showed were wrong. On complex ones, none it showed was right. The app cannot tell you which results are wrong.

Tested with PostgreSQL only. SQL Server is not measured.

These stay open. The database setup above limits some of them and does not remove them all.

- **Server load.** Heavy queries can use much memory and temporary disk on the database server. A time limit does not
  bound memory.
- **Large values.** The app stops a result at 16 MB of cell text, but the database still builds the whole value.
- **Columns marked "Do not use"** are not a database permission: a view can still return their data, a renamed column
  loses its mark, and descriptions that mention the column still reach the model. Restrict them in the database.
- **Functions in the database** that run with their owner's rights can reach more than the account itself. Check them.
- **Schema changes during a run** are not locked out.
- **Other accounts** can use only a database server that a saved connection of the first account uses (in public mode
  also the same database and user). The first account is not limited.
- **This computer.** Other programs running on it are not defended against. Anyone at it can lock an account with wrong
  passwords. Sign-in counts are kept in memory and a restart clears them.

## Tests
```sh
cargo test --workspace --offline --locked
cargo clippy --workspace --all-targets --offline --locked
```
Run setup (or `cargo fetch --locked`) once before these.

## Project layout
| Path | Content |
|---|---|
| `crates/` | `dbsc-app`, `dbsc-web`, `dbsc-ai`, `dbsc-db`, `dbsc-guard`, `dbsc-knowledge`, `dbsc-core` |
| `web/` | the pages (static HTML and JavaScript) |
| `deploy/` | compose files and notes for the hosted demo |
| `samples/` | sample databases, questions and the model test |
| `tests/` | gate mapping |
| `docs/` | design, API, decisions and test reports |

## Documentation
| File | What |
|---|---|
| [docs/PRD.md](docs/PRD.md) | requirements |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | components and flow |
| [docs/API.md](docs/API.md) | endpoints |
| [docs/DATABASE.md](docs/DATABASE.md) | the app's own store |
| [docs/DESIGN.md](docs/DESIGN.md) | screens |
| [docs/AI-PROMPTS.md](docs/AI-PROMPTS.md) | prompts |
| [docs/PLAN.md](docs/PLAN.md) | plan, decisions and history |

See also [Contributing](CONTRIBUTING.md) and the [Security policy](SECURITY.md).

## License
MIT. See [LICENSE](LICENSE).
