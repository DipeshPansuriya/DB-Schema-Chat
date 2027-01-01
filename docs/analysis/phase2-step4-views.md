# Phase 2 step 4: virtual views, measured

2026-12-31, database builder. Harness change and measurement. No Rust, `models.json`, PLAN or views file change. Results only; nothing was acted on.

Commit measured: `ff4b9de`. Standard `qwen35-2b` is sent tables as `strict`, Light `qwen25coder-15b` as `wide`.

**Result: with views 15 of 68 right, without views 20 of 68.** Standard: `shop` 3 with, 4 without; easy 4 with, 6 without. Light: `shop` 2 with, 3 without; easy 6 with, 7 without. **The step 4 accept rule is not met.**

## Harness change

`samples/model_test.py` only, commit `0b31b40`. No new dependency.

- In question runs and `--check-references`, a sample database with a `views.json` gets each view saved and confirmed through `PUT .../views/{name}`. A refused view stops the run and prints the app's reason.
- `--no-views` saves none.
- `add_details` skips `views` and `modelSql`.
- The run file records `views` on or off and, per database, the SHA-256 of the views file, the view names and each check time.
- Each answer records `views_sent`, `through_view` and, when true, `model_sql` (what the model wrote; `sql` is what ran).

Two limits of the change:

- Views are saved in PostgreSQL workspaces only. The files are written for PostgreSQL. SQL Server was not tried with them (**UNVERIFIED**).
- `--check-engine`, `--record-prompts`, `--http-parity` and `--store-compat` save no views, so they compare as before.

## Proof before the model runs

`./model-test.command --check-references` at HEAD `0b31b40` (the app code is that of `ff4b9de`; the later commit changes only the harness). Exit 0. **12 of 12 views accepted. Slowest check 0.03 s.**

```
View shop v_sales_lines: accepted, checked in 0.02 s
View bigshop v_sales_lines: accepted, checked in 0.03 s
View bigshop v_archived_sales_lines: accepted, checked in 0.02 s
View bigshop v_shipments: accepted, checked in 0.02 s
View bigshop v_return_lines: accepted, checked in 0.03 s
View bigshop v_invoice_balances: accepted, checked in 0.03 s
View bigshop v_purchase_lines: accepted, checked in 0.03 s
View bigshop v_stock_levels: accepted, checked in 0.02 s
View bigshop v_employees: accepted, checked in 0.02 s
View bigshop v_ledger_lines: accepted, checked in 0.02 s
View bigshop v_support_tickets: accepted, checked in 0.02 s
View bigshop v_product_prices: accepted, checked in 0.02 s
```

Reference queries: `shop` 11 of 11 (PostgreSQL and SQL Server), easy 22 of 22, hard 32 of 36 (four recursive queries blocked, as before).

SHA-256: bigshop `6db5f2f5f9c52e2184aeeef6729adabadbb2f9e0e6d19c7243e0e56f27a68df0`, shop `bd740eb4df06adf888ac01f9b5765d2991ea1f950d72f4c887ffd1c7fe0e1a3c`.

## Commands, settings, time

```
./model-test.command --check-references
./model-test.command qwen25coder-15b --set shop --limit 1 --max-output 512 --commit ff4b9de      # smoke, result files deleted
./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit ff4b9de
./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit ff4b9de --no-views
```

No repair flag. Both run files say `max_repairs` 0 and no answer used a repair. CPU only, GPU layers 0, 4 threads, context 8192, temperature 0, thinking off, max output 512, value sharing on, time limit 180 s. Nothing installed or pulled. No reseed.

| Run | Time | Exit | Load before | Load after | `cargo`/`rustc` before, after |
|---|---|---|---|---|---|
| check | 03:02:47 to 03:03:02 | 0 | 1.97, 3.01, 3.24 | 2.56, 3.09, 3.26 | 0/0, 0/0 |
| smoke | 03:03:08 to 03:03:21 | 0 | 2.46, 3.05, 3.25 | 2.76, 3.10, 3.26 | 0/0, 0/0 |
| with views | 03:03:26 to 03:10:15 | 0 | 2.62, 3.06, 3.25 | 6.07, 5.40, 4.36 | 0/0, 0/0 |
| without | 03:10:25 to 03:18:00 | 0 | 5.60, 5.32, 4.35 | 6.07, 5.82, 4.98 | 0/0, 0/0 |

The process count was not taken during a run. The Light model was still loaded at the start of both runs (note in the run files). PostgreSQL answered every time; no answer ended in a database timeout.

## Results

"Refused" is the guard. "Failed" is cut off, unreadable, timeout or too big. "Should ask" is a question that should have been asked back and was not. No answer asked, asked for clarification or said "cannot".

| Run | Model | Set | Right | Wrong rows | Refused | DB error | Failed | Should ask | Median s | Median prompt tokens | Largest | Median tables | Sent a view | Ran through a view | Right through a view |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| with | Standard | `shop` | 3 of 12 | 5 | 0 | 2 | 0 | 2 | 3.15 | 552 | 636 | 0 | 11 | 11 | 2 |
| without | Standard | `shop` | 4 of 12 | 0 | 3 | 4 | 0 | 1 | 4.0 | 636 | 650 | 6 | 0 | 0 | 0 |
| with | Light | `shop` | 2 of 12 | 5 | 3 | 0 | 0 | 2 | 0.7 | 530 | 606 | 0 | 11 | 11 | 1 |
| without | Light | `shop` | 3 of 12 | 2 | 6 | 1 | 0 | 0 | 0.95 | 606 | 620 | 6 | 0 | 0 | 0 |
| with | Standard | easy | 4 of 22 | 10 | 4 | 4 | 0 | 0 | 8.8 | 1,941 | 2,507 | 8.5 | 22 | 11 | 1 |
| without | Standard | easy | 6 of 22 | 5 | 3 | 8 | 0 | 0 | 6.35 | 1,426 | 1,880 | 9.5 | 0 | 0 | 0 |
| with | Light | easy | 6 of 22 | 8 | 7 | 1 | 0 | 0 | 8.9 | 2,288 | 2,590 | 13 | 22 | 10 | 2 |
| without | Light | easy | 7 of 22 | 9 | 5 | 1 | 0 | 0 | 11.0 | 2,504 | 2,535 | 24 | 0 | 0 | 0 |

Answers through a view: Standard 22 (3 right), Light 21 (3 right).

**Views only, no table.** When the chosen views cover the question's words, only views are sent (table count 0). This happened on 11 of 12 `shop` questions and 8 of 22 easy questions, for both models. On those answers:

| Set | Model | Right with views only | Right without views, same questions |
|---|---|---|---|
| `shop` (11) | Standard | 2 | 3 |
| `shop` (11) | Light | 1 | 2 |
| easy (8) | Standard | 0 | 0 |
| easy (8) | Light | 2 | 1 |

## `--no-views` against the `4d3ab77` run

Run `031025` against `022934`: same outcome **68 of 68**, same SQL text **68 of 68**. No id differs. So step 4 changes nothing when no view exists.

## Ids that changed between without and with views

### Standard: 3 gained, 6 lost

| Id | Change | Reason from the raw SQL |
|---|---|---|
| `shop` Q4 | database error to right | used the view and got the join and the sales formula right |
| `shop` Q6 | database error to right | used the view; segment and value are ready columns |
| easy E2 | wrong to right | used `v_employees` and filtered `employment_status = 'Employed'` |
| `shop` Q1 | right to wrong | only the view was sent; counted sold lines per city, not customers |
| `shop` Q3 | right to wrong | only the view was sent; counted sold lines per category, not products |
| `shop` Q7 | right to wrong | used the view, which leaves out cancelled and returned orders; counted lines |
| easy E17 | right to wrong | ignored the views (none has credit limit); left out `is_del = 'N'` |
| easy E21 | right to database error | ignored the views; used the view column name `received_quantity` on `grn_ln` |
| easy E22 | right to refused | ignored the views; used alias `c` without defining it |

### Light: 3 gained, 5 lost

| Id | Change | Reason from the raw SQL |
|---|---|---|
| `shop` Q4 | refused to right | used the view and got the join right |
| easy E14 | refused to right | used `v_support_tickets` with a correct date range |
| easy E15 | wrong to right | used `v_support_tickets`; status names are ready |
| `shop` Q1 | right to wrong | only the view was sent; added a "last month" filter and counted lines |
| `shop` Q3 | right to wrong | only the view was sent; counted lines, not products |
| easy E2 | right to wrong | used `v_employees` but also asked `leaving_date` to be today, with `leaving_date IS NULL` |
| easy E12 | right to refused | ignored the views; used the view column name `product_name` on `prd_mst` |
| easy E19 | right to wrong | used `v_purchase_lines`; counted lines, not purchase orders |

### Not right in both runs, but a different outcome

| Model | Id | Without to with | Reason |
|---|---|---|---|
| Standard | `shop` Q2 | refused to DB error | used the view; invented column `v_order_status` |
| Standard | `shop` Q5 | refused to wrong | used the view; gave `product_id`, not the name |
| Standard | `shop` Q8 | DB error to wrong | used the view; subtracted the dates the wrong way round |
| Standard | `shop` Q11 | DB error to should ask | used the view; ranked single lines |
| Standard | `shop` Q12 | refused to DB error | used the view; invented column `v_product_name` |
| Standard | E1 | DB error to wrong | used `v_invoice_balances`; counted invoices as customers |
| Standard | E3 | DB error to wrong | used `v_product_prices`; grouped by product name, not brand |
| Standard | E5 | DB error to refused | ignored the views; quoted alias `'YYYY-MM'` could not be read |
| Standard | E6 | DB error to refused | used two views; named an alias that does not exist (`v_shipment`) |
| Standard | E7 | refused to wrong | used two views joined; counted lines |
| Standard | E11 | refused to wrong | ignored the views; did not leave out people who left |
| Standard | E12 | refused to wrong | used `v_stock_levels`; did not sum per product |
| Standard | E20 | DB error to refused | ignored the views; alias `total_received INR` could not be read |
| Light | `shop` Q6 | refused to wrong | used the view; added a "last month" filter |
| Light | `shop` Q10 | refused to should ask | used the view; SQL is valid but should have asked which date |
| Light | `shop` Q11 | DB error to should ask | used the view; added a "last month" filter and ranked lines |
| Light | E1 | refused to wrong | used `v_sales_lines`; counted lines as customers |
| Light | E3 | wrong to refused | used a view; invented view `v_product_categories` |
| Light | E5 | wrong to DB error | ignored the views; invented column `o_sts_cd` |
| Light | E7 | DB error to wrong | used `v_sales_lines`; counted lines |
| Light | E11 | wrong to refused | ignored the views; used the view column name `hire_date` on `emp_mst` |
| Light | E13 | refused to wrong | ignored the views; filtered one day, not the year |
| Light | E20 | wrong to refused | ignored the views; asked `pay_alloc` for `mode_cd` |
| Light | E22 | wrong to refused | ignored the views; used `order_id`, a view column name, on `ord_hdr` |

## Refusals and database errors through a view

10 of 43. No accepted view failed at question time: each error is in what the model wrote around the view.

| Model | Id | Outcome | Reason |
|---|---|---|---|
| Standard | `shop` Q2 | DB error | column `v_order_status` does not exist |
| Standard | `shop` Q12 | DB error | column `v_product_name` does not exist (no right answer exists; should say cannot) |
| Standard | E6 | refused | `v_shipment.order_status` is not a known column |
| Standard | E10 | DB error | column `emp_name` does not exist (the view says `employee_name`) |
| Standard | E19 | DB error | column `quarter` does not exist (`EXTRACT` without `FROM`) |
| Light | `shop` Q5 | refused | table `v_products` is not in this workspace (invented) |
| Light | `shop` Q8 | refused | function `datediff` is not allowed |
| Light | `shop` Q12 | refused | table `v_products` is not in this workspace (invented) |
| Light | E3 | refused | table `v_product_categories` is not in this workspace (invented) |
| Light | E10 | refused | `e.emp_name` is not a known column |

## Wrong answers through a view

23 answers had wrong rows through a view. Another 4 are "should ask" (`shop` Q10 and Q11, both models). Each answer is counted once, by its main cause.

| Cause | Count | Answers |
|---|---|---|
| 1. A view has one row per line. The model counted rows when the question counts a thing (customers, products, orders, suppliers) | 13 | Standard Q1, Q3, Q7, E1, E7, E18; Light Q1, Q3, Q7, E1, E7, E18, E19 |
| 2. A filter the model added or got wrong ("last month", one day, open tickets only) | 4 | Light Q6, E2, E6; Standard E14 |
| 3. Wrong column or grouping level (id for name, product for brand, extra group, no sum) | 4 | Standard Q5, E3, E12, E15 |
| Other: the view's status list is too narrow (Light `shop` Q2); dates subtracted the wrong way (Standard `shop` Q8) | 2 | |

Also seen inside cause 1: `v_sales_lines` leaves out cancelled orders, and on `shop` returned orders too. A question that says "every status" cannot be answered from it (`shop` Q2 and Q7, easy E6 and E22).

## Accept rule of step 4, applied literally

| Condition | Measured | Result |
|---|---|---|
| On easy, the default model (Light) with views at least 2 above without | 6 with, 7 without | **not met** |
| 11.2: with views not more than 1 below without, Standard `shop` | 3, 4 | met |
| 11.2: same, Light `shop` | 2, 3 | met |
| 11.2: same, Standard easy | 4, 6 | **not met** |
| 11.2: same, Light easy | 6, 7 | met |
| 11.2: `--no-views` not more than 1 below the `4d3ab77` run | identical | met |

**The accept rule is not met.** The plan's text for that case: `MAX_VIEWS` is set to 0 in one commit, the screen is not built, report to the coordinator. Nothing was changed here.

## `shop` and the 11.4 trigger ("after step 2"), with-views run

A model under 4 of 12 on `shop` or under 6 of 22 on easy.

| Model | `shop` with | `shop` without | easy with | Trigger |
|---|---|---|---|---|
| Standard | 3 | 4 | 4 | **fires** (both under) |
| Light | 2 | 3 | 6 | **fires** (`shop` under) |

Light does not reach 4 of 12 on `shop` (2 with views).

## Result files and state

- With views: `local-models-run-20261231-030327-shop-bigshop-easy-o512.json` and `.md`
- Without: `local-models-run-20261231-031025-shop-bigshop-easy-o512.json` and `.md`

After the runs: no `dbsc-app`, `cargo` or `rustc` process, nothing listening on port 5092, no `dbsc-model-test-*` temp folder, one worktree, one branch. The builds used the shared `target/`. The untracked ADR draft was not touched. **The measurement window is closed.**
