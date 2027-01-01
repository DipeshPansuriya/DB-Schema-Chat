# ADR 0004: how the findings of security review 3083 are fixed

Status: accepted, **built** (HEAD `fde2542`), **amended** 2026-12-30. The fix round is closed: SQL Server passed the last re-check, PostgreSQL did not. The closing patches were re-checked on 2026-12-31 (hold with conditions); the fixes for its findings are in [the amendment of that task](#amendment-of-2026-12-31-the-findings-of-re-check-3298), **built** (`5e22434`, `eef454a`, `cfa386f`). A reading of them found the High K-1 on PostgreSQL; it is fixed (`c8cde93`) and was read again: it closes in the weight. The effect on a server is confirmed as a query shape on PostgreSQL 16.16 (section 15); no memory or time was measured. Task B4 (PLAN.md 11.9) is built (`d97b9dc`; section 18). State at `936a1ab`: the full run with both sample servers up passed (751 tests, `server_truth` 13 among them); the cancel of a long statement on a live server was still UNVERIFIED. Since then it is **confirmed on PostgreSQL** ([report](../analysis/cancel-proof-throwaway.md), section 18); on SQL Server it was not tested that way and stays UNVERIFIED.
Input: review, [screen test](../analysis/e2e-rust.md), [ADR 0003](0003-backend-in-rust.md). Build steps and tests: PLAN.md 10.10.

**Answer first:** collecting aggregates leave PostgreSQL; every allowed function carries a size class; the guard's table and column list comes from a stored schema read that the user cannot edit; the database refuses accounts that could use the `x.name` call form on user functions; excluded columns are cut out of the SQL the app writes. No real database until the reviewer re-checks and the database-side conditions are met. **Amended:** the outcome is in [Final verdict](#final-verdict-and-the-end-of-the-re-check-loop): PostgreSQL only as a throw-away copy, SQL Server only as a copy or replica.

Sentences marked **Amended** were wrong or incomplete once built; the rules as they are now stand in [Amendments after the re-checks](#amendments-after-the-re-checks).

## Context

Open: 1 Critical (C1), 1 High (H1), 5 Medium (M1 to M4, N1), 6 Low. The design of ADR 0003 (only the printer's output runs) held. The gaps are in the rules, in where the rules get their facts, and in the web limits. There are no users yet, so stored data may change shape.

## C1: memory growth on PostgreSQL

### (a) and (b) The function allow-list

| Option | For | Against |
|---|---|---|
| Patch the four named functions | small | the class stays open for the next function |
| **A size class per function (chosen)** | a function cannot be listed without one | a table to keep |
| Limit result size at run time | simple idea | the memory is already used when the result exists |

Each entry of the allow-list becomes `(name, Size)`. `call()` matches `Size` with no catch-all arm, so a new function or class does not compile until handled.

| Class | Rule | Functions |
|---|---|---|
| Scalar | number, bool, date, interval or one character | counts, sums, statistics, math, date and time functions, `length`, `len`, `ascii`, `chr`, `char`, `position`, `strpos`, `charindex`, `patindex`, `array_length`, `cardinality`, `to_date`, `to_number`, `to_timestamp`, ranks |
| NotLonger | no longer than its longest argument | `lower`, `upper`, `initcap`, `trim` family, `substring`, `substr`, `left`, `right`, `reverse`, `split_part`, `translate`, `coalesce`, `nullif`, `greatest`, `least`, `isnull`, `choose`, `iif`, `min`, `max`, `mode`, `percentile_*`, `lag`, `lead`, `first_value`, `last_value`, `nth_value` |
| Joined | parts add up, the separator counted between every pair | `concat`, `concat_ws`, `stuff`, `overlay` (also `\|\|` and text `+`) |
| Replaced | text times `ceil(len(with) / len(find))`; `find` and `with` must be written texts | `replace` |
| Formatted | the format must be a written text of 100 characters at most; counts as 10 times its length | `to_char`, `format` |
| Sized | written width, as now | `str` |
| Collected | bounded by the server's own type, see (c) | `STRING_AGG` (SQL Server only) |
| Rows | series rules, as now | `generate_series` |

**Removed:** `string_to_array`, `array_to_string` (no report needs them; `split_part` stays), and on PostgreSQL `string_agg` and `array_agg`.

**Amended:** `to_number` needs a written format; `percentile_disc` and `percentile_cont` take only a written fraction; `power`, `exp`, `^`, `round` and `trunc` take only small written numbers (A2 to A4).

**Counting.** Today a written text counts as nothing, which is the `concat_ws` hole. A size is now two numbers, `k` and `c`: the value is at most `k` times the largest stored value plus `c` written characters.

- Joined adds both, including `(n - 1)` times the separator. Replaced multiplies both.
- Across query levels: `K = K * max(1, k)`, `C = C * max(1, k) + c`.
- Limits: `K` at most `MaxTextGrowth`, whose default drops from 1,000 to **100**; `C` at most **100,000** characters; all string-building calls of one statement together at most 1,000 in `k`; 50 calls, as now.

### (c) Aggregates that collect values

| Option | Verdict |
|---|---|
| Allow only input bounded by construction | real tables are never bounded; a per-group cap cannot be written without rewriting the query. Not for PostgreSQL |
| `EXPLAIN` row or cost gate before running | the numbers are estimates, value sizes more so. It lowers the risk and does not close it. Not now |
| Leave it to the database's memory limit | one user or model reply can still drop every session. Rejected |
| `QUERY_GOVERNOR_COST_LIMIT` (SQL Server) | the vendor page says `public` membership is enough to set it. It limits estimated cost, not memory. Not needed for this finding |
| **Chosen: PostgreSQL refuses them; SQL Server keeps `STRING_AGG` with a forced input type** | closed by construction on both |

SQL Server: the printer always writes `STRING_AGG(CAST(x AS nvarchar(4000)), sep)`. By the vendor's return-type table, the result of a non-`max` input is `nvarchar(4000)` or `varchar(8000)`, so one group cannot pass 8,000 bytes. **Amended (measured, A1):** past 8,000 bytes in one group the server raises error 9829, it does not cut. One value over 4,000 characters is cut by the cast, without an error.

Cost: a PostgreSQL question such as "product names per order as one list" is now refused; one row per name still works. No sample question uses the removed functions; two corpus must-allow statements do and change.

**Residual, stays open:**
- Sizes are relative to what is stored. PostgreSQL itself caps one value at about 1 GB, and one query can hold several large values or rows.
- Sorts, hashes and cross joins use `work_mem` per plan step and temporary files until the statement timeout.

The user is told in `README.md`, section "Before you connect a real database" (new), with a one-line pointer on the Connection screen. That section holds the review's database-side list: copy or replica with its own memory limit, `temp_file_limit`, `work_mem`, `statement_timeout`, `CONNECTION LIMIT`, Resource Governor, tempdb size.

## H1: `x.name` read as `name(x)`

### Where the guard's truth comes from

| Option | Verdict |
|---|---|
| Keep the knowledge document, validate on save | every writer (save, upload, merge) must validate |
| Read the live catalog for each question | always fresh, but the prompt and the guard can differ, and it is slow |
| **A stored catalog written only by schema read (chosen)** | one writer, one truth, cheap |

New table `catalog(workspace_id, doc_json, read_at)`. Only introspection writes it; saving a connection deletes it. `allowed()` = catalog, minus what the knowledge document marks excluded or does not list. The document can only narrow.

### The three ways, fixed in the guard

- (a) After `NATURAL` or `USING`, a `*` gives no certain positions: the column list is marked incomplete, so a renaming list contributes only its own names.
- (b) `"x".*` is matched with the database's name rule, exact on PostgreSQL.
- (c) Closed by the stored catalog.

### A second wall in the database, independent of the guard

`search_path` is `public` while the statement runs, so the call form reaches `pg_catalog` and `public` only. **Amended:** the schema read, the account check and the column check use `pg_catalog` alone. The account check now refuses an account that can execute a function in `public` that accepts one argument and could take a row: composite, domain over composite, `record`, `"any"` or a polymorphic type, counting argument defaults. The message names the functions and says to revoke `EXECUTE`, also from `PUBLIC`.

Not chosen: an empty `search_path`. It would close the same door, but extension operators (for example `citext`) would no longer be found, and comparisons could change meaning without an error. Built-in functions remain callable on a row; they see only that row's values.

### When the database changed, and when checks run

Before **every** run (`/ask` and `/run`), on the query's own connection:
1. the full account check (M1);
2. the column list of each table the statement reads, compared with the catalog (**Amended:** names and types, A3). Any difference fails the run: "The database changed since its schema was read. Read the schema again."

`SafeSql` carries the tables and expected columns, so no caller can skip this. No cache: rights and schema can change at any time. **Amended:** measured on the `shop` samples (three tables, median of 10, one run before and after the checks: PostgreSQL 33 and 28 ms, SQL Server 8 and 10 ms). A large database is **UNVERIFIED**.

**M1 also:** `pg_read_all_data` and `db_datareader` are not refused. They give no write right and are common ways to make a read-only login. Narrow grants stay a database-side condition. **Amended (A, A2):** an operator or a user-made cast is a third way to a function. The account check refuses one whose function is `SECURITY DEFINER`. An operator with the caller's rights is allowed, and can itself call a definer function: a database-side matter.

## M3: what may be read

- **Saved:** on save and upload, tables and columns that are not in the catalog are dropped.
- **System schemas:** the guard refuses `pg_*`, `information_schema` and `sys` as a schema, whatever the list holds. This replaces the reference behaviour that one test keeps today.
- **Excluded columns:**

| Option | Verdict |
|---|---|
| Refuse `*`, `x.*`, whole rows, `USING`, `NATURAL` | many forms to find, and unqualified names still need scope rules on SQL Server |
| Expand every star | the same forms, more code |
| **Cut the column out of the table (chosen)** | the server never sees the name |

A table with hidden columns is printed as `(SELECT <visible columns> FROM schema.table) AS alias`. So `*`, `x.*`, whole rows, `USING`, `NATURAL` and renaming lists only see visible columns, and an excluded name gets "unknown column". Two limits: a three-part reference (`schema.table.column`) to such a table is refused with "use an alias"; on PostgreSQL, grouping such a table by its primary key alone no longer covers its other columns.

**Amended (built):** the guard also refuses a written name of a hidden column itself, so the server is never asked for it. Also refused: `schema.table.*`, and a table with no visible column. Two tables of one name from two schemas, without aliases, where one is cut, give a server error.

- **Views:** the app does not trace what a view reads. The review screen says, exactly:

> "Do not use" keeps a table or column out of questions in this workspace. It does not cover database views that read it, and it does not change what the database account can read. To protect data, do not grant it to that account.

**Amended 2027-01-01 (form on the screen):** the sentences above stand word for word behind the "!" beside the "Do not use" tick. Under the tick one short line is always in sight: "Keeps it out of questions here. It does not protect the data."

Residual: views; a column renamed in the database comes back without its mark after the next schema read; free text (descriptions, glossary) that mentions the column still reaches the model.

## M4: bytes per row

Server-side cut, so a large cell does not travel to the app:
- PostgreSQL: after prepare, if a column has a variable-length type (not `numeric`, not `char(n)`), the SQL is wrapped (**Amended:** not `inet` or `cidr` either; see Amendments) as `SELECT pg_catalog.left(r.c1::text, 2001) AS "name", ... FROM (<printed SQL>) AS r(c1, ...)`. The wrapper is made by the guard crate from a `SafeSql`, fixed words and the column names, quoted. `bytea` uses `substring` of 65 bytes.
- SQL Server: `SET TEXTSIZE 8192` in the run's session. The vendor page says `public` may set it and lists the `max` types and `text`, `ntext`, `image`; **Amended:** `xml` is not cut, so since A5 an `xml` result column is refused (section 13); CLR types are **UNVERIFIED**.
- App: a result stops at **16 MB** of cell text and is marked cut.

Open: the database still builds the row. That PostgreSQL keeps the inner order through the wrapper is expected, not promised by its manual: the plan tests it.

## N1: who changes the AI settings

| Option | Verdict |
|---|---|
| Role column, admin screen | later work (PLAN 10.7) |
| Admin email in `.env` | one more thing to set up |
| **The first account is the owner (chosen)** | no schema change, no setup |

Only the owner (lowest user id) may change options, select, download or stop a model; others get 403 `FORBIDDEN`. Everyone may read status and ask. **Amended (built):** `GET /ai/options` also returns `canChange`; `POST /ai/load` stays open to every account. The engine port leaves the API and the screen and comes from `.env` `EnginePort` (default 11434). Later: roles, more than one admin, handing ownership on. Open: a local program that takes that port first still receives the prompts.

## M2: limits

| Limit | Value | Set in |
|---|---|---|
| Questions or runs per user | 1 (`/run` takes the claim `/ask` takes), 409 `BUSY` | code |
| Database runs in the whole app | 4, then 409 `BUSY` | code |
| Uploads in flight, whole app | 1, claimed before the body is read; parsing on a blocking thread; 409 `BUSY` | code |
| Failed sign-ins per email | 5 in 15 minutes, then 429 `TOO_MANY` for 15 minutes; at most 1,000 emails tracked, in memory | code |
| Registration | the first account always; more only with `AllowRegistration=true` | `.env`, default closed |
| Rows, time | 500 and 30 s by default, as now | workspace settings |
| Result size | 16 MB (M4) | code |

**Amended (built):** closed registration answers 403 `REGISTRATION_CLOSED`, and `GET /auth/registration` tells the screen. Sign-out ends the account's sessions in every browser. The four-run cap is taken when the database work starts, so a question can get 409 `BUSY` after the model has already answered.

**Amended (A5 and closing patches):** the upload and failed sign-in rows of this table have changed (section 14).

Open: anyone on this computer can lock an account out for 15 minutes; a restart clears the counts.

## Low items

| Item | Decision |
|---|---|
| N2 share values switch | this round: off leaves values out of the prompt |
| N3 sign-out does not revoke | this round: a per-user session number, checked on each request |
| N4 cookie shared by ports on 127.0.0.1 | later: cookies cannot be tied to a port; noted in README |
| N5 connection to any host and port | later: accepted while the app listens on 127.0.0.1 only |
| Data file mode | this round: folder 0700, `app.db` 0600 (Unix) |
| CI gate | later: deployment, after this round |

## Consequences

- C1: large values built by multiplication or from many PostgreSQL rows are refused. Large stored values and heavy queries stay a database-side matter.
- H1: two separate checks must both fail for a user function to be called.
- Fewer PostgreSQL queries are accepted; each refusal fails closed.
- Each run makes extra catalog queries.
- Existing workspaces must read the schema again. `API.md`, the engine port field, the harness and some tests change.
- Nothing new to download.
- This closes nothing until built and re-checked by the reviewer. **Amended:** built and re-checked. The review is not closed for PostgreSQL (H-4 is a database-side condition) and the closing patches are not re-checked.

## Amendments after the re-checks

Re-checks: A, A2, A3 (3196). All three failed. Later: the combined re-check 3204 and the narrow re-check of A5 3216. Fix passes: A1 (`2af6951`, `d197166`), A2 (`ecad28b`, `b6e43db`), A3 (`6ed5fd8`, `27908f3`), A4 (`9e85657`, `35eef57` to `e6d911c`), A5 (`56523f6`, `696b0dd`, `d07a56b`, `3269966`, `6f57094`), closing patches (`7e7450c`, `27ed8ec`, `718c55d`, `5312ee9`, `3d8aba6`, `dd88aae`). Each refusal and each changed printed form is listed in [PROOF.md](../../crates/dbsc-guard/PROOF.md). Sections 1 to 8 describe the rules up to A4; where A5 or the closing patches changed one, sections 9 to 14 hold the rule now.

**Lesson.**
- Counting sizes rule by rule did not close the class in the first re-checks: each one found another way to make a value the guard had not counted. What closed those ways was making the printer write bounded types and letting the server refuse what does not fit.
- A5 counts every value of the written statement. The last re-check found no other place in `value` or `expr` where a size is taken as nothing for the statement as written (row counts, M-2, were still open).
- What the server does to the statement afterwards cannot be counted from outside. PostgreSQL rewrites it and can compute one expression many times (H-4). The closing patches stop the three forms shown; nothing shows there is no other. So the limit on harm is the database setup, not the guard.

### 1. Whole rows and column names (re-check A: C1, H1)
- **Now:** on PostgreSQL a name written alone that names a table, sub-query, WITH query or VALUES in view is refused in every position, also when a column has that name. A qualified star is matched part by part.
- **Why:** a whole row turned into text multiplied its size and was counted as one value. An alias with a point (`"public.cust_mst"`) gave the guard the wrong columns.
- **Also refused:** `SELECT status FROM status` (write `status.status`); `x.y.*` where no table `x.y` is used without an alias; ORDER BY after a bracketed query with its own LIMIT, OFFSET or ORDER BY.

### 2. Arrays, JSON and `||` (A2: C-1)
- **Now:** PostgreSQL prints both sides of `||` as `CAST(... AS text)`. `||` on an array, `json` or `jsonb` column is refused.
- **Why:** `array || text` appends an element, and each level escaped it again while the guard added 1.
- **Shown differently:** `bytea`, bit strings and `tsvector` come back joined as text; `1 || 2` answers `12`.
- **Open:** an array or JSON value that comes through a sub-query, WITH, CASE or a function is joined as text (another meaning; no growth was found).

### 3. Numbers (A: N2-A; A2: C-2)
- **Now:** `power`, `exp`, `^`: written exponent from -12 to 12. `round`, `trunc` places: written, -100 to 100. Products, quotients and variances add up the stored numbers' digits, at most 100 along a chain of queries. A `numeric` cast without a size keeps none only when the operand is provably a number; otherwise it is printed `numeric(38,10)`. Precision at most 38. `to_number` needs a written format of 100 characters at most.
- **Why:** a few characters (`reverse('000001e1')`) read as a number of 100,001 digits, and it composed.
- **Shown differently:** such a number shows ten decimals (`1.5000000000`), is rounded to ten, and fails from 10^28.
- **Open:** a stored `numeric` has the size the database holds (up to about 147,000 characters).

### 4. Written texts (A3: C-3)
- **Now:** on PostgreSQL the server never chooses the type of a written text. Every string literal is printed inside a cast, or as a typed literal, of one of a fixed list: text, boolean, int, bigint, numeric(38,10), date, time, timestamp, timestamptz, interval, uuid. The type comes from what the text stands against; unknown means text. A test (`literals_are_typed`) checks the printed tokens.
- **Why:** `'[1e100000]'` beside a `jsonb`, number array, range or composite column became a huge value on the server. Counting `e` notation in a literal could not close it.
- **Refused:** a written text beside an array, JSON, range or multirange value. Beside an enum, domain or composite: only `=`, `<>` and IN, through `CAST(column AS text)`, and not when the text starts with a digit, sign or point. A `citext` value compared with a written text. A signed text, and a text in arithmetic with a bare NULL.
- **Now a server error, with a hint to write a typed literal:** a written value beside a type the guard does not know (`real`, `double precision`, `inet`, `bytea`, a sub-query value, an unlisted function), and `o_dt + '1 day'`.
- **Shown differently:** `coalesce(price, '0')` shows ten decimals; a text mixed with `varchar` comes back as `text`; `char_column = 'x'` compares as text, so trailing spaces in the literal count and the index is not used (not measured).
- **Open:** implicit casts from `text` that the database owner made; PostgreSQL 15 and older (UNVERIFIED).

### 5. Totals (A2: H-1; A3: H-3, M-2)
- **Then (changed by A5, section 9):** the sizes of every column, written value and call of one query level are added up (SELECT, WHERE, HAVING, ON, ORDER BY, GROUP BY, window keys, VALUES, arguments): at most 1,000 times a stored value and 100,000 written characters. Written text of one row times the series rows: at most 10,000,000 characters.
- **Why:** "largest item" let 1,600 copies of one big value into a row; copies in a filter used memory too.
- **Refused:** also `SELECT *` over more than 1,000 columns.
- **Open:** real table rows times width, sorts, cross joins, hashes, `UNION ALL` doubling: database-side limits. Copies made by nested calls of one literal are bounded only by depth.

### 6. Hidden columns behind a star (A3: H-2)
- **Now:** closed by the M3 design (step 3): the table is a sub-query of its visible columns, so the guard and the server see the same `*`.
- **Why:** the guard held a shorter column list than the server and took an outer number column for the inner name.

### 7. Smaller items (A: N-W1; A2: M-1, L-1, L-2)
- Percentile fraction: written number only (a stored array returned many copies). PostgreSQL ORDER BY on VALUES and the name `*VALUES*`: refused.
- Operators and casts: only a `SECURITY DEFINER` function refuses the account. Refusing all would shut out databases with common extensions (decision, accepted by the reviewer). **L-2 stays open:** an invoker operator that calls a definer function.
- The read-only transaction (PostgreSQL) and the rollback (SQL Server) are tested below the account check.

### 8. As built, different from the design (no re-check finding)
- SQL Server `REPLACE` counts each match as one character (`'ss'` finds `'ß'`).
- Saving knowledge or uploading without a catalog: 422 `NO_SCHEMA`. The row-function and definer refusals use `ACCOUNT_CAN_WRITE`.
- `MaxTextGrowth` default 100, as designed.
- Large cells, PostgreSQL: `inet` and `cidr` are not wrapped. A `bpchar` column without a length is wrapped and loses its trailing spaces. A computed `char` value is not cut.
- Large cells, SQL Server: `TEXTSIZE` counts bytes, so `nvarchar(max)` is cut at 4,096 characters and `xml` is not cut. A cut inside an emoji makes the driver reject the answer; the run fails with a message that says so.

### 9. Totals and types (re-check 3204: H-3, M-2, L-5; fix pass A5)
| Finding | Rule now | Why | Refused or different | Cost |
|---|---|---|---|---|
| H-3 | Every value is held at full size where it is made or used, and the sum is capped over the **whole statement**: 1,000 times a stored value, 100,000 written characters. Includes nested, joined and `replace` calls, `\|\|` and arithmetic results, casts, each use of a sub-query's value, both sides of a set operation | a text made by one call and wrapped by others, or copied by scalar sub-queries, was not counted | statements over the sum | written text passed through one call may be about half as long as before; a long `\|\|` chain counts at every step |
| M-2 | Written texts **and numbers** of one row of every level, times the rows of the series: at most 10,000,000 characters | written numbers were not counted as row width | `power` and `exp` are refused over about 9,000 series rows | such statements are refused |
| L-5 | A column fed by two types (also two number types) has no type, so a written text beside it stays text | the first known type was used and could change the rows | server error where the types differ | the user or model must write a typed value |

### 10. Planner expansion (re-check 3216: H-4; closing patches, not re-checked)
| Rule now | Why | Refused or different | Cost |
|---|---|---|---|
| PostgreSQL: a sub-query in FROM (also LATERAL) with a computed output column, not ending in LIMIT or OFFSET, is printed with `OFFSET 0 ROWS`; such a WITH query is printed `AS MATERIALIZED` (the reviewer's fix advice) | the server flattened it and wrote the inner expression again at every use | same rows, other plan | the server does not push an outer filter into those parts: a large query can be slower (not measured) |
| Both databases: an IN list or BETWEEN, also with NOT, inside the tested value of an IN list or BETWEEN is refused; `x IN (sub-query)` is not a list and stays | PostgreSQL writes the tested value twice for BETWEEN, and for a list once per item that holds a column | such nesting | compute the inner test another way |
| Copied operands are counted: the tested value of IN and BETWEEN, and the operand of SQL Server `coalesce`, `NULLIF`, `CHOOSE` and simple CASE when it is not a column or a written value | the server or the printed CASE repeats it | some long statements reach the totals sooner | fewer accepted statements |

"Computed" means anything but a plain column or a star; a set operation, VALUES, a select without FROM and a FROM with NATURAL or USING count as computed. No fence on SQL Server, nor on the sub-query the guard writes for hidden columns. What a server copies is **UNVERIFIED** beyond the reviewer's measurements and the parser reading noted in PROOF.md. The planner may copy expressions in other ways (for example a filter moved into a `UNION ALL`); not checked.

The second row (refusal of nested IN and BETWEEN) is replaced by section 15 once it is built.

### 11. Rows that do not come from a series (re-check 3216: M-2, other forms; closing patch)
- **Now:** when rows come from a table, VALUES, a set operation or a join, the written characters of one row are capped at 10,000.
- **Why:** only series rows were multiplied, so a long written value was repeated for every row of a sort.
- **Cost:** long written values beside many rows are refused.
- **Open:** values without a counted size (many casts of `now()`) are not capped. `temp_file_limit` carries this.

### 12. Written text types (re-check 3216: L-5, other forms; closing patch)
- **Now:** every column position keeps its type slot, also an unnamed column; an unknown tested value gives the written texts no type.
- **Why:** positions shifted after an unnamed column, and another branch's type was taken: silent wrong rows.
- **Cost:** more statements end in a server error that asks for a typed value.
- **Open:** other forms are not ruled out.

### 13. `xml` results (re-check 3204: L-6; A5, re-checked: closed)
- **Now:** SQL Server: a result column of type `xml` is refused, with a hint to cast to a sized `nvarchar`, such as `CAST(col AS nvarchar(1000))`.
- **Why:** `TEXTSIZE` does not cut `xml`, so the whole value travelled to the app.
- **Cost:** `SELECT *` over such a table fails; the cast fails for a longer value. The database still reads the value.

### 14. Sign-in and uploads (L-3, L-4 in A5; L-7, L-8 in a closing patch)
- **Sign-in:** A5 stopped dropping failed emails when the table filled (L-3 closed). That let made-up emails fill it (L-7). Now only emails that have an account are counted: at most 1,000, none with a failed try in the last 15 minutes is dropped. **Cost:** the 429 after five tries shows that the account exists (accepted by the coordinator on the reviewer's advice). **Changed since** (`c7ecc88`, finding A-2 of the admin review): unknown emails are now counted too, in a bounded table of their own that forgets the oldest, and cost one password check; PLAN.md 12.7 says what can still be learned.
- **Uploads:** a body has 60 seconds (408), one upload per user, 4 in the app (L-4 closed). Now one of the 4 is kept for the first account (L-8). **Open:** three other accounts with stalled uploads still block the rest for that time.

### Final verdict and the end of the re-check loop
Last re-check: on the code at `6f57094`.

| Database | Critical | High | Medium | Low | Verdict |
|---|---|---|---|---|---|
| PostgreSQL | 0 | 1 (H-4) | 1 (M-2) | 4 (L-2, L-5, L-7, L-8) | **FAIL**: never the live primary; only a separate, throw-away copy |
| SQL Server | 0 | 0 found | 0 found | 2 (L-7, L-8) | **pass** for a copy or a replica only, never the live primary |

The conditions are in [README, "Before you connect a real database"](../../README.md#before-you-connect-a-real-database).

**Decision (the coordinator, announced to the owner before the re-check): the re-check loop stops here.** The reviewer: "The resource class cannot be reduced usefully by more size rules in the guard. The guard reads the statement as written; the server decides how often each part is computed. The three forms of H-4 can be closed (see its fix advice), but no rule set of this kind proves the next one absent. The database side has to carry it."

**Not re-checked by the reviewer:**
- The closing patches (sections 10, 11, 12 and 14, L-7 and L-8 part) and the README text written after the re-check. So the table above is the state before them.
- Not measured by anyone: how SQL Server takes many levels of sub-queries and many copies; whether `statement_timeout` stops PostgreSQL while it plans; H-4 with `vm.overcommit_memory=2`; PostgreSQL 15 and older, or 17.

### Conditions on the database
The list is in `README.md`, "Before you connect a real database" (six conditions for PostgreSQL, a separate list for SQL Server). PostgreSQL 16 or newer is advised; the app does not check the version.

## Amendment of 2026-12-31: the findings of re-check 3298

**Status: built** (2026-12-31: `5e22434`, `eef454a`, `cfa386f`; the prompt line `ed50929` removed is back, `7cdb7ea`). No reviewer has confirmed it yet. Input: re-check of the closing patches 3298 (verdict: hold with conditions). Build tasks: PLAN.md 11.9.

**Answer first:** the guard measures how big a statement gets after the server has copied its parts, with one number on the printed tree. A run keeps its place until its statement has ended. The PostgreSQL condition stays.

### 15. One count for copied parts (R-1, R-3, R-9)

| Option | For | Against |
|---|---|---|
| Reviewer's shape rule: with more than one item that is not written, the tested value must be a column or a written value | small | a rule for one construct; BETWEEN, SQL Server CASE forms and EXISTS need their own; refuses `lower(x) IN (a, b)` |
| Printer writes `x IN (...)` as `x = ANY (ARRAY[...])`, so the server holds `x` once | the printer enforces it | BETWEEN still copies, so a count is still needed; the server picks one type for the whole array, which can change rows (the L-5 kind); not checkable without a server |
| **Weigh the whole printed tree with its copy factors (chosen)** | one number, one place, covers every construct in the table; no value is free | it is a count: a copy the table does not name is not seen |

**The rule.**
- `weight(node) = 1 + sum over its children of factor x weight(child)`.
- **Every node costs at least 1:** column, written value, `TRUE`, `NULL`, operator, cast, call, CASE, sub-query. So a value with no counted size is never free.
- A star costs 1 plus the largest star width of the statement (the rules already know the widths).
- A sub-query costs all of its parts. So factors multiply through nesting and through sub-queries without any extra rule.
- A WITH query costs its own weight once where it is written, and its full weight again at every place that reads it.
- The factor is 1 unless the table says more.

| Construct | What is copied | Factor | Database |
|---|---|---|---|
| IN list, also NOT IN | the tested value | items that are not written values, plus 1 if there are written ones. **Replaced by the number of items, see the amendment below** | PostgreSQL |
| IN list, also NOT IN | the tested value | number of items (how the server holds it is not known) | SQL Server |
| BETWEEN, also NOT BETWEEN | the tested value | 2 | both |
| EXISTS, also NOT EXISTS | the whole sub-query | 2, wherever it stands (section 16) | both |
| a SELECT without GROUP BY and window that calls `min` or `max` | its WHERE | 1 + number of those calls (the planner may build one sub-plan per call; from knowledge, UNVERIFIED) | PostgreSQL |
| `coalesce` | every argument but the last | 2 | SQL Server |
| `NULLIF` | the first argument | 2 | SQL Server |
| `CHOOSE` | the index | number of values | SQL Server |
| `CASE x WHEN` | `x` | number of branches | SQL Server |

`IN`, `ANY` and `ALL` over a sub-query with UNION, EXCEPT or INTERSECT: **the printer writes `OFFSET 0 ROWS` at its end** on PostgreSQL (the fence of section 10), so the server does not rewrite the join test once per branch. That is enforced, not counted.

**Limit:** 20,000 (`MAX_EXPANDED_NODES`, a constant, not a setting). A statement without copies is far below it (at most 4,000 tokens by default). The reviewer's inputs weigh about 890,000 (990 columns x 900 `TRUE`) and more than 600,000 (800 x 800 in 9 EXISTS), so both are refused.

**Refusal text (fixable, so the model can try again):**

> "The database would write parts of this query again and again, more than 20,000 parts in all. Put a plain column before IN or BETWEEN, use a shorter list, or nest fewer EXISTS."

**Replaces** the refusal of section 10 row 2: an IN list or BETWEEN inside the tested value of another is now weighed, not refused. Accepted again: a `sum(CASE WHEN x IN (...) ...) BETWEEN` in HAVING, a count from a sub-query with BETWEEN inside another BETWEEN, a `CASE ... BETWEEN ...` value tested with `IN`. BETWEEN over BETWEEN stays bounded: each level doubles, and the limit ends it. The text size counts (sections 9 and 10) do not change.

**Built so that half of it cannot be left out:** one new module, `dbsc-guard/src/weight.rs`, one pure pass over the tree **after** the rules, so over exactly what is printed, casts and fences included. Every `match` there names every variant and every struct field (no `_` arm, no `..`), so a new form does not compile until it has a weight. All factors stand in one function.

**What enforces what (the lesson):**

| | |
|---|---|
| The printer enforces | the fences: computed sub-queries, computed WITH queries (section 10), set operations under IN, ANY, ALL (new) |
| The server enforces | nothing on planning memory. No setting the app uses bounds it |
| Only counted | the copy factors above |

**The class stays open.** The factors come from a reading of the parser and from knowledge of the planner, not from a measurement. A copy the table does not name is not seen. The weight counts nodes, not bytes. Not weighed: what SQL Server copies when it reads a computed column of a sub-query, and view bodies. So the protection stays the database: a separate throw-away copy with a hard memory limit. **The PostgreSQL condition does not change.**

**The prompt line stays (decided 2026-12-31 by measurement).** The guard now accepts IN inside IN, so `ed50929` removed the model's line "Never put IN or BETWEEN inside the value that IN or BETWEEN tests." With both small models the right answers fell from 20 to 17 of 68 and 15 outcomes changed; B2 then measured 17, equal in 68 of 68, so the drop comes from the line. No answer was refused by weight: the model wrote other SQL. So the guard weight alone does not replace the line for these small models: the guard decides what may run, the line changes what the model writes. `7cdb7ea` puts it back. Measured after that ([report](../analysis/measure-after-revert-and-k1.md)): 20 of 68 again, 68 of 68 answers with the same outcome and SQL as run `050832`, none refused by weight. [Report](../analysis/guard-fixes-b1-b2-measure.md).

**Amendment (the reading of K-1, High).** The reading found that the rule "all written values of a PostgreSQL IN list are one copy of the tested value" is not always what the server does. When the values are of another type category than the tested value, the tested value is copied once per item. This is from the reviewer's knowledge of PostgreSQL: the server effect is **UNVERIFIED**, not tested on any server here.

- **Decision:** a PostgreSQL IN list is weighed by its number of items, the same rule as SQL Server. The factor no longer depends on what the items are. The text size counts do not change.
- **Cost:** a long tested expression with a long list is refused earlier. A list over a plain column weighs about twice its length (three times for bare texts), so normal answers are not touched.
- **Build:** app builder, commit `c8cde93`.
- **To be proven by:** guard tests, the model-free reference check, and one model measurement that must equal run `050832`. (The last two are done at `7688c7d`: only the four recursive reference queries are refused, none by weight.)
- **Server check:** on PostgreSQL 16.16, in a throw-away container, an IN list with values of another type category writes the tested expression once per item, joined by OR; with one category it is one `= ANY` test. The server effect is **confirmed** as a query shape. No memory or time was measured. The "UNVERIFIED" above is history.

### 16. EXISTS planned twice (R-2)

| Option | Verdict |
|---|---|
| **EXISTS weighs twice, in every place (chosen)** | the multiplier is now inside the one limit: 9 levels are 512 times, so the innermost query must be small |
| Refuse EXISTS under OR below a depth | needs the guard to judge where the planner can make a join; a second rule that is easy to get half right |
| Printer fences each EXISTS that is not a plain AND term, so the server builds no second plan | would be enforced, but rests on planner code not read here, and ordinary `OR EXISTS` would then run once per row |

The reviewer's 3 level form and a small 9 level form stay accepted. Cost: a deep EXISTS chain with large bodies is refused.

### 17. The other findings

| Finding | Decision |
|---|---|
| R-4, a fence can cause divide by zero | **Accept.** Without the fence H-4 opens again, and the statement fails with an error, never with wrong rows. One README line (PLAN 11.9, task B2): "On PostgreSQL a filter written outside a sub-query or WITH query that computes values does not apply inside it, so a division by zero or a failed cast there ends the query with an error: write the filter inside." |
| R-5, a text beside `now()` in an IN list read as a date | **Fix now** (silent wrong rows): in an IN list, if the values that are not texts have two known types, or one of unknown type, the texts get no type and stay text. BETWEEN does not change |
| R-6, wide join keys and grouping sets | **Accept**: temporary disk, held by `temp_file_limit` (section 19) |
| R-7, `LIMIT NULL` and `OFFSET NULL` switch the fence off | Note. The one line change (NULL is no bound) goes into task B2, so nothing rests on the planner detail |
| R-8, a cancelled request frees the run place | **Fix now** (section 18) |
| R-9, SQL Server nested operands were free | Note: closed by section 15, every node costs 1 and `coalesce` multiplies |

### 18. Cancel, and the SQL Server time limit (R-8)

| Option | Verdict |
|---|---|
| Keep the place until the statement ends, send no cancel | the limit is true, but Stop no longer stops the database |
| Send a cancel, free the place at once | the place is free while the server may still work |
| **Both (chosen)** | Stop stops the statement, and the limit counts statements |

- `dbsc-db` runs each statement in **its own task**. The task owns the connection and the run place. A dropped request cannot drop the statement's timers. It only sends the task a stop signal (the dropped sender of a one-shot channel).
- The place is freed when the server has answered that the statement ended, or when its time limit has passed.
- **PostgreSQL:** the run reads its `pg_backend_pid()` first. On stop, a second connection calls `pg_cancel_backend(pid)`, at most 3 times, 2 seconds apart, while the first connection is read until it ends. If the cancel cannot be sent (for example `CONNECTION LIMIT` is reached), `statement_timeout` ends the statement and the place waits for it.
- **SQL Server:** on stop, the attention signal (`cancel_query`), then rollback, within 5 seconds, as the timeout path does now. If the server does not confirm, the connection is dropped and the place is held until the time limit of the run.
- **SQL Server statement bound: the app's own timer** (the workspace limit, at most 300 seconds) with attention, now in a task that a request cannot drop. I know of no per-connection server setting for run time (from knowledge, UNVERIFIED). `QUERY_GOVERNOR_COST_LIMIT` limits an estimate, not time, and would refuse good queries: not used. If the app process dies, only the server's own notice of the closed connection ends the statement.
- Cost: with 4 statements that the server will not stop, the app answers `BUSY` for up to 300 seconds. A row limit cut on PostgreSQL still just closes the socket.

**As built (`cfa386f`): on SQL Server the cancel can be sent twice.** `end` calls `cancel_query`, and **only if that call returns an error** calls it once more. Why, from the code and the driver (tiberius 0.13.0): each call writes a new attention packet and then reads until the server's acknowledgement, but it stops at the end of the first message. For a statement the server has not answered yet, the acknowledgement is in the next message, so the first call fails; the second call reads it (the code comment: seen on the sample server). What the server does with the second packet is UNVERIFIED; the rollback after it is allowed to fail and the connection is closed. If both calls fail, the end is not confirmed. At the app's own timeout the time limit has already passed, so the place is then freed after at most the 5 seconds of ending.

**UNVERIFIED without a live server, and the check that settles it** (throw-away database, statement sent past the guard, time limit 60 seconds): PostgreSQL `SELECT count(*) FROM generate_series(1,100000) a, generate_series(1,100000) b`; SQL Server `SELECT count_big(*) FROM GENERATE_SERIES(1,100000) a CROSS JOIN GENERATE_SERIES(1,100000) b`. Drop the run after 2 seconds. Within 5 seconds `pg_stat_activity` (that user, `state = 'active'`) and `sys.dm_exec_requests` (that login) show no such statement, and only then is the place free. Not settled by this: whether a PostgreSQL statement stops while it is still planning, and SQL Server while it compiles. Re-check A of that task also had two failing tests in `live.rs` (a statement still listed right after a timeout, cause UNVERIFIED): task B3 runs those two alone and says why.

**Proof on both servers (2026-12-31, the integration run at `3d2326d` with both sample servers up):** `live` 52 passed (it holds `r3298_r8_a_dropped_run_is_stopped_and_frees_its_place`, with a short statement), `walls` 7, `server_truth` 13, no `SKIPPED` line. The long statement of the check above was not run at that time.

**PostgreSQL: CONFIRMED on a live server** ([report](../analysis/cancel-proof-throwaway.md), 2026-12-31). The test `crates/dbsc-db/tests/throwaway_cancel.rs` (`69ddb46`: three ignored tests that refuse the sample servers) was run once on a throw-away PostgreSQL 16.16 container; 3 passed.

| Case | Result |
|---|---|
| The call is dropped | the statement was gone 101 ms after the drop, the run place free |
| A 3 s time limit | the error came at 3008 ms and the statement was gone |
| No connection free for a cancel | the statement kept running with its run place held and ended about 7 s after the drop, at the server's own time limit (8 s in this test) |

So in the third case a dropped call does not stop the statement at once. The test uses its own long statement (a count over `generate_series(1, 2000000000)`), not the one written above. **SQL Server was not tested this way: still UNVERIFIED**, and "a copy or a replica only" stays. The planning and compiling points above are still not settled.

**Added by task B4 (`d97b9dc`, read in the code):**

- **The user stays busy as long as the statement (K-5).** `ask.rs` keeps the set of users whose statement has not ended; the entry travels with the run place and ends with the statement's task. It is looked at when the next statement is about to be sent, so a new question of that user still uses a model turn and is then answered `BUSY`.
- **SQL Server, stop not confirmed (K-6).** The place is held until the later of the time limit and now, **plus 30 seconds** (chosen, not measured). This replaces the two sentences above that free it at the time limit.
- **Log (K-7).** A cancel that could not be sent (PostgreSQL) or an end that was not confirmed (SQL Server) writes a warning with no database text. At start, `running` audit lines older than 10 minutes end as `error`.

### 19. Values with no counted size over many rows (M-2 remainder)

**Decision: do not count them. Keep `temp_file_limit` and `work_mem` as database conditions.** The disk used is row width times rows, and the guard does not know how many rows a table has. A per row cap would refuse more statements and still bound nothing. Here the server does enforce a bound: `temp_file_limit` (README condition 3). Section 15 caps the number of values in a statement as a side effect. Cost: without that role setting, a heavy query can fill the disk until `statement_timeout`.

## Open questions for the owner

**Q1. Lists of values on PostgreSQL (`string_agg`, `array_agg`).**
1. **(recommended)** Keep refused. No work; closes this part of C1. Reversible any time.
2. Later, allow behind an `EXPLAIN` row gate: a few days of design and tests; estimates can be wrong, so some memory risk returns.
3. Allow now and rely on the database's memory limit: no work; C1 stays open and the review verdict does not change.

**State (2026-12-30):** option 1 is applied (refused). The owner has not answered.

## Sources

[STRING_AGG](https://learn.microsoft.com/en-us/sql/t-sql/functions/string-agg-transact-sql), [SET QUERY_GOVERNOR_COST_LIMIT](https://learn.microsoft.com/en-us/sql/t-sql/statements/set-query-governor-cost-limit-transact-sql), [SET TEXTSIZE](https://learn.microsoft.com/en-us/sql/t-sql/statements/set-textsize-transact-sql), [PostgreSQL composite types, functional notation](https://www.postgresql.org/docs/current/rowtypes.html). The manual page covers composite arguments only; that `record` and polymorphic ones work comes from the review's runs.
