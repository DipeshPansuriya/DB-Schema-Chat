# Workspace without a connection: measured against a connected one

Measured on 2027-01-01, as [ADR 0006](../adr/0006-workspace-without-connection.md#8-measurement) section 8 sets it out.

## Result

**PostgreSQL: taking the connection away cost no right answers in any set, with either model.** On [SQL Server](#sql-server) Light lost one of 12. Both ways are weak: about 10 of 34 simple questions right, none of 36 complex ones.

Light is `qwen2.5-coder:1.5b`, Standard is `qwen3.5:2b-q4_K_M`. "Connected" is without saved views, because a workspace from a file cannot save them.

| Set | Model | Mode | Right | Wrong rows | Database error | Blocked | Other |
|---|---|---|---|---|---|---|---|
| `shop` (12) | Light | connected | 4 | 1 | 2 | 5 | 0 |
| `shop` (12) | Light | no connection | 4 | 1 | 2 | 5 | 0 |
| `shop` (12) | Standard | connected | 4 | 0 | 4 | 4 | 0 |
| `shop` (12) | Standard | no connection | 4 | 2 | 3 | 3 | 0 |
| `bigshop` easy (22) | Light | connected | 6 | 10 | 2 | 4 | 0 |
| `bigshop` easy (22) | Light | no connection | 6 | 10 | 2 | 4 | 0 |
| `bigshop` easy (22) | Standard | connected | 5 | 7 | 6 | 3 | 1 no usable answer |
| `bigshop` easy (22) | Standard | no connection | 5 | 7 | 6 | 3 | 1 no usable answer |
| `bigshop` hard (36) | Light | connected | 0 | 7 | 7 | 19 | 3 did not ask back |
| `bigshop` hard (36) | Light | no connection | 0 | 6 | 8 | 19 | 3 did not ask back |
| `bigshop` hard (36) | Standard | connected | 0 | 4 | 10 | 20 | 2 did not ask back |
| `bigshop` hard (36) | Standard | no connection | 0 | 4 | 10 | 20 | 2 did not ask back |

Simple questions together (34): Light 10, Standard 9, the same in both modes.

## How good a draft is

Without a connection, every answer that the guard accepts is a draft that the person runs. Of those drafts, this many would have run and given the right rows:

| Set | Light | Standard |
|---|---|---|
| `shop` | 4 of 7 | 4 of 9 |
| `bigshop` easy | 6 of 18 | 5 of 18 |
| `bigshop` hard | 0 of 17 | 0 of 16 |

A draft that runs is often still wrong: "Wrong rows" looks like an answer.

## Why answers fail

The failures are the same in both modes, so they are not caused by the missing connection.

- **Invented or misplaced columns**, the most common. Standard, `shop` Q2 ("How many orders are there in each status?") writes `o.sts` and never declares `o`, so the guard blocks it.
- **Right tables, wrong grouping or filter.** Light, easy E14 ("How many support tickets were opened in 2026 at each priority?") also groups by ticket number, so it returns the wrong rows.
- **Another database's functions.** Light, `shop` Q8 (days between order and ship date) uses `datediff`, which the guard does not allow.

**The one difference between the modes.** A live read includes the view `v_order_total` of `shop`; a schema file does not carry views. With it gone, Standard's Q6 and Q8 run and return wrong rows where they were stopped before. The prompts for `bigshop` easy are identical in both modes, and so is every SQL of the 58 `bigshop` questions.

**A draft is the model's text, not the text the app would run.** With a connection the app runs the guard's own rewrite of the statement. In one case (Light, hard W3) the rewrite ran when connected, and the text shown, run as it is, fails: `function date_trunc(unknown, unknown) is not unique`. It was wrong either way, but a draft can fail where a connected run of the same answer would not.

## How it was run

- `./model-test.command qwen25coder-15b qwen35-2b --set all --max-output 512`, once with `--no-views` and once with `--no-connection`. The hard set stops after 12 questions with none right, so it was run again on its own with `--set bigshop-hard --stop-after-zero 0`. The table takes the hard set from these full runs.
- CPU settings (4 threads, no GPU layers), context 8192, no repair attempts (the app's own default), Share data values on, 180 s per question.
- Without a connection the test ran each draft itself, as the read-only account, in a read-only transaction with the time and row limit of a run.
- Prompts were recorded both ways against a stub engine. They differ only by the view `v_order_total` in `shop`, and on SQL Server also by the table comments, which the reader does not take from a file.
- No question timed out, and none was asked twice within a run.

## Limits

- One run per model, set and mode, on one Mac.
- Timings are not comparable between runs: another build ran on the machine during the hard runs. Ollama also reported a few per cent of the model on the GPU although no layers were asked for.
- The hard run without a connection was made at commit `0318c6d`, the other runs at `51d7368`. The commits between change packages and the Word file reader, not prompts or the guard, and the model wrote the same SQL for all 72 hard answers.
- The repair step after a database error exists only with a connection. It was off in all runs, so this comparison says nothing about it.
- The connected numbers here have no saved views. Earlier published runs had them.
- SQL Server is in its [own part](#sql-server). Comparing its file reader with a live read was not repeated for this note.

## SQL Server

The 12 `shop` questions on the SQL Server sample, with the schema file `samples/schema-only/shop-sqlserver.schema.sql` for the mode without a connection.

| Set | Model | Mode | Right | Wrong rows | Database error | Blocked | Other |
|---|---|---|---|---|---|---|---|
| `shop-sqlserver` (12) | Light | connected | 4 | 2 | 1 | 5 | 0 |
| `shop-sqlserver` (12) | Light | no connection | 3 | 2 | 2 | 5 | 0 |
| `shop-sqlserver` (12) | Standard | connected | 3 | 2 | 6 | 1 | 0 |
| `shop-sqlserver` (12) | Standard | no connection | 3 | 0 | 5 | 3 | 1 no usable answer |

**What it means.** Both models are weak on SQL Server with or without a connection: 3 or 4 right of 12. Without a connection Light lost one right answer (Q8): it added `LIMIT`, which SQL Server does not have, so the guard blocked it; Standard got the same three questions right in both modes. All of Light's blocked answers, in both modes, are `LIMIT`.

Without a connection, 3 of the 7 Light drafts and 3 of the 8 Standard drafts that the guard accepted gave the right rows.

**How it was run.** `./model-test.command qwen25coder-15b qwen35-2b --set shop-sqlserver --max-output 512 --commit 3795330`, once with `--no-views` and once with `--no-connection`, with the same settings as above. The set `shop-sqlserver` is new in the test (commit `aa1ea3e`) and is not part of `--set all`. SQL Server has no read-only transaction, so the test runs a draft signed in as the read-only account, which may only `SELECT`, in a transaction that is rolled back, with the same time and row limit. All 11 reference queries score "right" through this step.

**Not measured.** There is no large (`bigshop`) sample for SQL Server, so nothing like the easy and hard sets. The prompts of the two modes were not compared again; they differ by the view `v_order_total` and the table comments, and which of the two changed Light's Q8 answer was not isolated. One run per model and mode.

## Files

| Run | File |
|---|---|
| Connected, all sets | [local-models-run-20270101-081404-all-o512.md](local-models-run-20270101-081404-all-o512.md) |
| No connection, all sets | [local-models-run-20270101-082549-noconn-all-o512.md](local-models-run-20270101-082549-noconn-all-o512.md) |
| Connected, full hard set | [local-models-run-20270101-083814-bigshop-hard-o512.md](local-models-run-20270101-083814-bigshop-hard-o512.md) |
| No connection, full hard set | [local-models-run-20270101-085556-noconn-bigshop-hard-o512.md](local-models-run-20270101-085556-noconn-bigshop-hard-o512.md) |
| SQL Server, connected | [local-models-run-20270101-104440-shop-sqlserver-o512.md](local-models-run-20270101-104440-shop-sqlserver-o512.md) |
| SQL Server, no connection | [local-models-run-20270101-104600-noconn-shop-sqlserver-o512.md](local-models-run-20270101-104600-noconn-shop-sqlserver-o512.md) |
