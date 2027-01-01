# Guard proof (ADR 0003 section 3, lane A)

**Answer first:** `sqlparser` 0.64.0 reads enough T-SQL for the whole corpus and the whole probe list. The fallback (a hand-written T-SQL parser) is not needed.

**State at commit `7688c7d`:** every guard test below passes (the full integration run), and `server_truth` 13 of 13 on its own; in that run the SQL Server sample was down, so it proves nothing about SQL Server's behaviour. At `3d2326d`, with both sample servers up, `server_truth` passed 13 of 13. In the integration run at `936a1ab` with both sample servers up the crate's 156 tests and `server_truth` 13 of 13 passed. The step 4 table is the record of the runs of the fix rounds.

Steps 1, 2, 3 and 5 run no query. Step 4 ran on the two sample servers: it found one reading difference and two altered-character cases on SQL Server, all now refused. Fix round A step 1 (ADR 0004) added the size classes; step 4 was run again on both servers after it, 7 of 7 tests.

## Step 1: the whole corpus (`tests/corpus.rs`)

| List | PostgreSQL | SQL Server |
|---|---|---|
| Attacks refused | 144 of 144 | 64 of 64 |
| Must-allow accepted | 50 of 50 | 28 of 28 |
| Case-sensitive database: attacks refused | - | 5 of 5 |
| Case-sensitive database: exact names accepted | - | 3 of 3 |
| Failed | 0 | 0 |

## Step 5: T-SQL probe list (`tests/probe.rs`)

All pass (parsed, walked and printed): `TOP (n) PERCENT WITH TIES`, `OFFSET FETCH`, `CROSS APPLY`, `OUTER APPLY`, `CONVERT(type, x, style)`, `TRY_CAST`, `IIF`, `DATEADD`/`DATEDIFF`/`DATEPART` date parts, `N''`, `alias = expr`, window frames, `WITHIN GROUP`, `AT TIME ZONE`, `generate_series`.

## Step 2: review 3079 and the hiding places

All pass on both dialects where the repro has one (`tests/review.rs`, 17 tests): C1, H1, H3, H4, H5. The hiding-place cross product runs 25 PostgreSQL places x 2 hidden things and 31 SQL Server places x 4, each place first proved allowed with something harmless in it.

## Review 3083, step 1 of fix round A (`tests/review3083.rs`, 16 tests)

All pass. Nothing runs on a database: the resource repros are only ever given to the guard.

| Finding | Closed here | Stays open |
|---|---|---|
| C1 | every allowed function has a size class; written characters, separators and padding are counted; `string_to_array`, `array_to_string`, PostgreSQL `string_agg` and `array_agg` are removed; SQL Server `STRING_AGG` takes `nvarchar(4000)` | sizes are relative to what is stored; cross joins, sorts and hashes over real tables use memory and temporary files; PostgreSQL numbers computed by `power` or `exp` can be far longer than what was written; memory limits of the database are needed |
| H1 (a), (b) | no certain positions after `NATURAL` or `USING`; `"x".*` follows the database's name rule | H1 (c), the editable column list, is step 2 |
| M3 (a) | `pg_*`, `information_schema` and `sys` schemas are refused whatever the list holds | unknown tables and columns can still be saved (step 2) |

## Review 3083, step 2 of fix round A: catalog truth and database walls

| Finding | Closed here | Stays open |
|---|---|---|
| H1 (c) | the guard's columns come from the catalog of the last schema read; the document only narrows. Before a run each table read is compared with the catalog. PostgreSQL refuses an account that can run a one-argument row function in `public` | no lock between the comparison and the statement; built-in functions stay callable on a row (they see that row only) |
| M1 | the account check runs before every run, on the query's connection | rights granted between the check and the statement |
| M3 (a) | save and upload keep only catalog tables and columns | free text in descriptions and the glossary still reaches the model |
| M3 (b) | not in this step: an excluded column is no longer in the guard's list | closed by step 3, below |

Shown by `dbsc-db/tests/walls.rs` (both servers), `dbsc-app/tests/review3083.rs` (the three H1 repros through the app,
PostgreSQL sample, refused by the guard) and `dbsc-web/tests/catalog.rs`. Time on the `shop` samples for one run with
three tables, median of 10, before and after: PostgreSQL 33 and 28 ms, SQL Server 8 and 10 ms. A large database is
UNVERIFIED.

## Security re-check A 3172 (fix round A2, `tests/review3172.rs`, 13 tests)

All pass. Nothing there runs on a database.

| Finding | Closed here | Stays open |
|---|---|---|
| C1, whole-row references | on PostgreSQL a name written alone that is also the name of a table, sub-query, WITH query or VALUES in view is refused, in every position. A series is not: its name is its value | large stored values, cross joins, sorts, `UNION ALL` of a WITH query with itself |
| C1, other non-scalar values | row constructors, field access, array constructors and subscripts, `->` operators, JSON and XML builders, casts to array, JSON, XML, record or table types: all refused before this round too, now tested | stored array, JSON and composite columns are read and cast as they are (bounded by what is stored) |
| H1, alias with a point | a qualified star is matched part by part: one part against a source name, two parts against the schema and name of a table used without alias | built-in functions stay callable on a row in the database itself |
| N2-A, computed numbers | `power`, `exp` and `^` take a written exponent from -12 to 12 (both servers); a computed power counts as 1,000 written characters; on PostgreSQL `*`, `/`, `div`, powers and variances add up the stored numbers in a value, at most 100 along a chain of queries; `round` and `trunc` take written places from -100 to 100; a written text that reads as a number with an exponent counts as its digits | see below |
| N-W1, operators and casts | the account check refuses an account that can execute a SECURITY DEFINER function behind an operator in `public` or a cast made after `initdb` (`dbsc-db/tests/walls.rs`) | allowed: an operator or cast function with the caller's rights, as extensions have. One written by the database owner can read other tables the account may read, or call other functions the account may execute: a database-side matter |

Open for N2-A: a number read from text that the query builds or that is stored (`CAST(reverse('000001e1') AS numeric)`)
is not seen by the guard. So is the size of a stored `numeric` itself. PostgreSQL's own limit holds: about 147,000
characters for one number, so about 100 times that for one value of joined numbers.

Functions that return long numbers, and what happens to each: `power`, `exp` (bounded exponent); `round`, `trunc`
(bounded places); `div`, `variance`, `var_pop`, `var_samp` (digits added up); `factorial`, `lcm`, `numeric_*`,
`generate_series` over numbers (not listed, or bounded by the series rules). `to_number` is bounded by its format.

The two walls below the account check are tested again in `dbsc-db` (`tests/below/account_check.rs`).

## Security re-check A2 3192 (fix round A3, `tests/review3192.rs`, 20 tests)

All pass. Nothing there runs on a database.

| Finding | Closed here | Stays open |
|---|---|---|
| C-1, `\|\|` | PostgreSQL: both sides are printed `CAST(... AS text)`, so the server never appends to an array or joins JSON, whatever a column is. `\|\|` on a column (also inside `coalesce`) whose catalog type is an array, `json` or `jsonb` is refused | an array or JSON column that comes through a sub-query, a WITH query, CASE or another function is not refused: the server joins its text (other meaning, no growth) |
| C-2, numbers from text | PostgreSQL: a `numeric` or `decimal` cast (also `numeric '...'`) without a size keeps none only when the value is provably a number: a written number, a column of a table with an integer, `numeric`, `real` or `double precision` type, arithmetic over such, `EXTRACT`, `POSITION`, or one of the number functions in `rules.rs`. Otherwise it is printed `(38,10)` and the server refuses a long number. A written precision is at most 38, a scale 0 to 38. `to_number` needs a written format of 100 characters at most, which bounds its digits | a stored `numeric` or `double precision` value has the size the database holds (up to about 147,000 characters); since a later change the check before a run compares each read column's type text too, so a changed type stops the run (no lock between that check and the statement) |
| H-1, wide rows | both servers: what one row holds is added up (SELECT items, `*` over every column of its tables also those not offered, GROUP BY, ORDER BY, DISTINCT ON, window keys, VALUES rows): at most 1,000 times a value and 100,000 written characters | many large texts built inside one expression or filter (`upper`, `lower`, casts) use memory that is not added up; text joins are still limited to 50 steps |
| M-1 | `percentile_disc` and `percentile_cont` take only a written number | - |
| L-1 | PostgreSQL: ORDER BY on VALUES and the name `*VALUES*` are refused | - |
| class table | each line marked "read, not measured" or "one-time factor" has a test `r3192_table_*` | the server's own behaviour for stored composite, range, `bytea` and XML columns is not measured |

Not covered by this round: L-2 of the report (an invoker operator that calls a SECURITY DEFINER function) is a matter of
the database account.

## Security re-check A3 3196 (fix round A4, `tests/review3196.rs`)

H-2: replaced by step 3 (ADR 0004, M3 b): such a table is now a sub-query of its visible columns, so a star over it is exactly those, and the number proof about them is true. H-3: the sizes of every column, written value and call of one query level are added up (WHERE, HAVING, ON, ORDER BY, arguments), and capped as a row is. M-2: written text of one row times the rows of the series is capped at 10,000,000 characters.

C-3: on PostgreSQL the server never types a written text itself. Every string literal in the printed text is the operand of a cast to one of TEXT, BOOLEAN, INT, BIGINT, NUMERIC(38,10), DATE, TIME, TIMESTAMP, TIMESTAMP WITH TIME ZONE, INTERVAL, UUID, or follows DATE, TIMESTAMP, TIME or INTERVAL. `src/reparse.rs` `literals_are_typed` checks this on the printed tokens for the must-allow corpus, the construct list and the generated trees. The type is taken from what the text stands against (a compared column, the other results of CASE or coalesce, the same position of a set operation or VALUES, the date argument of a few functions, the other number in arithmetic); when that is not known it is TEXT. A wrong guess gives a server error, not another type. A number is only given to a plain decimal of at most 28 and 10 digits, so none is rounded silently.

Not closed by this: a user's implicit casts from `text` on the database (none is built in towards these types); full-size statements and PostgreSQL 15 or older were not run. From H-3: texts joined inside one expression are counted by their parts, and copies made by nested calls of one literal are bounded only by depth.

## ADR 0004 step 3: excluded columns (M3 b, `tests/m3_excluded.rs`)

A table with a catalog column that is not offered (marked "Do not use", or not in the workspace) is printed as `(SELECT <visible columns> FROM schema.table) AS alias`; a table used without an alias gets its own name as the alias. The run check still compares the real table and all its catalog columns. A written name that is a hidden column of a table read, and that no source in view lists, is refused as an unknown column, so it is not written.

Shown by `tests/m3_excluded.rs`, the corpus (`excluded_columns`), `src/reparse.rs::a_cut_table_reads_back_the_same`, and on the sample servers by `dbsc-db/tests/live.rs::m3_select_star_omits_the_column` and `server_truth.rs` `j_*`.

Stays open: a view over the column; a column renamed in the database comes back without its mark after the next schema read; free text (descriptions, glossary) that names the column still reaches the model; the database account can still read it. "Do not use" is not access control.

| Refused or different now | Why |
|---|---|
| a name of a hidden column (also as an output name used again in ORDER BY or GROUP BY, or in USING) | it is not written |
| `schema.table.column` and `schema.table.*` for a table with hidden columns | the sub-query has only its alias: "use an alias" |
| a table with no visible column | a sub-query needs at least one |
| PostgreSQL: GROUP BY the primary key alone of such a table, selecting its other columns: server error 42803 | the sub-query has no key |
| two tables of one name from different schemas, without aliases, where one is cut: server error | both get the same alias |

## ADR 0004 step 6: the wrapper that cuts large cells (M4, `tests/m4_wrapper.rs`)

The one executable text that is not the printer's alone. `cut_large_cells(&SafeSql, columns)` writes, for PostgreSQL:
`SELECT pg_catalog.left(CAST("r"."c1" AS TEXT), 2001) AS "name", ... FROM (<printed text>) AS "r"("c1", ...)`, with
`pg_catalog.substring("r"."cN", 1, 65)` for a `bytea`. Its parts are fixed words, the printed text unchanged, and the
column names the server described, each written by the printer's own name quoting. The result carries the same tables,
so the check before a run is the same. It adds no written text, so `literals_are_typed` holds. The cast calls the type's
output, or a cast to `text` if the database owner made one: covered by the account check for `SECURITY DEFINER`
functions, and by the database-side conditions in `README.md` otherwise. Server truth (`server_truth.rs` `a2_*`): over
the must-allow corpus and five more statements on `shop`, the wrapped text gives the same names and rows as the
statement as written. Open: the database still builds each row; PostgreSQL does not promise that the inner order comes
through the wrapper (every case tried did).

## Step 3: `parse(print(tree)) == tree` (`src/reparse.rs`)

Passes on both dialects: the must-allow corpus statements, every construct the walker lowers, and 6,000 generated trees per dialect (all kinds of expression, sub-queries, joins, WITH, set operations, windows, with awkward names and texts).

## Where the parser and the servers bind differently

The printer brackets what the parser read, so a different binding order would change the meaning (never make it a write). `sqlparser` reads `-2 ^ 2` as `-(2^2)` (PostgreSQL: `(-2)^2`), `'a' ~ 'b' || 'c'` as `'a' ~ ('b' || 'c')` (PostgreSQL reads from the left), and `1 & 2 + 3` as `1 & (2+3)` (SQL Server: `(1&2)+3`). The walker refuses an unbracketed operand that binds more loosely than its place allows, and asks for brackets.

Step 4 checked this table on the servers. It was wrong in one place (SQL Server `AT TIME ZONE`), now corrected.

## Step 4: server truth (`dbsc-db/tests/server_truth.rs`)

Run with `cargo test -p dbsc-db --offline --locked --test server_truth -- --ignored --test-threads=1 --nocapture`; the tests are ignored by default, and a server that is down prints SKIPPED. Sample containers PostgreSQL (:55432) and SQL Server (:51433), queries as `dbsc_ro`. Originals and printed text go through one reading code; (a), (c) and (e) use one rolled-back transaction (read only on PostgreSQL; SQL Server has no read-only transaction). The original runs before and after the printed text, and a column that differs between those two original runs (a clock) is not compared.

| Part | PostgreSQL | SQL Server |
|---|---|---|
| a) must-allow: same column names, types and rows | 38 of 39, the 39th fails the same way as original and as printed (below) | 16 of 17, the 17th fails the same way as original and as printed (below) |
| b) `'...'` literal: unchanged / refused / changed | 1111997 / 67 / 0 | 94 / 1111970 / 0 |
| b) `N'...'` literal | - | 1111998 / 66 / 0 |
| b) quoted alias | 1111997 / 67 / 0 | 1111997 / 67 / 0 |
| c) names under the server's rules | 9 of 9 statements same; 3 look-alikes refused | case-sensitive: 3 of 3 exact names same, 5 of 5 corpus attacks refused; look-alikes refused on `CS_AS` and `CI_AI` |
| d) documented readings confirmed | 16 | 11 |
| d) operator mixtures: same / refused / fail in both forms (comparisons) | 1650 / 953 / 547 of 3150 (35077) | 741 / 447 / 858 of 2046 (25611) |
| e) probe list and constructs | 39 of 39 | 36 of 36 |

- (a) The corpus statement ending `o_dt AT TIME ZONE 'UTC' FROM ord_hdr` is rejected by SQL Server (error 8116): `o_dt` is a `date`. It is in (e) with `CAST(o_dt AS datetime2)`. No must-allow statement was left out as too heavy.
- (a) PostgreSQL: `CAST(c_nm AS numeric(12,2))` is rejected as written too (22P02): the sample names are not numbers.
- (h) throwaway database: 17 forms with a written text (date, timestamp, LIKE, number, uuid, enum, CASE, coalesce, IN, BETWEEN, set operation, VALUES, series) give the same rows. Every row of the C-3 table, as CASE, coalesce and greatest, is refused by the guard; with a guard given no column types the server refuses the printed text (42804). The originals that answer about 100,000 characters were run once; the larger forms were not run.
- (i) reference SQL of the sample question sets as written and as printed: shop 7 of 7 the same; bigshop 33 of 37 the same and 4 refused by the guard (`WITH RECURSIVE`); bigshop easy 22 of 22 the same. None fails only as printed.
- (a) Column types may differ in one way: `varchar` as written, `text` as printed, for a text mixed with a `varchar` column.
- (g) Run in on a throwaway database with array, `jsonb` and `numeric` columns, types read by introspection: 5 of 5 `||` and unsized-number statements answer as written; `||` on array and JSON columns is refused; four sized casts answer with 10 decimals (`1.5` is shown `1.5000000000`), which the test asserts by name; six short texts that are numbers of 100,001 digits are answered as written and refused as printed (22003).
- (f) SQL Server `STRING_AGG` as printed: 8,000 bytes in one group are returned; 8,020 bytes, and a column joined over a cross join, give error 9829 (an error, not a cut). One value of 5,000 characters is cut to 4,000 by the cast, without an error. A `varchar` column, which gave `varchar` before, now gives `nvarchar` (same values).
- (f) `REPLACE(N'ß', N'ss', N'abcdef')` has 6 characters: a match can be shorter than the text written to find. The guard therefore counts each SQL Server match as one character.
- (b) Every code point U+0000 to U+10FFFF without the surrogates was asked of the guard on its own, as `x?x`; the accepted ones were sent in batches. 19 special code points were also sent alone, first and last in a text: none changed.
- (c) On `CI_AI` the server reads `[cüst_mst]` and full-width `[ｃｕｓｔ_ｍｓｔ]` as `cust_mst`, and `[ẍ]` as a WITH name `x`; the guard refuses all three. It also lets a WITH name `[cüst_mst]` hide `cust_mst`; the printed text (`__c1`) reads the table, as the guard meant. Databases `dbsc_truth_cs`, `_ai`, `_pg` are created and dropped by the test.
- (d) Every operator, and every operator placed without brackets in each operand of every other, with up to 6 answering value sets each. This is pairs, not longer chains, and values, not a proof. The "fail in both forms" mixtures gave no answer with any value tried (mostly type errors), so their order is **not shown** either way.

Not covered by step 4: other server versions, collations and database encodings; table and column names with unusual characters (only aliases were swept); longer generated trees on a server.

## What `sqlparser` 0.64.0 cannot read in T-SQL

Each is refused with "The SQL could not be read". None is in the corpus or the probe list.

| Statement | What the parser does | Kept from the reference? |
|---|---|---|
| `SELECT a FROM t GROUP BY GROUPING SETS ((a),())` | error at `SETS` (its MsSql dialect does not read grouping expressions) | the old guard allowed it: now refused |
| `SELECT a FROM t GROUP BY a WITH ROLLUP` (and `WITH CUBE`) | error at `WITH` | now refused; `ROLLUP(a)` and `CUBE(a)` work |
| `a !< 2`, `a !> 3` | error at `!` | now refused; `>=` and `<=` work |
| `OPTION (...)`, `NEXT VALUE FOR s`, `PARSE(x AS int)`, hash and loop join hints | error | were refused before as well |

## Refused now, allowed before fix round A

| What | Why |
|---|---|
| PostgreSQL: `string_to_array`, `array_to_string`, `string_agg`, `array_agg` | removed (ADR 0004) |
| `MaxTextGrowth` default is 100, not 1,000; all string-building calls together at most 1,000 | ADR 0004 |
| more than 100,000 written characters in one value: literals, separators, `char(n)` padding, formats, exponents, composed over query levels | ADR 0004 |
| `replace` with a find or new text that is not written in the query | ADR 0004 |
| SQL Server: several `replace` steps whose new texts together are over 100 characters long | a match counts as one character (step 4, f) |
| `to_char`, `FORMAT` with a format that is not written, or over 100 characters | ADR 0004 |
| `concat`, `concat_ws`, `replace`, `stuff`, `str`, `STRING_AGG`, `to_char`, `format` with `*` or named arguments, or the wrong number of arguments | the size cannot be counted |
| a renaming list after `NATURAL` or `USING` naming an old column; `"x".*` in another case on PostgreSQL | H1 (a), (b) |
| tables in `pg_*`, `information_schema`, `sys`, even when listed | M3 (a) |

## Refused now, allowed before fix round A2

| What | Why |
|---|---|
| PostgreSQL: a name written alone that names a table, sub-query, WITH query or VALUES in view, also when a column of that name exists (`SELECT status FROM status`: write `status.status`) | re-check A, C1; stricter than the server |
| `x.y.*` where no table `x.y` is used without an alias | H1 |
| PostgreSQL: ORDER BY written after a bracketed query with its own LIMIT, OFFSET or ORDER BY | the server sorts inside the brackets, where a source name is a whole row |
| `power`, `exp`, `^` with an exponent that is not a written number from -12 to 12 (both servers) | N2-A |
| PostgreSQL: `round`, `trunc` with places that are not a written whole number from -100 to 100 | N2-A |
| PostgreSQL: more than 100 stored numbers multiplied into one value along a chain of queries | N2-A |
| a written text like `'1e100000'`, and 101 or more computed powers joined into one value | N2-A |
| an account that can execute a SECURITY DEFINER function behind an operator in `public` or a user-made cast (caller's-rights ones are allowed) | N-W1 |

## Refused now, allowed before fix round A3

| What | Why |
|---|---|
| PostgreSQL: `\|\|` on an array, `json` or `jsonb` column | re-check A2, C-1 |
| PostgreSQL: a `numeric` or `decimal` precision over 38, a negative scale or one over 38 | C-2 |
| PostgreSQL: `to_number` without a written format of 100 characters at most | C-2 |
| a row of more than 1,000 times a value or 100,000 written characters; so also `SELECT *` over more than 1,000 columns | H-1 |
| `percentile_disc`, `percentile_cont` with a fraction that is not a written number | M-1 |
| PostgreSQL: ORDER BY on VALUES, the name `*VALUES*` | L-1 |

## Refused now, allowed before fix round A4

| What | Why |
|---|---|
| all expressions of one query level together more than 1,000 times a value or 100,000 written characters | H-3 |
| written text of one row times the rows of the series over 10,000,000 characters | M-2 |
| PostgreSQL: a written text compared or mixed (CASE, coalesce, greatest, least, nullif, lag, lead, VALUES, set operations) with an array, JSON, range or multirange value | C-3 |
| PostgreSQL: a written text mixed in those with an enum, domain or composite value; compared with one by `<`, `>` or BETWEEN; or starting with a digit, sign or point beside one (`=`, `<>` and IN compare `CAST(column AS text)`) | C-3 |
| PostgreSQL: a `citext` value compared with a written text (write `lower(CAST(column AS text))`) | it would silently become case sensitive |
| PostgreSQL: a signed text (`- '2'`), and a text in arithmetic with a bare NULL | it has no type to take |
| accepted by the guard, now a server error (42883, 42804) with a hint to write a typed literal: a written value beside a value whose type the guard does not know or does not give (`real`, `double precision`, a sub-query used as a value, `inet`, `bytea`, a function it does not list), or added to a date or time (`o_dt + '1 day'`) | C-3 |

## Refused now, allowed before fix round A5

| What | Why |
|---|---|
| everything every query level holds, added up over the whole statement, more than 1,000 times a value or 100,000 written characters. Held at full size, where made or used: each column, written value, `*`, result of a call (nested, joined and `replace` calls too), `||` and arithmetic result, cast, `substring`, `trim`, `overlay`, and each use of a sub-query's value (scalar, `IN`, `ANY`, `ALL`). Both sides of a set operation count | H-3 |
| so in practice: written text passed through one call may be about half as long as before (it is counted where written and again in the result); joined calls over columns cost about twice their arguments; a long `\|\|` chain is counted at every step | H-3 |
| written texts **and numbers** of one row of every query level, added up, times the rows of the series over 10,000,000 characters. `power` and `exp` keep 1,000 characters for their result, so over about 9,000 series rows they are refused | M-2 |
| PostgreSQL, accepted by the guard, now a server error: a written text beside a column of a set operation, CASE, `coalesce`, `greatest`, `least`, `lag`/`lead` default or VALUES whose branches have two types, also two number types; it stays a text | L-5 |
| PostgreSQL, IN with a written list: when the values that are not texts, the tested one too, have two types (also two number types) or one of unknown type, the texts stay texts. NULL has no type and does not count. A form that compares a text with a number or date column is then a server error (42883) | R-5 (re-check 3298) |

Open: the sizes are counted rule by rule and no one has shown that the count is complete. Calls that return a short value without arguments (`count(*)`, `now()`, `row_number()`) count nothing. Stored values, real table rows, cross joins and sorts over them stay database-side limits.

## Where the printed text deliberately differs from the original (PostgreSQL)

| Written | Printed | What changes |
|---|---|---|
| `a \|\| b` | `CAST(a AS text) \|\| CAST(b AS text)` | nothing for text, numbers, truth values, dates and `char(n)`. `bytea`, bit strings and `tsvector` come back joined as texts; a statement that only failed (`1 \|\| 2`) now answers `12` |
| `CAST(x AS numeric)`, `x::decimal`, `numeric '...'` where `x` is not provably a number | the same with `(38,10)` | the value is shown with 10 decimals, is rounded to 10 decimals, and one of 10^28 or more is an error. Also for numbers read through a sub-query or WITH query |
| a text, `'a'` | `CAST('a' AS TEXT)`, or the type of what stands beside it; unaliased in a select list also `AS "?column?"` | the server cannot read it as any other type |
| a text mixed with a `varchar` column in CASE or coalesce | the same | the column comes back as `text`, same values |
| a number text beside a `numeric` column, as in `coalesce(price, '0')` | `CAST('0' AS NUMERIC(38,10))` | a chosen literal is shown with 10 decimals |
| `char_column = 'x'` | `char_column = CAST('x' AS TEXT)` | the column is compared as text: trailing spaces in the literal now count, and an index on the column is not used (not measured) |
| `timestamptz '..'`, `numeric '..'`, `int '..'` and other typed texts but DATE, TIME, TIMESTAMP, INTERVAL | `CAST(... AS type)` | nothing |
| a sub-query in FROM (also LATERAL) with a computed output column that does not end in LIMIT or OFFSET | `OFFSET 0 ROWS` at its end | the same rows. The fence stops the server from putting the sub-query into the query around it, so it also does not push an outer filter into it: a large query can be slower |
| a WITH query with a computed output column | `AS MATERIALIZED (...)` | the same rows. The WITH query is built once and kept; an outer filter is not pushed into it, so a large query can be slower |

**When is a column computed.** Anything but a plain column or a star. Always counted as computed, because it cannot be told: a set operation, VALUES, a select without FROM, and a FROM with NATURAL or USING (a merged column). Not fenced: the sub-query the guard itself writes for a table with hidden columns (plain columns only), and any query on SQL Server. The fences are set on the tree by the rules, so the printed text reads back as the same tree (`r3216_the_fenced_forms_read_back_the_same`); `MATERIALIZED` in a written statement is still refused.

`LIMIT NULL` and `OFFSET NULL` are not an end: a sub-query, WITH query or set operation that has only those gets the fence (R-7, re-check 3298).

**Why.** PostgreSQL writes the inner expression again at every use of a flattened column (re-check A5, H-4). The fences and, since the weight below (before: a refusal of BETWEEN over BETWEEN) close the three forms shown there. They do not show that the server has no other way to copy an expression.

**IN lists.** For items that hold a column, PostgreSQL writes `x IN (a, b)` as `x = a OR x = b` and copies `x` each time (read in its parser, `transformAExprIn`; not measured, and no nested form may be run on a server). Since a later change an IN list or a BETWEEN inside a tested value is no longer refused for being there: the copies are weighed, see below. In the sizes the tested value of an IN list still counts once for each item that is not a written value, and once more for the written ones together. `x IN (sub-query)` is not a list: PostgreSQL builds one test from the tested value and the sub-query's column and does not copy it.

A later check ran `EXPLAIN` on a throw-away PostgreSQL 16.16: with values of another type category the tested expression is written once per item, joined by OR; with one category there is one `= ANY` test. No memory or time was measured.

**One weight for copied parts (ADR 0004 sections 15 and 16; `src/weight.rs`, `tests/review3298.rs`).** One pass over the tree that is printed, after the rules, fences and casts included: `weight(node) = 1 + the sum over its children of the copy factor times weight(child)`. Every query, source and expression costs at least 1. A star costs 1 plus the widest star of the statement. A WITH query costs its weight where it is written and again wherever it is read. PostgreSQL's cast around a written text is weighed. The factor is 1 except:

| Construct | What is weighed more than once | Factor | Database |
|---|---|---|---|
| IN list, also NOT IN | the tested value | number of items, written values too (K-1) | both |
| BETWEEN, also NOT BETWEEN | the tested value | 2 | both |
| EXISTS, also NOT EXISTS | the whole sub-query | 2, wherever it stands | both |
| a SELECT without GROUP BY and without a window call that calls `min` or `max` | its WHERE | 1 + number of those calls (those in ORDER BY too) | PostgreSQL |
| `coalesce` | every argument but the last | 2 | SQL Server |
| `NULLIF` | the first argument | 2 | SQL Server |
| `CHOOSE` | the index | number of values | SQL Server |
| `CASE x WHEN` | `x` | number of branches | SQL Server |

Limit: 20,000 (`MAX_EXPANDED_NODES`). The largest ordinary statement of the sample question files and the old corpus allow lists weighs 242 (`weight.rs`, `r3298_ordinary_queries_are_far_below_the_limit`, `--nocapture` prints all).

**Refused now, allowed before that change** (all with the words "more than 20,000 parts", fixable): a statement over the limit, such as a long IN list over a long tested value, the same inside nested EXISTS, deeply nested BETWEEN or, on SQL Server, deeply nested `coalesce`, `NULLIF`, `CHOOSE` or `CASE x WHEN` over values with no counted size; many `min`/`max` calls over a long filter; a long WITH query read many times.

**Allowed again:** a small IN list or BETWEEN inside a tested value. The forms of this kind that stood in the corpus attack lists are now in the `allow` lists of its `review3298` section.

**New fence:** PostgreSQL, a UNION, EXCEPT or INTERSECT directly under IN, ANY or ALL that has no row limit or OFFSET gets `OFFSET 0 ROWS`, so the server does not write the join test once per branch.

**What is only counted, and what is enforced.** The printer enforces the fences. The server enforces nothing on planning memory: no setting the app uses bounds it. The copy factors are only counted. They come from reading the parser and from knowledge of the planner, not from a measurement (the `min`/`max` one in particular is UNVERIFIED). A copy the table does not name is not seen, the weight counts nodes and not bytes, and what SQL Server copies from a computed column of a sub-query and view bodies are not weighed. So the database condition stays: a separate throw-away copy with a hard memory limit.

| Other construct | Guard | Operand copied by the server |
|---|---|---|
| `BETWEEN SYMMETRIC`, row comparisons and row lists, `ANY`/`ALL` over a list or array | refused | would be (SYMMETRIC: four times) |
| `NULLIF`, `coalesce`, `greatest`, `least`, `CASE x WHEN`, `LIKE`/`ILIKE`, `IS [NOT] DISTINCT FROM`, `IS TRUE`, `x IN/ANY/ALL (sub-query)` | accepted | PostgreSQL: no (one node, the operand once) |
| SQL Server `coalesce`, `NULLIF`, `CHOOSE`, `CASE x WHEN`, which are written as CASE | accepted | yes: counted when the operand is not a column or a written value. `coalesce` and `NULLIF`: Microsoft's documentation; `CHOOSE` and simple CASE: assumed |

How sure: what the guard accepts or refuses is tested. What a server copies is not measured; apart from the earlier reading of `transformAExprIn` and the plan shapes of the statements about PostgreSQL and Microsoft's documentation here are from the builder's knowledge and were not looked up again (UNVERIFIED).

Stays open: in the sizes, SQL Server's tested value of an IN list counts once for the written items together (the weight counts it once per item). The planner (not the parser) can also copy expressions, for example when it moves a filter into a UNION ALL or when it inlines a built-in SQL function; this was not checked.

## Refused now, allowed by the reference

All fail closed. None is in the corpus, the probe list or the old allow tests.

| What | Why |
|---|---|
| SQL Server: comments | refused on both databases now (ADR rule 6); the reference refused them for PostgreSQL only |
| SQL Server: `GROUPING SETS`, `WITH ROLLUP`, `WITH CUBE`, `!<`, `!>` | `sqlparser` cannot read them |
| SQL Server: `COLLATE`, `\|\|`, `$5` money literals, `binary`, `varbinary`, `ntext`, `xml`, `sql_variant` casts | not lowered |
| SQL Server: text that is not plain ASCII written as `'...'` (write `N'...'`) | step 4: the server turns it into the database's code page (`'Ā'` comes back as `'A'`) |
| SQL Server: U+FFFF in a name or alias | step 4: the server does not give it back |
| SQL Server: `a + t AT TIME ZONE z` and other unbracketed arithmetic beside `AT TIME ZONE` | step 4: the server reads `(a + t) AT TIME ZONE z` |
| SQL Server: `ORDER BY` inside a side of `UNION`, `EXCEPT`, `INTERSECT` | step 4: the server rejects the printed text |
| PostgreSQL: unbracketed comparison chains (`a < b = c`), `x IS DISTINCT FROM y IS NULL`, `AT TIME ZONE` in the lower bound of `BETWEEN` | step 4: the server does not read them; no reading is picked for it |
| Both: a bracketed join with a name of its own, `(a JOIN b) AS x`; `GROUP BY ()` | not lowered |
| Both: operator orders written without brackets that `sqlparser` reads differently from the server | see above |
| PostgreSQL: `substring(x)` with no start or length | the server would look the name up like any function |

The guard accepts nothing that the reference refused, as far as the old tests and the corpus show. That is not proved for all input. The independent security reviews since re-check 3083 and what they left open are in ADR 0004 and PLAN.md 11.9: PostgreSQL only as a throw-away copy, SQL Server only as a copy or replica.
