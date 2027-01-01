# The automatic retry and the starter questions, measured

Measured on 2027-01-01 at app commit `04e5b9f`, for tasks E4 (with E5) and E1 of [PLAN.md 16.5](../PLAN.md#165-tasks).

Light is `qwen2.5-coder:1.5b`, Standard is `qwen3.5:2b-q4_K_M`.

## Answer first

- **Keep the default at 0 repairs, on the demo too.** Over 164 question runs, 1 repair gave the same number of right answers (26) and more wrong rows (40 against 33). The [rule](../PLAN.md#163-design-decisions) (point 3) asks for more right answers, so it is not met.
- The retry was used on 101 runs. It ended right on 3 (one of these was already right without it), with wrong rows on 8.
- It costs time: 55% more in total. A retried question often takes twice as long or more.
- The `TOP` line for SQL Server recovered none of the 5 `LIMIT` refusals.
- Starter questions: **keep all three shapes.** None fails in most runs. The one clear weak spot is "10 newest rows" with Light on SQL Server (0 of 2, `LIMIT`).

## Part A: 0 repairs against 1 repair

Connected mode. "Blocked" is refused by the SQL check. "Other" is a question that should have been asked back and was not, or an unusable reply.

| Set | Model | Repairs | Right | Wrong rows | Database error | Blocked | Other |
|---|---|---|---|---|---|---|---|
| `shop` PostgreSQL (12) | Light | 0 | 4 | 1 | 2 | 5 | 0 |
| | Light | 1 | 4 | 1 | 2 | 5 | 0 |
| | Standard | 0 | 4 | 0 | 4 | 4 | 0 |
| | Standard | 1 | 4 | 2 | 4 | 2 | 0 |
| `shop` SQL Server (12) | Light | 0 | 4 | 2 | 1 | 5 | 0 |
| | Light | 1 | 4 | 2 | 3 | 3 | 0 |
| | Standard | 0 | 3 | 2 | 6 | 1 | 0 |
| | Standard | 1 | 4 | 3 | 4 | 0 | 1 |
| `bigshop` easy (22) | Light | 0 | 6 | 10 | 2 | 4 | 0 |
| | Light | 1 | 6 | 10 | 2 | 4 | 0 |
| | Standard | 0 | 5 | 7 | 6 | 3 | 1 |
| | Standard | 1 | 4 | 10 | 5 | 2 | 1 |
| `bigshop` hard (36) | Light | 0 | 0 | 7 | 7 | 19 | 3 |
| | Light | 1 | 0 | 7 | 7 | 17 | 5 |
| | Standard | 0 | 0 | 4 | 10 | 20 | 2 |
| | Standard | 1 | 0 | 5 | 8 | 20 | 3 |
| **All** | both | 0 | **26** | **33** | 38 | 61 | 6 |
| **All** | both | 1 | **26** | **40** | 35 | 53 | 10 |

### What the retried questions ended as

Only the questions where a second call was made, in the 1-repair runs.

| Set | Model | Retried | Right | Wrong rows | Still failed | Other |
|---|---|---|---|---|---|---|
| `shop` PostgreSQL | Light | 7 | 0 | 0 | 7 | 0 |
| | Standard | 8 | 0 | 2 | 6 | 0 |
| `shop` SQL Server | Light | 6 | 0 | 0 | 6 | 0 |
| | Standard | 7 | 1 | 1 | 4 | 1 |
| `bigshop` easy | Light | 6 | 0 | 0 | 6 | 0 |
| | Standard | 12 | 2 | 3 | 7 | 0 |
| `bigshop` hard | Light | 25 | 0 | 0 | 24 | 1 |
| | Standard | 30 | 0 | 2 | 28 | 0 |
| **All** | both | **101** | **3** | **8** | **88** | **2** |

In plain words:

- Light gained nothing. It mostly repeats the same mistake.
- Standard sometimes changes its query into one that runs. Most of those give wrong rows, which look like an answer. Before the retry the person saw that it had failed.
- Even if only the retried questions are counted, wrong rows rise by more (8) than right answers (at most 3).

### Why a right answer can be lost

A retry happens only after a failure, but some questions that were not retried still got different SQL in the two runs. Example: `bigshop` easy E22, Standard, was right with 0 and wrong with 1, with no retry on it. E13 was right with 0; in the other run its first answer failed. The 0-repair numbers are the same as in [the earlier connected run](local-models-no-connection.md), set by set. A likely cause is that the extra calls change what the engine holds from earlier prompts. This was not proven. So read a difference of one or two answers in the first table as noise. The second table does not depend on a comparison between runs.

### `LIMIT` on SQL Server (E5)

Light wrote `LIMIT` on 5 of the 12 SQL Server questions (Q5, Q6, Q10, Q11, Q12). With 1 repair, and the line that says to use `TOP`:

- Q5, Q10, Q11 wrote `LIMIT` again and were refused again.
- Q6, Q12 dropped `LIMIT` without using `TOP`, and then named a column that does not exist.

None ended right. Standard wrote no `LIMIT` that was refused. A retry without the line was not measured, so this does not show whether the line changes anything; it shows that it did not give a right answer.

### Time

Seconds per question on this Mac (4 threads).

| Set | Model | Total 0 / 1 | Median 0 / 1 | Worst 0 / 1 |
|---|---|---|---|---|
| `shop` PostgreSQL | Light | 12 / 27 | 0.9 / 2.5 | 2.5 / 3.9 |
| | Standard | 51 / 90 | 4.3 / 8.7 | 5.5 / 10.9 |
| `shop` SQL Server | Light | 14 / 28 | 1.1 / 2.5 | 2.7 / 5.0 |
| | Standard | 53 / 89 | 4.2 / 7.9 | 7.0 / 13.7 |
| `bigshop` easy | Light | 208 / 214 | 10.0 / 9.5 | 10.7 / 13.6 |
| | Standard | 149 / 220 | 6.5 / 9.5 | 14.5 / 15.7 |
| `bigshop` hard | Light | 362 / 539 | 10.7 / 16.2 | 12.7 / 23.9 |
| | Standard | 334 / 623 | 8.8 / 16.6 | 16.1 / 31.8 |

### The demo's 120 s limit (ESTIMATE, for another machine)

Nothing here was run on the demo or on 1 CPU. [hosted-memory.md](hosted-memory.md#speed-on-1-cpu-of-a-shared-x86-server-estimate) estimates 1 shared CPU from a 1 thread run and an assumed slower core; together that is about 7 to 17 times the times above. The limit is for each model call. Call time here is the average of a question's calls.

| 1-repair runs, times x | 7 | 17 |
|---|---|---|
| Questions with a call over 120 s, `shop` (both databases) | 0 of 48 | 0 of 48 |
| Questions with a call over 120 s, `bigshop` easy | 0 of 44 | 19 of 44 |
| Questions with a call over 120 s, `bigshop` hard | 1 of 72 | 59 of 72 |
| Questions with a total wait over 120 s, `shop` (both databases) | 0 of 48 | 15 of 48 (all retried, all Standard) |

A large schema is slow because of the first call, with or without a retry. On `shop` the retry does not break the limit, but for Standard it could make the person wait more than two minutes.

## Recommendation

1. **Default stays 0.** No code change.
2. **The demo stays at 0 too.** It is the slowest machine and gains the least.
3. The setting stays for those who want it. A stronger model may gain from it; that was not measured here.
4. The `TOP` line does no visible good with these models. It is sent only when repairs are on. The owner may keep or drop it; there is no number that asks for either.

## Part B: the starter questions

The questions were made by the screen's own `starterMade()` in `web/starters.js`, run on the stored tables of `shop`. It makes 9 questions for each database (6 row counts, 1 count per value, 2 newest rows), fewer than the limit of 12 set for this test, so all were asked. The screen shows the first 6. Both models, connected, 0 repairs.

**Rule for "right"** (there is no reference SQL, each answer was read):

- Row count: counts all rows of the named table, no filter, and gives the number the seed script makes.
- Count per value: groups by the named column of the named table, no filter, and the counts match the seed script.
- Newest rows: reads the named table, sorted by the named date column, newest first, 10 rows, no filter. Which rows come first among equal dates does not matter.

| Shape | PostgreSQL Light | PostgreSQL Standard | SQL Server Light | SQL Server Standard | All |
|---|---|---|---|---|---|
| How many rows are in T? | 6 of 6 | 6 of 6 | 6 of 6 | 6 of 6 | **24 of 24** |
| How many rows of T for each C? | 1 of 1 | 1 of 1 | 1 of 1 | 0 of 1 | **3 of 4** |
| 10 newest rows of T by C | 2 of 2 | 2 of 2 | 0 of 2 | 2 of 2 | **6 of 8** |
| Of the first 6, as the screen shows them | 6 of 6 | 6 of 6 | 4 of 6 | 5 of 6 | |

The failures:

- Light, SQL Server, both "newest" questions: `LIMIT 10`, refused. A retry is not likely to help (see above); it was not run for these.
- Standard, SQL Server, "for each `sts`": grouped by the wrong columns, database error.

**No shape is to be dropped.** The last two shapes rest on 1 and 2 questions for each model and database, so they say little. If the "newest" shape should work for Light on SQL Server, the fix is in the model's `LIMIT` habit, not in the question.

## How it was run

- `./model-test.command qwen25coder-15b qwen35-2b --set <sets> --max-output 512 --no-views --commit 04e5b9f --max-repairs 0` and again with `1`. Sets: `shop,shop-sqlserver,bigshop-easy`, then `bigshop-hard --stop-after-zero 0`.
- Starter questions: `--set shop-starters,shop-sqlserver-starters --max-repairs 0`. These two sets are new in `samples/model_test.py`.
- CPU settings (4 threads, no GPU layers asked), context 8192, temperature 0, Share data values on, no saved views, 180 s for a question.
- One run at a time. Cargo processes were sampled every 5 s. One build ran for about 15 s during the hard run with 1 repair, at the start of Standard's first question (J1); it may have slowed that one answer. It is not the worst time of its set, so the run was not repeated.

## Not measured

- The demo machine, 1 CPU, and Linux.
- 2 or 3 repairs. Cloud models. A workspace without a connection (it has no repair after a database error).
- A retry without the `TOP` line.
- One run for each model, set and setting.

## Run files

| Run | File |
|---|---|
| 0 repairs: `shop`, SQL Server, `bigshop` easy | [local-models-run-20270101-123141-shop-shop-sqlserver-bigshop-easy-o512.md](local-models-run-20270101-123141-shop-shop-sqlserver-bigshop-easy-o512.md) |
| 1 repair: the same sets | [local-models-run-20270101-124715-shop-shop-sqlserver-bigshop-easy-o512.md](local-models-run-20270101-124715-shop-shop-sqlserver-bigshop-easy-o512.md) |
| 0 repairs: `bigshop` hard | [local-models-run-20270101-125922-bigshop-hard-o512.md](local-models-run-20270101-125922-bigshop-hard-o512.md) |
| 1 repair: `bigshop` hard | [local-models-run-20270101-131425-bigshop-hard-o512.md](local-models-run-20270101-131425-bigshop-hard-o512.md) |
| Starter questions | [local-models-run-20270101-133423-shop-starters-shop-sqlserver-starters-o512.md](local-models-run-20270101-133423-shop-starters-shop-sqlserver-starters-o512.md) |

The SQL of every answer is in the `.json` file beside each one.
