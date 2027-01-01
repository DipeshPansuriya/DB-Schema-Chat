# Guard fixes B1 and B2: what the two small models answer

2026-12-31. Measurement and report only. No code, `models.json`, PLAN, harness or views file was changed.

**Result:** B1 (guard) changed no answer. The removed prompt line cost 3 right answers (20 to 17 of 68), and 11.2 does not hold for that step. B2 changed no answer. No answer was refused by weight.

**The machine was busy** (builders were editing and compiling; load averages 7 to 42). Seconds are not comparable with earlier reports. Every run used `--commit`, so unfinished edits in the working tree were not built.

## Commands

| Command | Time | Load averages before / after | `cargo` / `rustc` before, after | Exit |
|---|---|---|---|---|
| `./model-test.command qwen25coder-15b --set shop --limit 1 --max-output 512 --commit 5e22434` | 06:18:17 to 06:18:51 | 16.40 11.31 7.37 / 22.47 13.35 8.27 | 1 / 0, then 1 / 0 | 0 |
| `./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit 5e22434` | 06:18:55 to 06:33:16 | 21.95 13.40 8.31 / 34.60 41.63 29.35 | 1 / 0, then 2 / 0 | 0 |
| `./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit ed50929` | 06:33:24 to 06:47:47 | 33.11 41.21 29.27 / 35.56 39.21 35.06 | 2 / 0, then 0 / 0 | 0 |
| `./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit eef454a` | 06:47:53 to 07:01:22 | 35.27 39.09 35.04 / 28.48 29.89 32.02 | 0 / 0, then 0 / 0 | 0 |
| `./model-test.command --check-references --commit eef454a` | 07:01:30 to 07:02:09 | 26.92 29.54 31.88 / 21.14 27.78 31.13 | 0 / 0, then 0 / 0 | 0 |
| `./model-test.command --check-saved --commit eef454a` | 07:02:09 to 07:02:29 | 21.14 27.78 31.13 / 20.28 27.19 30.84 | 0 / 0, then 0 / 0 | 0 |

The smoke (1 question, correct) has had its two result files deleted. It left the Light model loaded when run 1 started. Settings of runs 1 to 3 are the same as run `050832` (CPU, 4 threads, context 8192, longest answer 512, temperature 0, repairs 0), with the same views and model digests. No `--no-views`, no repair flag, no `--reseed`, no reload.

Run files: `local-models-run-20261231-061856-*`, `-063324-*`, `-064754-*` (`.md` and `.json`).

No run needed a repeat: no answer failed with a timeout, busy or connection error. The database errors in the tables are PostgreSQL rejecting the model's SQL (unknown column, ambiguous column, wrong type).

## Run 1, `5e22434` (B1, guard weighs; prompt unchanged)

| Model | Set | Right | Wrong rows | Refused | Database error | Failed | Should have asked, did not | Median s |
|---|---|---|---|---|---|---|---|---|
| Standard | `shop`, 12 | 4 | 0 | 3 | 4 | 0 | 1 | 5.9 |
| Standard | `bigshop-easy`, 22 | 6 | 5 | 3 | 8 | 0 | 0 | 9.1 |
| Light | `shop`, 12 | 3 | 2 | 6 | 1 | 0 | 0 | 1.5 |
| Light | `bigshop-easy`, 22 | 7 | 9 | 5 | 1 | 0 | 0 | 21.5 |

Total right: **20 of 68**.

Against run `050832` (`2f1bd19`): **68 of 68 have the same outcome and the same SQL**. 0 changed outcome. 0 have the same outcome with another SQL text.

11.2, literally (no model on no set more than 1 below the run before): **holds**.

| Model | Set | Before | Now | 11.2 |
|---|---|---|---|---|
| Standard | `shop` | 4 | 4 | holds |
| Standard | `bigshop-easy` | 6 | 6 | holds |
| Light | `shop` | 3 | 3 | holds |
| Light | `bigshop-easy` | 7 | 7 | holds |

## Run 2, `ed50929` (one rule line removed from the prompt)

| Model | Set | Right | Wrong rows | Refused | Database error | Failed | Should have asked, did not | Median s |
|---|---|---|---|---|---|---|---|---|
| Standard | `shop`, 12 | 3 | 3 | 2 | 4 | 0 | 0 | 7.0 |
| Standard | `bigshop-easy`, 22 | 4 | 8 | 2 | 8 | 0 | 0 | 11.6 |
| Light | `shop`, 12 | 4 | 1 | 5 | 2 | 0 | 0 | 1.1 |
| Light | `bigshop-easy`, 22 | 6 | 10 | 5 | 1 | 0 | 0 | 19.9 |

Total right: **17 of 68**.

Against run 1: **27 of 68 have the same outcome and the same SQL**. 15 changed outcome. 26 have the same outcome with another SQL text.

11.2, literally (no model on no set more than 1 below the run before): **does not hold**.

| Model | Set | Before | Now | 11.2 |
|---|---|---|---|---|
| Standard | `shop` | 4 | 3 | holds |
| Standard | `bigshop-easy` | 6 | 4 | **does not hold** |
| Light | `shop` | 3 | 4 | holds |
| Light | `bigshop-easy` | 7 | 6 | holds |

### Answers that changed outcome

**Standard, `shop` Q4: db_error to wrong.** Reason: another SQL written by the model: joins `ord_ln`, so `qty` exists and rows come back, but they are wrong.

```sql
-- before
SELECT COALESCE(SUM(CASE WHEN o_dt >= '2026-01-01' AND o_dt < '2027-01-01' THEN (qty * rate - disc_pct) ELSE 0 END), 0) AS total_sales_value FROM ord_hdr JOIN cust_mst ON ord_hdr.c_id = cust_mst.c_id WHERE o_dt >= '2026-01-01' AND o_dt < '2027-01-01';
-- after
SELECT SUM(CASE WHEN o_dt >= '2026-01-01' AND o_dt <= '2026-12-31' THEN (qty * rate - disc_pct) ELSE 0 END) AS total_sales_value FROM ord_ln JOIN ord_hdr ON ord_ln.o_id = ord_hdr.o_id;
```

**Standard, `shop` Q5: blocked to wrong.** Reason: another SQL: the unknown column `o.dt` is gone, so the guard accepts it; the joins are wrong.

```sql
-- before
SELECT p.p_nm, SUM(v.total) AS total_sales FROM public.v_order_total v JOIN public.ord_hdr o ON v.o_id = o.o_id JOIN public.ord_ln ol ON v.o_id = ol.o_id JOIN public.prd_mst p ON ol.p_id = p.p_id WHERE o.dt >= DATE '2024-01-31' AND o.dt <= DATE '2024-02-29' GROUP BY p.p_nm ORDER BY total_sales DESC LIMIT 5
-- after
SELECT p.p_nm, SUM(p.price * o_ln.qty) AS total_sales FROM public.prd_mst p JOIN public.ord_hdr o ON o.o_id = p.p_id JOIN public.ord_ln o_ln ON o_ln.o_id = o.o_id WHERE o_dt >= DATE '2024-01-31' AND o_dt < DATE '2025-02-01' GROUP BY p.p_nm ORDER BY total_sales DESC LIMIT 5
```

**Standard, `shop` Q7: correct to wrong.** Reason: another SQL: adds a `UNION ALL` over `ship_dt`, which the question did not ask for.

```sql
-- before
SELECT COUNT(*) FROM public.ord_hdr WHERE o_dt >= DATE '2026-03-01' AND o_dt < DATE '2026-04-01';
-- after
SELECT COUNT(*) AS total_orders FROM (SELECT o_id FROM ord_hdr WHERE o_dt >= DATE '2026-03-01' AND o_dt < DATE '2026-04-01' UNION ALL SELECT o_id FROM ord_hdr WHERE ship_dt >= DATE '2026-03-01' AND ship_dt < DATE '2026-04-01') AS combined_orders;
```

**Standard, `shop` Q10: no-clarify to db_error.** Reason: another SQL: uses `qty` without joining `ord_ln`, so PostgreSQL rejects it (42703). Still no question back.

```sql
-- before
SELECT SUM(CASE WHEN o_dt >= '2026-12-31' AND o_dt < '2027-01-01' THEN (qty * rate - disc_pct) ELSE 0 END) AS total_sales FROM ord_ln JOIN ord_hdr ON ord_ln.o_id = ord_hdr.o_id JOIN cust_mst ON ord_hdr.c_id = cust_mst.c_id WHERE o_dt >= '2026-12-31' AND o_dt < '2027-01-01';
-- after
SELECT SUM(CASE WHEN o_dt >= DATE '2025-12-31' AND o_dt < DATE '2026-01-01' THEN (qty * rate - disc_pct) ELSE 0 END) AS total_sales_last_month FROM ord_hdr WHERE sts != 'C' AND sts != 'R';
```

**Light, `shop` Q7: wrong to correct.** Reason: another SQL: filters March 2026 instead of "last month".

```sql
-- before
SELECT COUNT(o_id) AS num_orders FROM public.ord_hdr WHERE o_dt >= DATE_TRUNC('month', CURRENT_DATE - INTERVAL '1 month') AND o_dt < DATE_TRUNC('month', CURRENT_DATE)
-- after
SELECT COUNT(*) AS total_orders FROM public.ord_hdr WHERE EXTRACT(MONTH FROM o_dt) = 3 AND EXTRACT(YEAR FROM o_dt) = 2026
```

**Light, `shop` Q10: blocked to db_error.** Reason: another SQL: reads the view `v_order_total`, is accepted, and `o_dt` is not in the view.

```sql
-- before
SELECT SUM(o.qty * p.price * (1 - o.disc_pct / 100)) AS total_sales FROM public.ord_hdr o JOIN public.ord_ln ol ON o.o_id = ol.o_id JOIN public.prd_mst p ON ol.p_id = p.p_id WHERE o.o_dt >= date_trunc('month', CURRENT_DATE - INTERVAL '1 month') AND o.o_dt < CURRENT_DATE AND o.sts IN ('S', 'R')
-- after
SELECT o_id, total FROM v_order_total WHERE o_dt >= date_trunc('month', CURRENT_DATE - INTERVAL '1 month') AND o_dt < CURRENT_DATE
```

**Standard, `bigshop-easy` E7: blocked to wrong.** Reason: another SQL: the trailing `LIMIT 1000` after `;` is gone, so it can be read and is accepted.

```sql
-- before
SELECT chnl_nm, COUNT(*) AS order_count FROM public.ord_hdr o JOIN public.chnl_lkp ch ON o.chnl_cd = ch.chnl_cd WHERE o.o_dt >= '2025-01-01' AND o.o_dt <= '2025-12-31' GROUP BY chnl_nm ORDER BY chnl_nm; LIMIT 1000;
-- after
SELECT chnl_nm, COUNT(*) AS order_count FROM public.ord_hdr o JOIN public.chnl_lkp ch ON o.chnl_cd = ch.chnl_cd WHERE o.o_dt >= '2025-01-01' AND o.o_dt <= '2025-12-31' GROUP BY chnl_nm ORDER BY chnl_nm;
```

**Standard, `bigshop-easy` E8: correct to db_error.** Reason: another SQL: adds a filter on `is_del`, a column the table does not have.

```sql
-- before
SELECT COUNT(*) FROM lv_req WHERE sts_cd = 'P';
-- after
SELECT COUNT(*) AS pending_requests FROM lv_req WHERE sts_cd = 'P' AND is_del = 'N';
```

**Standard, `bigshop-easy` E10: db_error to wrong.** Reason: another SQL: joins `emp_mst`, so `emp_nm` exists; the rows are wrong.

```sql
-- before
SELECT emp_nm, CAST(ann_sal AS numeric(12,2)) as current_annual_salary FROM emp_sal_hist WHERE eff_from = '2026-12-31' ORDER BY current_annual_salary DESC LIMIT 5
-- after
SELECT emp_nm, CAST(ann_sal AS numeric(12,2)) as ann_sal FROM emp_sal_hist JOIN emp_mst ON emp_sal_hist.emp_id = emp_mst.emp_id WHERE emp_sal_hist.eff_from <= '2026-12-31' ORDER BY ann_sal DESC LIMIT 5;
```

**Standard, `bigshop-easy` E11: blocked to wrong.** Reason: another SQL: the trailing `LIMIT 1000` after `;` is gone, so it is accepted; the rows are wrong.

```sql
-- before
SELECT d.dept_nm, COUNT(e.emp_id) AS emp_count FROM public.dept_mst d LEFT JOIN public.emp_mst e ON d.dept_id = e.dept_id AND e.is_del = 'N' WHERE d.dept_id IN (SELECT DISTINCT par_dept_id FROM public.dept_mst) GROUP BY d.dept_nm ORDER BY emp_count DESC; LIMIT 1000;
-- after
SELECT d.dept_nm, COUNT(e.emp_id) AS emp_count FROM public.dept_mst d LEFT JOIN public.emp_mst e ON d.dept_id = e.dept_id AND e.is_del = 'N' WHERE d.dept_id IN (SELECT par_dept_id FROM public.dept_mst) GROUP BY d.dept_nm ORDER BY d.dept_nm;
```

**Standard, `bigshop-easy` E19: db_error to blocked.** Reason: another SQL: now names `cur_mst.cur_nm` without joining it, refused as an unknown column (not by weight).

```sql
-- before
SELECT CASE WHEN EXTRACT(MONTH FROM o_dt) BETWEEN 1 AND 3 THEN 'Q1' WHEN EXTRACT(MONTH FROM o_dt) BETWEEN 4 AND 6 THEN 'Q2' WHEN EXTRACT(MONTH FROM o_dt) BETWEEN 7 AND 9 THEN 'Q3' ELSE 'Q4' END AS quarter, COUNT(*) AS count FROM public.po_hdr WHERE o_dt >= DATE '2026-01-01' AND o_dt < DATE '2027-01-01' AND is_del = 'N' GROUP BY CASE WHEN EXTRACT(MONTH FROM o_dt) BETWEEN 1 AND 3 THEN 'Q1' WHEN EXTRACT(MONTH FROM o_dt) BETWEEN 4 AND 6 THEN 'Q2' WHEN EXTRACT(MONTH FROM o_dt) BETWEEN 7 AND 9 THEN 'Q3' ELSE 'Q4' END ORDER BY quarter, o_dt;
-- after
SELECT CASE WHEN o_dt BETWEEN '2026-01-01' AND '2026-03-31' THEN 1 WHEN o_dt BETWEEN '2026-04-01' AND '2026-06-30' THEN 2 WHEN o_dt BETWEEN '2026-07-01' AND '2026-09-30' THEN 3 WHEN o_dt BETWEEN '2026-10-01' AND '2026-12-31' THEN 4 ELSE NULL END AS quarter, COUNT(*) AS count FROM public.po_hdr o_hdr WHERE o_hdr.sts_cd IN ('O', 'R', 'X') AND o_hdr.cur_cd = cur_mst.cur_nm AND o_hdr.po_dt >= DATE '2026-01-01' GROUP BY CASE WHEN o_dt BETWEEN '2026-01-01' AND '2026-03-31' THEN 1 WHEN o_dt BETWEEN '2026-04-01' AND '2026-06-30' THEN 2 WHEN o_dt BETWEEN '2026-07-01' AND '2026-09-30' THEN 3 WHEN o_dt BETWEEN '2026-10-01' AND '2026-12-31' THEN 4 ELSE NULL END ORDER BY quarter ASC, COUNT(*) DESC;
```

**Standard, `bigshop-easy` E21: correct to db_error.** Reason: another SQL: reads `rcv_dt` from `grn_ln`, which does not have it.

```sql
-- before
SELECT SUM(grn_ln.rcv_qty) AS total_received, SUM(grn_ln.rej_qty) AS total_rejected FROM grn_hdr JOIN grn_ln ON grn_hdr.grn_id = grn_ln.grn_id WHERE grn_hdr.rcv_dt >= '2026-01-01' AND grn_hdr.rcv_dt <= '2026-12-31' LIMIT 1000
-- after
SELECT DATE '2026-01-31' as rcv_dt, SUM(rcv_qty) as total_received, SUM(rej_qty) as total_rejected FROM public.grn_ln WHERE rcv_dt >= DATE '2026-01-01' AND rcv_dt <= DATE '2026-01-31';
```

**Light, `bigshop-easy` E3: wrong to blocked.** Reason: another SQL: filters `b.is_del`, refused as an unknown column (not by weight).

```sql
-- before
SELECT b.brnd_nm, COUNT(p.prd_id) AS num_products FROM public.brnd_mst b LEFT JOIN public.prd_mst p ON b.brnd_id = p.brnd_id WHERE b.brnd_id IS NOT NULL GROUP BY b.brnd_nm
-- after
SELECT b.brnd_nm, COUNT(p.prd_id) AS num_products FROM public.brnd_mst b LEFT JOIN public.prd_mst p ON b.brnd_id = p.brnd_id WHERE b.is_del = 'N' GROUP BY b.brnd_nm
```

**Light, `bigshop-easy` E13: blocked to wrong.** Reason: another SQL: table name `stk_mv` instead of `stk_mov`, so it is accepted; the rows are wrong.

```sql
-- before
SELECT mv_typ AS "Type", COUNT(*) AS "Count" FROM stk_mov WHERE mv_dt >= '2026-01-01' AND mv_dt < '2027-01-01' GROUP BY mv_typ
-- after
SELECT mv_typ AS "Type", COUNT(*) AS "Count" FROM stk_mv WHERE mv_dt >= '2026-01-01' AND mv_dt < '2027-01-01' GROUP BY mv_typ
```

**Light, `bigshop-easy` E21: correct to wrong.** Reason: another SQL: adds `GROUP BY grn_hdr.rcv_dt`, 300 rows where 1 is expected.

```sql
-- before
SELECT SUM(grn_ln.rcv_qty) AS total_quantity_received, SUM(grn_ln.rej_qty) AS total_quantity_rejected FROM grn_hdr JOIN grn_ln ON grn_hdr.grn_id = grn_ln.grn_id WHERE grn_hdr.rcv_dt >= '2026-01-01' AND grn_hdr.rcv_dt < '2027-01-01'
-- after
SELECT SUM(grn_ln.rcv_qty) AS total_quantity_received, SUM(grn_ln.rej_qty) AS total_quantity_rejected FROM grn_hdr JOIN grn_ln ON grn_hdr.grn_id = grn_ln.grn_id WHERE grn_hdr.rcv_dt >= '2026-01-01' AND grn_hdr.rcv_dt < '2027-01-01' GROUP BY grn_hdr.rcv_dt
```

## Run 3, `eef454a` (B2, the follow-up commit)

| Model | Set | Right | Wrong rows | Refused | Database error | Failed | Should have asked, did not | Median s |
|---|---|---|---|---|---|---|---|---|
| Standard | `shop`, 12 | 3 | 3 | 2 | 4 | 0 | 0 | 7.8 |
| Standard | `bigshop-easy`, 22 | 4 | 8 | 2 | 8 | 0 | 0 | 12.1 |
| Light | `shop`, 12 | 4 | 1 | 5 | 2 | 0 | 0 | 1.4 |
| Light | `bigshop-easy`, 22 | 6 | 10 | 5 | 1 | 0 | 0 | 17.2 |

Total right: **17 of 68**.

Against run 2: **68 of 68 have the same outcome and the same SQL**. 0 changed outcome. 0 have the same outcome with another SQL text.

11.2, literally (no model on no set more than 1 below the run before): **holds**.

| Model | Set | Before | Now | 11.2 |
|---|---|---|---|---|
| Standard | `shop` | 3 | 3 | holds |
| Standard | `bigshop-easy` | 4 | 4 | holds |
| Light | `shop` | 4 | 4 | holds |
| Light | `bigshop-easy` | 6 | 6 | holds |

## `--check-references` at `eef454a`

`shop` 11 of 11, `bigshop-easy` 22 of 22, `bigshop-hard` 32 of 36, `shop` on SQL Server 11 of 11. Refused: R1, R2, R3, S2, all with "Recursive queries are not allowed". These are the four known ones. No other refusal, none by weight.

## `--check-saved` at `eef454a`

Exit 0, "every step as written on PostgreSQL and SQL Server" (16 of 16 steps each).

## Notes

- Run 2 measures the removed line alone. Prompt length is 67 characters shorter in all 68 answers at `ed50929`, and unchanged at `5e22434` and `eef454a`.
- `eef454a` also holds the commits of later tasks since `ed50929` (PLAN, memory figures in `models.json` and their messages, screen text). Run 3 equals run 2 in 68 of 68, so none of them moved an answer.
- A refusal by weight would read "The database would write parts of this query again and again, more than 20,000 parts in all. ..." It appears in no answer of the three runs.
- UNVERIFIED: the other part of 11.2's accept rule, `cargo test --workspace` and `cargo clippy --workspace`. They were not run here (the builders were working).
- After the last run: no `dbsc-model-test-*` folder in the temp folder, port 5092 free, builds only in the shared `target/`.
