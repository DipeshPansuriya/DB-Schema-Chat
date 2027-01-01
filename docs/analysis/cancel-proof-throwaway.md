# Cancel of a long statement on a live PostgreSQL

Date: 2026-12-31. Test: `crates/dbsc-db/tests/throwaway_cancel.rs` (commit 69ddb46). Closes the PostgreSQL part of
PLAN.md 11.9, "Cancel on a live server".

## Result

**PostgreSQL: CONFIRMED on a live server, all three cases.** The server stops the long statement.
**SQL Server was not tested this way.**

## Setup

- Server: `PostgreSQL 16.16 (Debian 16.16-1.pgdg13+1) on aarch64-unknown-linux-gnu`
- Throw-away container `dbsc-throwaway-pg` from local image 3950ad7c3148: 256 MB, 1 CPU, `temp_file_limit=64MB`,
  port 127.0.0.1:55439, run with `--rm`. No sample server was used.
- Run once, with the runner steps at the top of the test file. `cargo test ... -- --ignored`, exit 0.

## Printed lines

```text
running 3 tests
test throwaway_a_dropped_long_statement_is_stopped_on_the_server ... started
seen active after 102 ms
dropped
gone after 101 ms, run place free
ok
test throwaway_a_statement_that_ignores_cancel_is_ended_by_the_server_timeout ... started, time limit 8 s, no connection left for a cancel
seen active after 103 ms
dropped
still active 3001 ms after the drop, run place held
gone after 6924 ms, run place free
ok
test throwaway_the_time_limit_stops_a_long_statement ... started, time limit 3 s
seen active after 104 ms
time limit error after 3008 ms
gone after 0 ms, run place free
ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.26s
```

## Per case

| Case | Result | What it shows |
|---|---|---|
| The app drops the call | PASS | Statement gone 101 ms after the drop, run place free |
| The time limit (3 s) ends | PASS | Time limit error at 3008 ms; statement already gone at the first check |
| No cancel can be sent (account has no free connection) | PASS | Still active 3 s after the drop with the run place held; gone 6924 ms after the drop, about the 8 s time limit counted from the start |

In the third case a dropped call does **not** stop the statement at once. It runs on until the server's own time
limit ends it, and it keeps its run place until then.

## Container

- Memory during the run (one sample): 87.98 MiB of 256 MiB, CPU 86.84%.
- After the run: container stopped and removed (0 `dbsc-throwaway` containers), volume count 18 before and 18 after.
