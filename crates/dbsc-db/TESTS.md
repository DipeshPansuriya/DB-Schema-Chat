# dbsc-db tests

Live tests are in `tests/live.rs` (module `name`, one test per database: `name::postgres`, `name::sql_server`). Run:

```
cargo test -p dbsc-db --offline --locked
```

Without the sample containers (`docker compose up -d`) or the passwords in `.env` each live test prints `SKIPPED: ...`
(see it with `-- --nocapture`) and passes. Tests take turns by one lock. Nothing writes to `shop`: writes and grants
happen in `dbsc_scratch_*` databases that the test creates and drops.

## Every test of the old `LiveDbTests.cs` (11 of 11 methods, 24 cases ported, 0 dropped)

| Old test | Rust test | Change |
|---|---|---|
| `Admin_account_is_refused_and_read_only_account_passes` | `admin_account_is_refused_and_read_only_account_passes` | none |
| `Introspection_reads_tables_keys_joins_and_comments` | `introspection_reads_tables_keys_joins_and_comments` | also checks types, key order and the three joins |
| `Wrong_password_gives_a_safe_message` | `wrong_password_gives_a_safe_message` | none |
| `Rows_are_capped_and_formatted` | `rows_are_capped_and_formatted` | also checks type names, exact cap, empty result |
| `A_slow_query_stops_at_the_timeout` | `a_slow_query_stops_at_the_timeout_and_frees_the_session` | also checks the server has stopped |
| `Newly_allowed_constructs_run` | `newly_allowed_constructs_run` | none; goes through the real `dbsc-guard` |
| `A_huge_result_is_cut_at_the_cap_without_being_loaded` | `a_huge_result_is_cut_at_the_cap_without_being_loaded` | also checks the server has stopped; bytes counted by a test allocator |
| `A_huge_series_ends_at_the_timeout_and_releases_the_connection` | `a_huge_series_ends_at_the_timeout_and_releases_the_connection` | series of 1e9 not 1e11; the guard refusal is asserted last |
| `Even_an_admin_write_that_skipped_the_guard_leaves_nothing_behind` | `an_admin_write_that_skipped_the_guard_is_refused_before_it_runs` | scratch database, not `shop`; also a `CREATE TABLE`. ADR 0004: the account check refuses it |
| `A_database_error_says_whether_it_is_worth_a_retry` | `a_database_error_says_whether_it_is_worth_a_retry` | also a denied write |
| `One_column_update_grant_is_enough_to_refuse` | `one_column_update_grant_is_enough_to_refuse` | scratch database and login; passes before the grant |

`SecurityTests.The_name_rule_comes_from_the_collation` (7 cases) is `format::tests::the_name_rule_comes_from_the_collation`.

New: `every_kind_of_value_is_shown_as_the_reference_showed_it`, `a_dropped_request_frees_the_session`,
`a_second_statement_cannot_leave_the_read_only_transaction`, `an_error_after_the_first_rows_is_still_an_error`,
`a_server_that_is_not_there_gives_a_safe_message`, `an_unwanted_server_certificate_or_missing_tls_is_refused`,
`the_session_has_this_computers_time_zone`, `sql_server_refuses_an_account_whose_default_schema_is_not_dbo`, and the
unit tests in `src/format.rs` and `src/schema.rs`.

## A run keeps its place until the statement ends (ADR 0004, section 18)

`r3298_r8_a_dropped_call_sends_the_stop_signal` and `r3298_r8_the_place_is_freed_only_when_the_task_ends` (`src/`, no server); `r3298_r8_a_dropped_run_is_stopped_and_frees_its_place` (`tests/live.rs`, both sample servers, a light statement). The cancel of a long statement on a live server is UNVERIFIED.

`tests/throwaway_cancel.rs` (ignored, run by name against a throw-away PostgreSQL only; runner steps at the top of the file): `throwaway_a_dropped_long_statement_is_stopped_on_the_server`, `throwaway_the_time_limit_stops_a_long_statement` and `throwaway_a_statement_that_ignores_cancel_is_ended_by_the_server_timeout` (no cancel can be sent). They are written and build; they have not been run yet, so the point stays UNVERIFIED until a run passes.

## Count at commit `7688c7d`

In the full integration run: 14 unit tests, 52 in `live.rs`, 7 in `walls.rs`, all passed; 13 in `server_truth.rs`, run on their own, passed. The SQL Server sample was down, so the SQL Server halves of the live tests printed `SKIPPED`. Later, at `3d2326d` with both sample servers up, `live` 52, `walls` 7 and `server_truth` 13 passed with no `SKIPPED` line. In the integration run at `936a1ab` with both sample servers up: 15 unit tests, `live` 52, `walls` 7 and `server_truth` 13 passed, no `SKIPPED` line.

## Differences from the reference

The account check and introspection send the reference's SQL, word for word.

| Where | Reference | Here |
|---|---|---|
| PostgreSQL computed column types | `numeric(10,2)` for a cast | `numeric`: the driver does not pass length or precision on. Table columns keep it |
| PostgreSQL `interval` | `1.02:00:00`; "(cannot show this value)" with months | as PostgreSQL writes it: `1 mon 2 days` |
| PostgreSQL `money`, `timetz`, very large `numeric`, ranges, composites | .NET conversion, or cannot show | as PostgreSQL writes it |
| PostgreSQL session time zone | server default | this computer's zone (ADR 0003 section 4). `timestamptz` is still shown in UTC |
| SQL Server `money`, `smallmoney` | exact decimal | through a 64-bit float, 4 decimals: exact to about 15 digits |
| SQL Server nullable `smallmoney` type name | `smallmoney` | `money` |
| SQL Server `sql_variant` | value of the inner type | same, but money, datetime and decimal inside it follow the inner type's wire form (money shows as a float) |
| SQL Server CLR types (`hierarchyid`, `geography`) | error, the .NET types library is absent | type `udt`, raw bytes as `0x...` (first 64) |
| SQL Server `xml` | rewritten by .NET (`<a />`; UNVERIFIED) | as the server sends it (`<a/>`) |
| SQL Server, TLS off and "trust certificate" off | certificate of the sign-in not checked | checked by the driver (stricter; UNVERIFIED on a live server) |
| PostgreSQL dropped request | the driver sends a cancel | a second connection calls `pg_cancel_backend` (ADR 0004, section 18); if no cancel can be sent, `statement_timeout` ends it |

## Size of a result (ADR 0004, M4; review 3079 and 3083)

The server sends little more than is shown, and a result stops at 16 MB of cell text. PostgreSQL: after prepare, a
column of a variable-length type is wrapped (`dbsc_guard::cut_large_cells`): `left(CAST(value AS text), 2001)`, or 65
bytes of a `bytea`. Left alone: fixed-length types, `numeric`, `inet`, `cidr`, and `char(n)` (also a computed `char`,
which cannot be told from it). SQL Server: `SET TEXTSIZE 8192`, bytes. The database still builds the row: that part of
M4 stays open.

Live tests, both servers, in `dbsc_truth_m4_*` scratch databases (`tests/live.rs`):
`m4_large_cell_arrives_cut` (a stored 10 MB text; asserted by the bytes the app allocates),
`m4_column_names_types_and_values_unchanged_by_the_wrapper` (every kind of value, stored), `m4_order_is_kept_through_the_wrapper`
(ties, `LIMIT`, `OFFSET`, `DISTINCT`, set operations; the wrapped run against a direct read of the printed text, with
parallel plans forced on PostgreSQL; PostgreSQL does not promise this order in its manual), `m4_result_stops_at_16_mb`,
and `m4_sql_server_textsize_types`. `tests/server_truth.rs` `a2_*` compares what a PostgreSQL run sends with the
statement as written.

Measured with `TEXTSIZE 8192` on the sample SQL Server:

| Type | Sent |
|---|---|
| `varchar(max)`, `text`, `varbinary(max)`, `image` | 8,192 bytes |
| `nvarchar(max)`, `ntext` | 4,096 characters |
| `varchar(max)` with a UTF-8 collation | 4,096 characters (the server converts it for this driver) |
| `xml` | whole (20,007 characters of 20,007): **not cut** |
| `varchar(8000)`, `nvarchar(4000)` | whole, as they cannot pass 8,000 bytes |
| `nvarchar(max)` cut inside a surrogate pair | the driver refuses the answer; the run fails with a message that says so |

Since a later change (L-6) a result column of type `xml` is refused before any row is read, with a message that says to leave it out or cast it to a sized `nvarchar` (the guard refuses `nvarchar(max)`; a value longer than the size is a server error): `r3204_l6_sql_server_xml_result_columns_are_refused` (`tests/live.rs`, database `dbsc_truth_r3215_xml`). The `xml` lines of the type tables of `m4_*` and of the cell-type test were removed for that.

CLR types other than the small `hierarchyid` of the other tests are UNVERIFIED.

What the user sees differently from before the cut:
- PostgreSQL, a table column declared `bpchar` without a length: trailing spaces are dropped.
- PostgreSQL, an array whose text form is over 2,001 characters but whose elements join to under 2,000 (many quoted
  elements): fewer elements, marked `...`, and the last one may be a part of one.
- SQL Server: the failed run of the surrogate-pair case above.

## Fenced forms on the server

`tests/server_truth.rs` `r3216_the_fenced_forms_answer_as_written` (ignored, needs the PostgreSQL sample): small fenced sub-query and WITH forms and the reviewer's form (a) at four levels (10,000 copies; no larger one is ever run) answer as written on `shop`; the two L-5 forms with an unknown tested value are refused by the server as printed, and the positional one gives the same rows. No BETWEEN form is run.

## Walls before a run (ADR 0004, `tests/walls.rs`)

Each test creates `dbsc_truth_walls_*` with the administrator and drops it. `r3192_changed_column_type_fails_the_run` (both: names and type texts of each read table are compared, so a changed type or length, or a catalog without types, stops the run; PostgreSQL types of the database's own still match because introspection uses the run's `search_path`). `h1_dropped_column_fails_the_run` (both
servers: dropped, added, table gone), `h1_row_function_in_public_is_refused` (PostgreSQL: seven refused shapes, four
that pass, then the revoke), `r3172_nw1_security_definer_operator_or_cast_is_refused` (PostgreSQL: an operator and a
cast, one revoked operator that passes, then the revoke), `r3172_nw1_caller_rights_operator_or_cast_is_allowed`
(PostgreSQL), `r3172_c1_a_series_name_is_its_value` (PostgreSQL), `m1_write_grant_after_connect_is_refused` (both).

Operator and cast rule: refused when the account can execute a SECURITY DEFINER function behind an operator in `public`
or a user-made cast. Allowed when that function has the caller's rights. Such a function written by the database owner
can read other tables the account may read: a database-side matter.

Below the account check (`tests/below/account_check.rs`, built with the crate's unit tests only, through the run's own
transaction code): `r3172_postgres_read_only_transaction_stops_an_administrator` and
`r3172_sql_server_run_always_rolls_back`, in `dbsc_truth_walls_below`.

Not covered: a change made between the column check and the statement itself (no lock is taken).

B4 (PLAN.md 11.9): `b4_k6_an_unconfirmed_stop_holds_the_place_longer` (`src/sqlserver.rs`, the time calculation only). The log lines for a cancel that could not be sent (PostgreSQL) or was not confirmed (SQL Server) are checked by reading only.
