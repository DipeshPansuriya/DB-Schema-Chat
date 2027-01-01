# ADR 0003: the backend in Rust

> Commit hashes and the tag `dotnet-final` named in the documents point to the history before publication, which is not part of this repository.

Status: accepted (design). 2026-12-30. One thing waits on the owner: the new crate files (section 2). State 2026-12-31: the backend is built in Rust with those crates (`Cargo.lock`) and the C# is deleted; where the project stands: PLAN.md 11.10.
Reference: git tag `dotnet-final` (`d26fabc`: clean build, 507 tests passed). C# is deleted from the tree.

**Answer first:** a Cargo workspace (axum, sqlx for PostgreSQL, tiberius for SQL Server, rusqlite). Both guards parse with `sqlparser`, accept only what an exhaustive walker understands, and send the database **SQL the app writes itself** from that result, never the model's or user's text. 9 new crate files, 2.2 MB.

## Context

Decision, 2026-12-30: convert the API from .NET to Rust first; MS SQL and PostgreSQL are the two major databases; delete all C#. The plain HTML/JS front end stays (our reading). Conversion comes first; other work is paused until parity.

Constraints: fewest new downloads; no users yet; same HTTP contract (`API.md`); the Critical and High fixes of review 3079 (`3d26cff`) must survive; SQL Server is as important as PostgreSQL.

The hard part: the SQL Server guard used Microsoft's own parser (ScriptDom). Rust has no equivalent. Any Rust parser can read some text differently from SQL Server.

## 1. Stack

Rust 1.100.1, edition 2024. "Cached" means already in `~/.cargo/registry/cache`.

| Need | Choice | Cached | Reason |
|---|---|---|---|
| Web, runtime | `axum` 0.8.9 (`http1,json,query,multipart,tokio,tracing`), `tokio` 1.55.0 | yes (multer no) | standard pair; no `tower-http`: the 5 front-end files are built into the binary |
| PostgreSQL | `sqlx` 0.9.1, only `runtime-tokio,postgres,tls-rustls-aws-lc-rs-native-roots` | yes | `tokio-postgres` is not cached. Gives prepare (one statement, checked by the server) and the text protocol (values as PostgreSQL writes them) |
| SQL Server | `tiberius` 0.13.0 (`tds80,rustls,chrono`), `tokio-util` compat | yes | the maintained native TDS driver (0.13.0, 2026-09). `rustls`, because its README says native TLS fails on macOS. No pool (`bb8` dropped): the reference used none |
| App store | `rusqlite` 0.41.1 `bundled` | yes | small, synchronous, same SQLite file. Resolves beside sqlx without a `libsqlite3-sys` clash |
| Engine HTTP | `reqwest` 0.13.2, no TLS (`stream,json`) | yes | the only outbound HTTP is loopback. Redirects and proxy off |
| Sealing, password hash, random | `aws-lc-rs` 1.19+ (`aws-lc-sys` only) | yes | one library already needed for TLS gives AES-256-GCM, PBKDF2-HMAC-SHA512 and HKDF: no `aes-gcm`, no `argon2` download |
| SQL parser | `sqlparser` 0.64.0 (`std`) | **no** | see section 3. Apache 2.0, Apache DataFusion project |
| DOCX | `zip` 9.10.1 (`deflate-flate2-zlib-rs`), `quick-xml` 0.41.0 | zip no | untrusted archive: a maintained reader, not our own |
| CSV | `csv` 1.4.0 | **no** | quoting rules are easy to get wrong |
| Cookies / sessions | own: AES-GCM sealed payload in the `dbsc` cookie | | no `tower-sessions`, no new store table; survives restart |
| Machine check | `libc` (Unix), `windows-sys` 0.61.2 (Windows) | yes | replaces `sysinfo` and its downloads |
| Logging, errors, other | `tracing`, `tracing-subscriber`, `thiserror`, `serde`, `serde_json`, `chrono`, `regex`, `base64`, `futures-util`; tests: `tower`, `tempfile` | yes | |

Licences (crates.io, 2026-12-30): all MIT, Apache-2.0, ISC, Unlicense or CC0.

Options not taken: actix-web (more new crates, nothing gained); `sqlx` for SQL Server (it has none); ODBC (needs a system driver on every PC); `ring` (would work; `aws-lc-rs` is rustls' default and tiberius pulls it anyway).

## 2. New crate files (need the owner's approval before download)

From a resolved lockfile (`docs/rust-port/`), compared with the local cache, target `aarch64-apple-darwin`. Nothing was downloaded; sizes are the HTTP `Content-Length` of each file.

| Crate file | Bytes | Why |
|---|---|---|
| `sqlparser` 0.64.0 | 508,577 | SQL parser (top level) |
| `zip` 9.10.1 | 266,254 | DOCX (top level) |
| `csv` 1.4.0 | 888,642 | dictionary upload (top level) |
| `csv-core` 0.1.13 | 26,119 | from csv |
| `multer` 3.1.0 | 25,980 | from axum file upload |
| `constant_time_eq` 0.6.2 | 26,315 | from zip |
| `nix` 0.32.0 | 349,366 | from zip (macOS only) |
| `typed-path` 0.13.0 | 122,136 | from zip |
| `zeroize_derive` 1.5.0 | 12,034 | from zeroize |
| **9 files** (3 top level, 6 transitive) | **2,225,423** | 219 other crates come from the cache |

The lockfile also names three web-assembly-only crates (`sqlite-wasm-rs` 0.6.3, `rsqlite-vfs` 0.2.0, `wasm-bindgen-futures` 0.4.81, 2.8 MB) that a Mac or Windows build never uses. Download only with `cargo fetch --locked --target aarch64-apple-darwin`, then work `--offline --locked`. A bare `cargo fetch`, `cargo metadata` or an editor's Rust plugin would fetch them too.

## 3. The SQL guard

### PostgreSQL: how directly the old guard maps

The old guard used SqlParserCS 0.6.5, a C# port of this same Rust crate, so node names and behaviour are close. Not one to one: current `sqlparser` has reshaped parts of the tree (for example `SELECT` is `Statement::Query`), and the old walker visited nodes by reflection, which Rust does not have. The rules (allow-lists, scope, column, size and series checks) port as they are; the walker is rewritten.

### SQL Server: options

| Option | For | Against |
|---|---|---|
| A. `sqlparser` MsSql dialect, strict walker, original text sent to the server | least code | safety rests on `sqlparser` reading every text as SQL Server does. Its own README says it is a syntax parser that does not promise any dialect's rules. Not acceptable alone |
| B. Own strict parser for the SELECT subset | full control, no dependency for T-SQL | a lexer and parser to write and keep correct; more refusals of ordinary model SQL at first; the same "do we read it as the server does" question, on our code |
| C. tree-sitter grammar | runtime cached | built for editors: recovers from errors; no T-SQL grammar we can rely on or have cached. Rejected |
| D. Ask SQL Server (`SHOWPLAN_XML`, `sp_describe_first_result_set`) | the real parser | needs extra rights the read-only account should not have; incomplete for functions and names. Rejected |
| E. Keep ScriptDom as a .NET helper process | identical | keeps C# and a .NET runtime. Against the instruction |
| **F. A + rewrite (chosen): parse, lower to our own small tree, write the SQL again** | the server only ever reads our regular output | a printer to write and test; a few constructs must be taught to both |

### Decision: F, for both dialects

```mermaid
flowchart LR
  T[SQL text: model or user] --> S[Size, token and depth limits, then character rules]
  S --> P[sqlparser, dialect of the database]
  P --> W[Walker: every field named, unknown refuses]
  W --> I[Our own query tree]
  I --> R[Scope, table, column, function, size and series rules]
  R --> E[Printer: canonical SQL]
  E -->|SafeSql, the only executable type| D[(Database)]
```

Rules the build must follow:

1. **Only the printer's output is executed.** `SafeSql` can be made by the guard only, and `execute` takes nothing else.
2. **Total walker.** Every struct is destructured naming every field (no `..`): each is lowered or checked empty. Every `match` on a parser enum ends in a refusing arm. A new parser version then fails to compile or refuses; it cannot pass something unseen. Panics are caught and refused.
3. **Printer.** Every identifier quoted (`[x]` with `]]`; `"x"` with `""`), ASCII space between all tokens, every binary and unary operation in parentheses, literals re-encoded, no comments possible. Operators, functions, types and date parts come from fixed enums, never copied text. PostgreSQL plain functions are written `pg_catalog.name` (stricter than the reference; syntax forms such as `coalesce` stay bare).
4. **Names cannot be confused.** Workspace tables are printed schema-qualified with the spelling stored in the workspace. WITH queries are printed under generated names (`__c1`) and aliased back, so no collation rule can make the server read a real table where we saw a WITH name (closes H5 by construction). The collation rule still gates matching: unknown rule refuses; case-insensitive matching is ASCII only, other characters must match exactly.
5. **Characters.** Outside literals and quoted names only printable ASCII, space, tab, CR, LF. Names with control characters or leading or trailing spaces, or over 63 bytes (PostgreSQL) or 128 characters (SQL Server), are refused. Literals with control characters or a backslash are refused (T-SQL joins lines on backslash-newline). PostgreSQL names fold ASCII only.
6. **Kept from the reference:** write or unsafe word means final refusal (also when unparsable); refused comments, backslash, `$`; operator-run check; function allow-lists; column check (`alias.name` must be a column); `MaxSqlLength/Tokens/Depth` before any parse; parse, walk, print **and drop** on a 64 MB thread; text growth, padding and ISO-date series limits; 500-row cap; read-only walls.
7. **Response and audit** keep the original SQL, as before.

### How sure

- Safety of the shape: high. A parser difference now changes what we *understand*, not what the server *receives*. The worst case is a wrong or refused answer, not a hidden write.
- That `sqlparser` 0.64 parses enough T-SQL: **UNVERIFIED**. It is not downloaded, so nothing was run.
- That the printer's output is read by both servers exactly as we mean it: to be proved, below.

### Proof, first build step of lane A (both dialects)

1. Whole corpus: every attack refused, every must-allow accepted (93 + 55 attack, 23 + 14 allow, 5 + 3 case-sensitive).
2. Every repro of review 3079 (C1, H1, H3, H4, H5, and the `INFORMATION_SCHEMA` one of M3 stays as the reference behaves) and the old "hiding place" cross product.
3. Re-parse: `parse(print(tree)) == tree` for every accepted statement and for generated trees.
4. Server truth on the sample containers: every must-allow statement gives the same columns and rows printed as original; for every Unicode code point, a literal and a quoted alias holding it come back unchanged or the guard refused it; on a case-sensitive and an accent-insensitive collation the CTE and table repros stay refused.
5. Probe list for T-SQL: `TOP (n) PERCENT WITH TIES`, `OFFSET FETCH`, `CROSS/OUTER APPLY`, `CONVERT(type, x, style)`, `TRY_CAST`, `IIF`, `DATEADD/DATEDIFF/DATEPART` date parts, `N''`, `alias = expr`, window frames, `WITHIN GROUP`, `AT TIME ZONE`, `generate_series`.

**Fallback** if step 1 or 5 fails and cannot be fixed by teaching the walker or printer: option B for T-SQL only, a hand-written parser producing the same tree. Walker rules, printer, tests and PostgreSQL stay. No new crate. If a failure is on the safety side (the server reads our printed text differently), the construct is removed from the printer, not worked around.

## 4. Parity

Gates and the test mapping are in PLAN.md 10.4. Deliberate differences from the reference:

| Change | Why |
|---|---|
| Database receives rewritten SQL | section 3 |
| Sign-in cookie format is new (same name, flags, 14 day sliding life) | own sealing; users sign in again |
| PostgreSQL session time zone is set to this computer's zone | `sqlx` forces UTC at connect, which would move `current_date` |
| SQL Server `money` passes through a 64-bit float in `tiberius`: exact to about 15 digits | driver limit; test and state on screen if it matters |
| `sql_variant` and CLR types (geography, hierarchyid) may show differently (raw bytes for CLR types) | driver decodes them its own way; lane B compares and decides the display |
| Model file download client is not ported | unused while Ollama downloads; returns with step S1, with TLS |
| A non-JSON body sent to `POST /api/auth/login` gets 400 with the error body of `API.md`; the reference sent an empty 400 | found by the harness, accepted by the coordinator |

Store and secrets stay compatible at no cost: same `schema.sql`, same sealing layout (nonce, cipher text, tag, key `APP_MASTER_KEY`), same password hash format (ASP.NET Identity v3: PBKDF2-HMAC-SHA512, parameters in the header).

## 5. Layout

See PLAN.md 10.2. A workspace of small crates rather than one crate, so parallel lanes on one working tree compile and test their own crate.

## Consequences

- One native binary, no .NET runtime on the user's PC; C compiler needed to build (SQLite, aws-lc).
- We now own the T-SQL safety that Microsoft's parser gave. An **independent security review of the Rust guards is required before any "safe" claim**, and the review 3079 checklist still applies before a real database.
- New SQL features need walker and printer work, not only an allow-list entry.
- `README.md` still describes .NET until build step 0.

## Sources

[datafusion-sqlparser-rs](https://github.com/apache/datafusion-sqlparser-rs), [MsSqlDialect 0.64.0](https://docs.rs/sqlparser/0.64.0/sqlparser/dialect/struct.MsSqlDialect.html), [tiberius](https://github.com/prisma/tiberius), crates.io API for versions, dates and licences (2026-12-30); cached crate sources for sqlx and tiberius features.
