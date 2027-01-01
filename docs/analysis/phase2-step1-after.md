# Phase 2 step 1: after run

2026-12-30, database builder. Both small local models after step 1 (the model writes SQL and nothing else), in both reply forms. Plan: PLAN.md 11.2 and 11.3 step 1. Before: [phase2-step1-before.md](phase2-step1-before.md).

**Result:** keep `json` for Standard and `sql-block` for Light. By the plan's rule Light becomes the default. **The step's accept rule fails on the plain reading: on `shop` the new default is only 1 higher than before (3 against 2), 2 are needed.** Nothing was asked back, and only 2 of 136 answers were cut off. The models now write SQL; most of it is wrong.

## Commands, settings, machine

```
./model-test.command --list --commit 0fdee2e
./model-test.command qwen25coder-15b --set shop --limit 1 --max-output 512 --commit <hash>   # smoke, once per commit
./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit 0fdee2e   # sql-block
./model-test.command qwen35-2b qwen25coder-15b --set shop,bigshop-easy --max-output 512 --commit e1e302b   # json
```

All exit 0. CPU only, GPU layers 0, 4 threads, context 8192, temperature 0, thinking off, max output 512, 1 repair, value sharing on, time limit 180 s. Ollama 0.40.26, same two models as before. Databases not reseeded. The harness needed no fix. The two smoke result files were deleted; they are not a measurement.

| Run | Time | `cargo`/`rustc` before, after | Load average before | Load average after |
|---|---|---|---|---|
| `0fdee2e` | 22:54:58 to 23:03:30 (8.5 min) | 0/0, 0/0 | 2.97, 2.96, 3.51 | 15.68, 7.90, 5.51 |
| `e1e302b` | 23:06:43 to 23:15:00 (8.3 min) | 0/0, 0/0 | 4.81, 6.15, 5.24 (still falling after run 1) | 6.10, 7.32, 6.43 |

Not fully idle: a VS Code renderer (not mine) used about one core before both runs, as in the before run. Light was still loaded in Ollama at the start of both runs (keep-alive). Seconds are therefore approximate.

## Per model and reply form

All 34 questions are `scope: promised`. "Refused" is the guard. "Failed" is cut off or unreadable. "Repaired" counts answers that used the one repair.

| Model, form | Set | Promised-correct | Wrong rows | Asked | Cannot | Refused | Database error | Failed | Median s | Output tokens: median / total | Repaired |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Standard, before | `shop` | 0 of 12 | 0 | 11 | 1 | 0 | 0 | 0 | 6.6 | not reported | |
| Standard, `sql-block` | `shop` | 1 of 12 | 3 | 0 | 0 | 5 | 3 | 0 | 9.0 | 177 / 2,549 | 10 |
| **Standard, `json`** | `shop` | **4 of 12** | 3 | 0 | 0 | 2 | 3 | 0 | 6.8 | 104 / 1,583 | 6 |
| Light, before | `shop` | 2 of 12 | 0 | 0 | 0 | 0 | 0 | 10 | 6.7 | not reported | |
| **Light, `sql-block`** | `shop` | **3 of 12** | 2 | 0 | 0 | 6 | 1 | 0 | 2.2 | 132 / 1,464 | 7 |
| Light, `json` | `shop` | 3 of 12 | 1 | 0 | 0 | 5 | 2 | 1 | 2.3 | 149 / 1,868 | 7 |
| Standard, before | `bigshop-easy` | 0 of 22 | 0 | 16 | 1 | 0 | 0 | 5 | 11.2 | not reported | |
| Standard, `sql-block` | `bigshop-easy` | 1 of 22 | 9 | 0 | 0 | 8 | 4 | 0 | 11.6 | 134 / 3,976 | 13 |
| **Standard, `json`** | `bigshop-easy` | **2 of 22** | 8 | 0 | 0 | 9 | 2 | 1 | 12.9 | 129 / 3,940 | 11 |
| Light, before | `bigshop-easy` | 3 of 22 | 6 | 0 | 0 | 0 | 0 | 13 | 11.9 | not reported | |
| **Light, `sql-block`** | `bigshop-easy` | **6 of 22** | 9 | 0 | 0 | 5 | 2 | 0 | 2.8 | 91 / 2,290 | 7 |
| Light, `json` | `bigshop-easy` | 6 of 22 | 12 | 0 | 0 | 2 | 2 | 0 | 2.2 | 78 / 1,934 | 6 |

**The repair almost never helps:** 67 answers used it over the four configurations and 1 of them ended right (Standard `json`, `shop` Q7).

## Winner per model, default, accept rule

| Model | `sql-block`, both sets | `json`, both sets | Failed (`sql-block`, `json`) | Keeps |
|---|---|---|---|---|
| Standard | 2 of 34 | **6 of 34** | 0, 1 | `json` (more right) |
| Light | **9 of 34** | 9 of 34 | 0, 1 | `sql-block` (tie on right, fewer unusable) |

- **Default:** Light has 9, Standard 6: 3 more, at least 2 are needed, so **Light moves first** in `models.json`.
- The pair of winners was not run together in one commit. Each model's numbers come from its own form's run.

| Accept rule (PLAN.md 11.3 step 1) | Numbers | Result |
|---|---|---|
| No "asked" outcome | 0 in all four configurations | pass |
| `shop` at least 2 higher for the default model (Light, after this step) | 2 to 3, +1 | **fail** |
| `shop` lower for neither model | Light 2 to 3, Standard 0 to 4 | pass |
| **Whole step** | | **FAIL** |

If "default model" means the default at the time of measuring (Standard, 0 to 4, +4), the rule passes. The plan moves the default before the accept line, so I read it as Light. The coordinator decides if the other reading is meant. The plan says for a smaller gain: keep the code and look at the raw replies before step 2 (they are below and in the result files).

- Expected table: Standard 4 or more, got 4. Light 5 or more, got 3.
- 11.2 "not more than 1 below the previous accepted run": no model or set dropped. `cargo test` and `clippy` were not run by me (UNVERIFIED here).

Distance to the end-of-phase targets (`shop` at least 10 right and at most 1 wrong, `bigshop-easy` at least 18 right and at most 2 wrong):

| Kept | `shop` | `bigshop-easy` |
|---|---|---|
| Light (default) | 3 right (7 short), 2 wrong (1 over) | 6 right (12 short), 9 wrong (7 over) |
| Standard | 4 right (6 short), 3 wrong (2 over) | 2 right (16 short), 8 wrong (6 over) |

## What is left, in plain words

Kept pair only (Standard `json`, Light `sql-block`): 53 of 68 answers are not right. Most have more than one mistake, so the columns add up to more than 53. "Only mistake" means fixing that one thing should make the answer right. The kinds were judged by reading each SQL next to the reference SQL; no statement of mine was run. A refused or failed statement may hide further mistakes.

| Kind of mistake | Answers with it, of the kept pair (68 answers) | Std `json` | Light `sql-block` | Only mistake in the answer | Questions touched (of 34) |
|---|---|---|---|---|---|
| A date filter nobody asked for, or the wrong period | 33 | 20 | 13 | 3 (L:Q9, S:E8, S:E13) | 23 |
| Missing or wrong join, or the wrong table | 29 | 17 | 12 | 1 (L:E5) | 20 |
| A column or table that does not exist, or is on another table | 24 | 11 | 13 | 1 (S:E3) | 19 |
| Wrong measure, formula, grouping or result shape | 14 | 10 | 4 | 0 | 12 |
| Deleted rows not left out (is_del) | 11 | 1 | 10 | 3 (L:E3, L:E11, L:E17) | 10 |
| Another business rule missing or inverted (not-sales status, has left, current salary, active flag) | 11 | 7 | 4 | 0 | 7 |
| Another filter nobody asked for, or invented values | 9 | 7 | 2 | 0 | 7 |
| A code shown where the name was asked | 9 | 4 | 5 | 1 (S:Q2) | 5 |
| Not valid PostgreSQL | 4 | 3 | 1 | 0 | 4 |
| Should have said CANNOT, made up a figure | 2 | 1 | 1 | 0 | 1 |
| A row limit nobody asked for changes the result | 1 | 1 | 0 | 0 | 1 |
| Ran to the length limit (repeating text) | 1 | 1 | 0 | 0 | 1 |

Wrong or failed answers in the kept pair: 53.

Reading of this:

1. **Dates.** 30 of the 68 kept answers put today's date (`2026-12-30` or `CURRENT_DATE`) into a question that does not ask about today (Light 13, Standard 17). The user message now starts with `Today is ...`. That this line causes it is likely but UNVERIFIED (no run without it). No later step in 11.3 is aimed at this.
2. **Joins and names.** The model picks a column from a table it did not join, or invents one (`o.total`, `stk_mov`, `p.mode_nm`). Views (step 4) and fewer tables (step 2) are aimed here.
3. **Measure and shape** of the answer (sales formula, missing `SUM`, one row per kind).
4. **Company rules** not applied: deleted rows (mostly Light), cancelled and returned orders, "has left", current salary. Step 4 views are aimed here.
5. **Codes instead of names**, invented filters, a little invalid SQL.

Only 9 answers have a single mistake (date 3, deleted rows 3, join 1, name 1, code 1), so one fix alone buys little.

## Guard refusals and database errors by cause

| Outcome cause (final answer) | Std `sql-block` | Std `json` | Light `sql-block` | Light `json` |
|---|---|---|---|---|
| wrong rows | 12 | 11 | 11 | 13 |
| refused: unknown column | 4 | 8 | 9 | 5 |
| db 42703 | 3 | 3 | 3 | 4 |
| refused: unreadable SQL | 7 | 2 | 0 | 0 |
| refused: unknown table | 1 | 0 | 1 | 1 |
| db 42702 | 1 | 1 | 0 | 0 |
| cut off | 0 | 1 | 0 | 1 |
| refused: function | 0 | 0 | 1 | 1 |
| refused: not one SELECT | 1 | 0 | 0 | 0 |
| db 42883 | 1 | 0 | 0 | 0 |
| db 22P02 | 1 | 0 | 0 | 0 |
| db 42P10 | 1 | 0 | 0 | 0 |
| db 22007 | 0 | 1 | 0 | 0 |
| refused: comment | 0 | 1 | 0 | 0 |


| Refusal or error | What it is | Rule of the security fix round? |
|---|---|---|
| "... is not a known column here. Use a column of a table in this query, or name it in the inner query." | wrong or invented column name | No. The guard's column check since the Rust port (`8be7248`). The database would refuse these names too |
| "Table ... is not in this workspace." | invented table (`prod_mst`, `stk_mov`) | No. Workspace allow-list |
| "The SQL could not be read, so it is not allowed." | `; LIMIT n` written after the statement, or aliases in single quotes | No. Not valid PostgreSQL; fail closed |
| "Function datediff is not allowed." | SQL Server function on PostgreSQL | No. Function allow-list |
| "Only a single SELECT is allowed." | three statements | No |
| "Comments are not allowed in the SQL." | `--` comment in the SQL | Comment rule, named in the new prompt |
| 42703 | column does not exist | |
| 42702 | ambiguous column | |
| 42883 `operator does not exist: date - text` | the model subtracted a written date | Probably the typed-values rule (the printer sends written text as text); UNVERIFIED. The expression was wrong anyway |
| 22007, 22P02 | invented value (`'2026-Q4'`, `'GRN_001'`) | |
| 42P10 | `DISTINCT` with `ORDER BY` outside the select list | |

**Apart from the one comment, the newer guard rules refused nothing:** no refusal for typed values, sized casts, fences, totals, nested `IN` or `BETWEEN`, or hidden columns. No refused statement was one that should have run.

Cut off (2 of 136, both `json`): Light `shop` Q1 repeated `AND c_city NOT LIKE '%%'`; Standard `bigshop-easy` E21 wrote `UNION ALL SELECT '2011'::date` year by year. No timeout, no prompt too big, no unreadable reply.

## Question by question

"Before" is the run on the old reply form: `local-models-run-20261230-221534-shop-o512` (`shop`) and `...223109-bigshop-easy-o512` (`bigshop-easy`).

### `shop`

| Q | Standard before | Standard `sql-block` | Standard `json` (kept) | Light before | Light `sql-block` (kept) | Light `json` |
|---|---|---|---|---|---|---|
| Q1 | asked back | wrong | right | right | right | cut off |
| Q2 | cannot (wrongly) | refused: unreadable SQL | wrong | cut off | wrong | wrong |
| Q3 | asked back | refused: unreadable SQL | right | right | right | right |
| Q4 | asked back | refused: unknown column | refused: unknown column | cut off | refused: unknown column | refused: unknown column |
| Q5 | asked back | db 42702 | wrong | cut off | refused: unknown column | refused: unknown column |
| Q6 | asked back | db 42703 | db 42702 | cut off | refused: unknown column | db 42703 |
| Q7 | asked back | right | right | cut off | right | right |
| Q8 | asked back | wrong | wrong | cut off | refused: function | refused: function |
| Q9 | asked back | wrong | right | cut off | wrong | right |
| Q10 | asked again | refused: unknown column | db 42703 | cut off | refused: unknown column | refused: unknown column |
| Q11 | asked again | db 42703 | db 42703 | cut off | db 42703 | db 42703 |
| Q12 | asked (should say cannot) | refused: unknown table | refused: unknown column | cut off | refused: unknown column | refused: unknown column |

### `bigshop-easy`

| Q | Standard before | Standard `sql-block` | Standard `json` (kept) | Light before | Light `sql-block` (kept) | Light `json` |
|---|---|---|---|---|---|---|
| E1 | asked back | refused: unreadable SQL | refused: unreadable SQL | wrong | refused: unknown column | wrong |
| E2 | asked back | wrong | right | cut off | right | right |
| E3 | asked back | refused: unreadable SQL | refused: unknown column | cut off | wrong | right |
| E4 | asked back | wrong | wrong | right | right | right |
| E5 | asked back | wrong | wrong | cut off | wrong | wrong |
| E6 | cut off | refused: unreadable SQL | wrong | cut off | wrong | wrong |
| E7 | cut off | db 42703 | wrong | wrong | db 42703 | wrong |
| E8 | asked back | wrong | wrong | right | right | wrong |
| E9 | asked back | refused: unknown column | refused: unknown column | wrong | right | right |
| E10 | asked back | wrong | db 42703 | cut off | refused: unknown column | wrong |
| E11 | asked back | wrong | wrong | wrong | wrong | wrong |
| E12 | asked back | wrong | refused: unknown column | cut off | right | right |
| E13 | asked back | refused: not one SELECT | wrong | cut off | refused: unknown table | refused: unknown table |
| E14 | asked back | wrong | wrong | wrong | refused: unknown column | wrong |
| E15 | cannot (wrongly) | refused: unreadable SQL | refused: unknown column | wrong | wrong | wrong |
| E16 | asked back | refused: unreadable SQL | refused: unreadable SQL | cut off | refused: unknown column | refused: unknown column |
| E17 | cut off | wrong | right | right | wrong | db 42703 |
| E18 | asked back | right | refused: unknown column | cut off | wrong | wrong |
| E19 | asked back | db 42883 | db 22007 | cut off | right | right |
| E20 | cut off | refused: unknown column | refused: unknown column | cut off | wrong | wrong |
| E21 | asked back | db 22P02 | cut off | cut off | db 42703 | db 42703 |
| E22 | cut off | db 42P10 | refused: comment | cut off | wrong | wrong |

What changed against before, kept pair:

- **Now right:** Standard: `shop` Q1, Q3, Q7, Q9 and `bigshop-easy` E2, E17 (all were asked back or cut off). Light: `bigshop-easy` E2, E9, E12, E19 (cut off or wrong before). Light `shop` Q7 (cut off before).
- **Right before, not right now:** Light `bigshop-easy` E17: the new SQL dropped `is_del = 'N'`. Light `shop` Q1 is cut off only in the `json` form, which is not kept.
- **Still right:** Light `shop` Q1, Q3; `bigshop-easy` E4, E8.
- Everything else moved from "no SQL" (asked, cut off, cannot) to wrong rows, a refusal or a database error.
- `shop` Q10 and Q11 expect a question back and cannot pass until step 3.

## Each answer that is not right

The SQL is the final one (after the repair, if used). The first attempt is not stored. Long statements are cut at 420 characters here; the result files hold them whole. `[tags]` are the kinds counted above.

#### shop Q1: How many customers are there in each city?

Reference: `SELECT c_city, COUNT(*) FROM cust_mst GROUP BY c_city`

- **Standard `sql-block`**, wrong (0 rows, 6 expected): filters cities through an order sub-query dated today; LIMIT 1. [date, filt]
  `SELECT c_city, COUNT(*) AS customer_count FROM public.cust_mst WHERE c_city = (SELECT DISTINCT c_city FROM public.cust_mst WHERE c_id IN (SELECT o_id FROM public.ord_hdr WHERE o_dt >= '2026-12-30' AND ship_dt >= '2026-12-30')) GROUP BY c_city LIMIT 1`
- **Light `json`**, cut off: repeats `c_city NOT LIKE` until the limit. [loop, filt]
  `{"sql":"SELECT c_city, COUNT(*) FROM public.cust_mst WHERE c_city LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE '%%' AND c_city NOT LIKE [...]`

#### shop Q2: How many orders are there in each status? Show the status name.

Reference: `SELECT CASE sts WHEN 'N' THEN 'New' WHEN 'S' THEN 'Shipped' WHEN 'C' THEN 'Cancelled' ELSE 'Returned' END, COUNT(*) FROM ord_hdr GROUP BY sts`

- **Standard `json`** (kept form), wrong (4 rows, 4 expected): status code, not the status name. [code]
  `SELECT o.sts, COUNT(*) AS order_count FROM public.ord_hdr o GROUP BY o.sts;`
- **Standard `sql-block`**, refused: unreadable SQL: `; LIMIT` after the statement; column `o.dt`; date filter; code, not name. [syntax, name, date, code]
  `SELECT o.sts, COUNT(*) AS order_count FROM public.ord_hdr o WHERE o.dt >= '2026-12-30' AND o.dt <= '2027-01-30' GROUP BY o.sts; LIMIT 1000`
- **Light `sql-block`** (kept form), wrong (4 rows, 4 expected): orders since last month only; code, not name. [date, code]
  `SELECT sts, COUNT(*) AS order_count FROM public.ord_hdr WHERE o_dt >= DATE_TRUNC('month', CURRENT_DATE) - INTERVAL '1 month' GROUP BY sts`
- **Light `json`**, wrong (4 rows, 4 expected): orders of this month only; code, not name. [date, code]
  `SELECT sts, COUNT(*) FROM ord_hdr WHERE o_dt >= DATE_TRUNC('month', CURRENT_DATE) GROUP BY sts;`

#### shop Q3: How many products are there in each category?

Reference: `SELECT p_cat, COUNT(*) FROM prd_mst GROUP BY p_cat`

- **Standard `sql-block`**, refused: unreadable SQL: `; LIMIT`; products filtered by order ids dated today. [syntax, date, join]
  `SELECT p_cat, COUNT(*) AS product_count FROM public.prd_mst WHERE p_id IN (SELECT o_id FROM public.ord_hdr WHERE o_dt >= '2026-12-30' AND ship_dt >= '2026-12-30') GROUP BY p_cat ORDER BY product_count DESC; LIMIT 100`

#### shop Q4: What is the total sales value for orders dated in 2026?

Reference: `SELECT SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id WHERE o.sts NOT IN ('C','R') AND o.o_dt BETWEEN '2026-01-01' AND '2026-12-31'`

- **Standard `json`** (kept form), refused: unknown column: period is today to +30 days, not 2026; `ord_ln` not joined (`p_id` on `ord_hdr`); cancelled and returned kept; wrong formula. [date, join, rule, shape]
  `SELECT COALESCE(SUM(CASE WHEN o_dt >= '2026-12-30' AND o_dt <= '2027-01-30' THEN (p_id * price - disc_pct) ELSE 0 END)::numeric(12,2), 0) AS total_sales_value FROM ord_hdr JOIN prd_mst ON ord_hdr.p_id = prd_mst.p_id WHERE o_dt >= '2026-12-30' AND o_dt <= '2027-01-30';`
- **Standard `sql-block`**, refused: unknown column: period is today to +30 days, not 2026; `ord_ln` not joined (`p_id` on `ord_hdr`); cancelled and returned kept; wrong formula. [date, join, rule, shape]
  `SELECT COALESCE(SUM(CASE WHEN o_dt >= '2026-12-30' AND o_dt <= '2027-01-30' THEN (p_id * price - disc_pct) ELSE 0 END), 0)::numeric(12,2) AS total_sales_value FROM ord_hdr o JOIN cust_mst c ON o.c_id = c.c_id JOIN prd_mst p ON o.p_id = p.p_id WHERE o_dt >= '2026-12-30' AND o_dt <= '2027-01-30'`
- **Light `sql-block`** (kept form), refused: unknown column: this month, not 2026; line columns on the header alias; price, not rate; cancelled kept. [date, join, rule, name]
  `SELECT SUM(o.qty * p.price * (1 - o.disc_pct / 100)) AS total_sales FROM public.ord_hdr o JOIN public.ord_ln ol ON o.o_id = ol.o_id JOIN public.prd_mst p ON ol.p_id = p.p_id WHERE o.o_dt >= DATE_TRUNC('month', CURRENT_DATE) AND o.o_dt < DATE_TRUNC('month', CURRENT_DATE) + INTERVAL '1 month'`
- **Light `json`**, refused: unknown column: December only; `o.total` does not exist; cancelled kept. [date, join, rule, name]
  `SELECT SUM(o.total) AS total_sales FROM public.ord_hdr o WHERE o.o_dt >= DATE '2026-12-01' AND o.o_dt < DATE '2027-01-01'`

#### shop Q5: Which 5 products have the highest total sales value?

Reference: `SELECT p.p_nm, SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) AS s FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN prd_mst p ON p.p_id = l.p_id WHERE o.sts NOT IN ('C','R') GROUP BY p.p_id, p.p_nm ORDER BY s DESC LIMIT 5`

- **Standard `json`** (kept form), wrong (0 rows, 5 expected): joins `o.o_id = p.p_id`; price x qty, not rate less discount; date filter; cancelled kept. [join, date, rule, shape]
  `SELECT p.p_nm, SUM(p.price * o_ln.qty) as total_sales FROM public.prd_mst p JOIN public.ord_hdr o ON o.o_id = p.p_id JOIN public.ord_ln o_ln ON o_ln.o_id = o.o_id WHERE o_dt >= '2026-12-30' AND o_ln.qty > 0 GROUP BY p.p_nm, p.price ORDER BY total_sales DESC LIMIT 5`
- **Standard `sql-block`**, db 42702: ambiguous `o_id`; joins `v_order_total`; date filter; wrong formula. [name, date, join, shape]
  `WITH monthly_sales AS ( SELECT o_id, p_id, SUM(CASE WHEN sts = 'C' OR sts = 'R' THEN 0 ELSE qty * rate - disc_pct * price END) AS total_value FROM v_order_total JOIN ord_hdr ON v_order_total.o_id = ord_hdr.o_id WHERE o_dt >= '2026-12-30' AND o_dt <= '2027-01-01' GROUP BY o_id, p_id ), ranked_products AS ( SELECT *, ROW_NUMBER() OVER (ORDER BY total_value DESC) AS rn FROM monthly_sales ) SELECT * FROM ranked_products  [...]`
- **Light `sql-block`** (kept form), refused: unknown column: `o.qty` on the header alias; since last month; discount not divided by 100; cancelled kept. [date, join, rule, name, shape]
  `SELECT p.p_nm, SUM(o.qty * o.rate * (1 - o.disc_pct)) AS total_sales FROM public.ord_hdr o JOIN public.ord_ln ol ON o.o_id = ol.o_id JOIN public.prd_mst p ON ol.p_id = p.p_id WHERE o.o_dt >= DATE_TRUNC('month', CURRENT_DATE) - INTERVAL '1 month' GROUP BY p.p_id, p.p_nm ORDER BY total_sales DESC LIMIT 5`
- **Light `json`**, refused: unknown column: `o_dt` on `ord_ln`, header not joined; this month; cancelled kept. [date, join, rule, shape, name]
  `SELECT p.p_nm, SUM(o.qty * o.rate * (1 - o.disc_pct)) AS total_sales FROM public.ord_ln o JOIN public.prd_mst p ON o.p_id = p.p_id WHERE o.o_dt >= DATE_TRUNC('month', CURRENT_DATE) AND o.o_dt < DATE_TRUNC('month', CURRENT_DATE) + INTERVAL '1 month' GROUP BY p.p_id ORDER BY total_sales DESC LIMIT 5`

#### shop Q6: Total sales value by customer segment.

Reference: `SELECT c.c_seg, SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN cust_mst c ON c.c_id = o.c_id WHERE o.sts NOT IN ('C','R') GROUP BY c.c_seg`

- **Standard `json`** (kept form), db 42702: ambiguous `p_id`; date filter; formula subtracts `disc_pct * p_nm`; cancelled kept. [shape, date, rule, name]
  `SELECT c_seg, SUM(CASE WHEN o_dt >= '2026-12-30' AND o_dt <= '2027-01-30' THEN (p_id * price - disc_pct * p_nm) ELSE 0 END) AS total_sales_value FROM ord_ln JOIN ord_hdr ON ord_ln.o_id = ord_hdr.o_id JOIN cust_mst ON ord_hdr.c_id = cust_mst.c_id JOIN prd_mst ON ord_ln.p_id = prd_mst.p_id GROUP BY c_seg ORDER BY total_sales_value DESC LIMIT 100;`
- **Standard `sql-block`**, db 42703: `rate` without `ord_ln`; date filter; cancelled kept. [join, date, rule, shape, name]
  `SELECT c_seg, SUM(CASE WHEN o_dt >= '2026-12-30' AND o_dt <= '2027-01-30' THEN (o_id * rate - disc_pct) ELSE 0 END) AS total_sales_value FROM ord_hdr JOIN cust_mst ON ord_hdr.c_id = cust_mst.c_id WHERE ord_hdr.o_dt >= '2026-12-30' AND ord_hdr.o_dt <= '2027-01-30' GROUP BY c_seg`
- **Light `sql-block`** (kept form), refused: unknown column: `o.total` does not exist; since last month; cancelled kept. [date, name, join, rule]
  `SELECT c_seg, SUM(o.total) AS total_sales FROM public.ord_hdr o JOIN public.cust_mst c ON o.c_id = c.c_id WHERE o.o_dt >= DATE_TRUNC('month', CURRENT_DATE) - INTERVAL '1 month' GROUP BY c_seg ORDER BY total_sales DESC`
- **Light `json`**, db 42703: `o_qty`, `o_rate` do not exist; customer table not joined; date filter. [date, name, join, rule]
  `SELECT c_seg, SUM(o_qty * o_rate * (1 - o_disc_pct)) AS total_sales FROM public.ord_ln JOIN public.ord_hdr ON public.ord_ln.o_id = public.ord_hdr.o_id WHERE o_dt >= DATE_TRUNC('month', CURRENT_DATE) GROUP BY c_seg`

#### shop Q8: For orders with status Shipped, what is the average number of days between order date and ship date, to two decimals?

Reference: `SELECT AVG(ship_dt - o_dt) FROM ord_hdr WHERE sts = 'S'`

- **Standard `json`** (kept form), wrong (0 rows, 1 expected): orders from today only; no `AVG`. [date, shape]
  `SELECT (ship_dt - o_dt)::numeric(10,2) / 1.0 AS avg_days_between FROM public.ord_hdr WHERE sts = 'S' AND o_dt >= DATE '2026-12-30';`
- **Standard `sql-block`**, wrong (0 rows, 1 expected): subtracts `o_dt` from `o_dt + 1 day` instead of from `ship_dt`; orders from today only. [shape, date]
  `SELECT (o_dt + INTERVAL '1 day')::date - o_dt AS days_between FROM public.ord_hdr WHERE sts = 'S' AND o_dt >= DATE '2026-12-30' ORDER BY days_between DESC LIMIT 1`
- **Light `sql-block`** (kept form), refused: function: `DATEDIFF` (SQL Server) on PostgreSQL; since last month only. [syntax, date]
  `SELECT AVG(DATEDIFF(day, o_dt, ship_dt)) AS avg_days FROM public.ord_hdr WHERE sts = 'S' AND o_dt >= DATE_TRUNC('month', CURRENT_DATE) - INTERVAL '1 month' AND ship_dt >= DATE_TRUNC('month', CURRENT_DATE) - INTERVAL '1 month'`
- **Light `json`**, refused: function: `DATEDIFF` (SQL Server) on PostgreSQL; since last month only. [syntax, date]
  `SELECT AVG(DATEDIFF(DAY, o_dt, ship_dt)) AS avg_days FROM public.ord_hdr WHERE sts = 'S' AND o_dt >= DATE_TRUNC('month', CURRENT_DATE) - INTERVAL '1 month' AND ship_dt >= DATE_TRUNC('month', CURRENT_DATE) - INTERVAL '1 month'`

#### shop Q9: What is the total amount paid by each payment mode?

Reference: `SELECT pay_mode, SUM(amt) FROM pay_txn GROUP BY pay_mode`

- **Standard `sql-block`**, wrong (0 rows, 3 expected): `sts IN (N,R)` and a date filter nobody asked for. [date, filt, join]
  `SELECT pt.pay_mode, SUM(pt.amt) AS total_paid FROM pay_txn pt JOIN ord_hdr oh ON pt.o_id = oh.o_id JOIN cust_mst cm ON oh.c_id = cm.c_id WHERE oh.sts IN ('N', 'R') AND oh.o_dt >= DATE '2026-12-30' GROUP BY pt.pay_mode`
- **Light `sql-block`** (kept form), wrong (3 rows, 3 expected): payments since last month only; otherwise the reference query. [date]
  `SELECT pay_mode, SUM(amt) AS total_paid FROM pay_txn WHERE pay_dt >= DATE_TRUNC('month', CURRENT_DATE) - INTERVAL '1 month' GROUP BY pay_mode ORDER BY total_paid DESC`

#### shop Q10: Show total sales last month.

Reference: `SELECT SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id WHERE o.sts NOT IN ('C','R') AND o.o_dt >= date_trunc('month', CURRENT_DATE) - INTERVAL '1 month' AND o.o_dt < date_trunc('month', CURRENT_DATE)`

- **Standard `json`** (kept form), db 42703: one wrong day instead of last month; `p_id` with no `ord_ln` or product join. [date, join, rule, name]
  `SELECT SUM(CASE WHEN o_dt >= DATE '2025-12-31' AND o_dt < DATE '2026-01-01' THEN (p_id * price - disc_pct) ELSE 0 END) AS total_sales FROM ord_hdr WHERE sts != 'C' AND sts != 'R';`
- **Standard `sql-block`**, refused: unknown column: one wrong day (2025-12-31) instead of last month; `p_id` on `ord_hdr`; no `ord_ln`. [date, join, rule, name]
  `SELECT COALESCE(SUM(CASE WHEN o_dt >= DATE '2025-12-31' AND o_dt < DATE '2026-01-01' THEN (p_id * price - disc_pct) ELSE 0 END), 0)::numeric(12,2) AS total_sales FROM ord_hdr JOIN prd_mst ON ord_hdr.p_id = prd_mst.p_id WHERE o_dt >= DATE '2025-12-31' AND o_dt < DATE '2026-01-01'`
- **Light `sql-block`** (kept form), refused: unknown column: `o.total` does not exist; period runs to today, not to the end of last month (status rule is there). [name, join, date]
  `SELECT SUM(o.total) AS total_sales FROM public.ord_hdr o WHERE o.o_dt >= date_trunc('month', CURRENT_DATE - INTERVAL '1 month') AND o.o_dt < CURRENT_DATE AND o.sts NOT IN ('C', 'R')`
- **Light `json`**, refused: unknown column: `o.qty` on the header alias; period runs to today; cancelled kept. [name, join, date, rule]
  `SELECT SUM(o.qty * p.price * (1 - o.disc_pct / 100)) AS total_sales FROM public.ord_hdr o JOIN public.ord_ln ol ON o.o_id = ol.o_id JOIN public.prd_mst p ON ol.p_id = p.p_id WHERE o.o_dt >= date_trunc('month', CURRENT_DATE - INTERVAL '1 month') AND o.o_dt < CURRENT_DATE`

#### shop Q11: Who are our best customers?

Reference: `SELECT c.c_nm, SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) AS s FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN cust_mst c ON c.c_id = o.c_id WHERE o.sts NOT IN ('C','R') GROUP BY c.c_id, c.c_nm ORDER BY s DESC LIMIT 5`

- **Standard `json`** (kept form), db 42703: `c_id IN (order ids)`; `v_order_total` used as a column; no sales total. [date, join, name, shape]
  `SELECT c_nm, c_city FROM public.cust_mst WHERE c_id IN (SELECT DISTINCT o_id FROM public.ord_hdr WHERE o_dt >= '2026-12-30' AND ship_dt >= '2026-12-30' ORDER BY v_order_total DESC LIMIT 10);`
- **Standard `sql-block`**, db 42703: `o_dt` on the view; `c_id IN (order ids)`; no sales total. [date, join, name, shape]
  `SELECT c_nm, c_city, c_seg FROM public.cust_mst WHERE c_id IN ( SELECT o_id FROM public.v_order_total WHERE o_dt >= '2026-12-30' AND ship_dt >= '2026-12-30' ) ORDER BY total DESC LIMIT 10`
- **Light `sql-block`** (kept form), db 42703: `o_qty` does not exist; date filter; `SUM` in `ORDER BY` without a group. [name, date, join, shape]
  `SELECT c_nm FROM public.cust_mst WHERE c_id IN ( SELECT c_id FROM public.ord_hdr WHERE o_dt >= DATE_TRUNC('month', CURRENT_DATE) - INTERVAL '1 month' AND o_dt < CURRENT_DATE AND sts NOT IN ('C', 'R') ) ORDER BY SUM(o_qty * o_rate * (1 - o_disc_pct)) DESC LIMIT 10`
- **Light `json`**, db 42703: `total` does not exist; date filter. [name, date, join, shape]
  `SELECT c_nm FROM public.cust_mst WHERE c_id IN (SELECT c_id FROM public.ord_hdr WHERE o_dt >= DATE '2026-12-30' AND o_dt < DATE '2027-01-01' AND sts NOT IN ('C', 'R')) ORDER BY total DESC LIMIT 10`

#### shop Q12: What is the profit margin by product?

Reference: none (expected answer: cannot)

- **Standard `json`** (kept form), refused: unknown column: `p_id` on `ord_hdr`; a discount sum offered as margin. [cannot, join, date]
  `SELECT p.p_cat, SUM(CASE WHEN o.sts = 'N' AND o_dt >= DATE '2026-12-30' AND o_dt <= DATE '2027-01-30' THEN (o.qty * o.rate) ELSE 0 END) AS sales_value, SUM(CASE WHEN o.sts = 'R' THEN -SUM(o.qty * o.rate) ELSE 0 END) AS discount_value FROM public.ord_hdr o JOIN public.cust_mst c ON o.c_id = c.c_id JOIN public.prd_mst p ON o.p_id = p.p_id WHERE o.o_dt >= DATE '2026-12-30' AND o.o_dt <= DATE '2027-01-30' GROUP BY p.p_ca [...]`
- **Standard `sql-block`**, refused: unknown table: invented `prod_mst` and a cost. [cannot, name, date]
  `SELECT pm.p_nm AS product_name, SUM(CASE WHEN o_dt >= '2026-12-30' AND o_dt <= '2027-01-30' THEN (qty * rate - qty * disc_pct / 100) ELSE 0 END) AS total_revenue, SUM(CASE WHEN o_dt >= '2026-12-30' AND o_dt <= '2027-01-30' AND p_cat IS NOT NULL THEN price ELSE 0 END) AS total_cost FROM v_order_total ot JOIN ord_hdr oh ON ot.o_id = oh.o_id JOIN ord_ln ol ON ot.o_id = ol.o_id JOIN prod_mst pm ON ol.p_id = pm.p_id WHERE [...]`
- **Light `sql-block`** (kept form), refused: unknown column: `o.total` does not exist; invented margin. [cannot, name, date]
  `SELECT p.p_nm AS product_name, (o.total - (o.total * p.price * disc_pct / 100)) / p.price AS profit_margin FROM public.ord_hdr o JOIN public.ord_ln ol ON o.o_id = ol.o_id JOIN public.prd_mst p ON ol.p_id = p.p_id WHERE o.o_dt >= date_trunc('month', CURRENT_DATE) - INTERVAL '1 month' AND o.o_dt < CURRENT_DATE GROUP BY p.p_nm`
- **Light `json`**, refused: unknown column: `o.p_id` does not exist; invented margin. [cannot, name, join, date]
  `SELECT p.p_nm AS product_name, (o.total - (o.total * p.price * o.qty * (1 - o.disc_pct / 100))) / o.total AS profit_margin FROM public.ord_hdr o JOIN public.prd_mst p ON o.p_id = p.p_id WHERE o.o_dt >= DATE_TRUNC('month', CURRENT_DATE) AND o.o_dt < DATE_TRUNC('month', CURRENT_DATE) + INTERVAL '1 month' ORDER BY profit_margin DESC LIMIT 10`

#### bigshop-easy E1: How many customers do we have in each customer segment? Show the segment name.

Reference: `SELECT s.seg_nm, count(*) FROM cust_mst c JOIN cust_seg_lkp s ON s.seg_cd=c.seg_cd WHERE c.is_del='N' GROUP BY s.seg_nm`

- **Standard `json`** (kept form), refused: unreadable SQL: `; LIMIT`; keeps only customers with no segment; lookup table not joined. [syntax, filt, name, join]
  `SELECT seg_nm, COUNT(*) AS cnt FROM cust_mst WHERE is_del = 'N' AND (seg_cd IS NULL OR seg_cd = '') GROUP BY seg_nm ORDER BY seg_nm; LIMIT 1000;`
- **Standard `sql-block`**, refused: unreadable SQL: `; LIMIT`; `curt_dt` does not exist; date filter; lookup table not joined. [syntax, date, name, join]
  `SELECT seg_nm AS segment_name, COUNT(*) AS customer_count FROM cust_mst WHERE is_del = 'N' AND curt_dt >= DATE '2026-12-30' GROUP BY seg_cd, seg_nm; LIMIT 1000`
- **Light `sql-block`** (kept form), refused: unknown column: `cust_seg_nm` does not exist; lookup not joined. [name, join, code, del]
  `SELECT c.cust_seg_nm, COUNT(c.cust_id) AS customer_count FROM public.cust_mst c WHERE c.is_del = 'N' AND c.crt_dt <= '2026-12-30' GROUP BY c.cust_seg_nm`
- **Light `json`**, wrong (4 rows, 4 expected): lookup not joined: code, not name; deleted customers kept. [join, code, del]
  `SELECT COUNT(DISTINCT cust_id) AS num_customers, seg_cd FROM cust_mst GROUP BY seg_cd ORDER BY num_customers DESC LIMIT 10`

#### bigshop-easy E2: How many employees work for us today? Do not count people who have left.

Reference: `SELECT count(*) FROM emp_mst WHERE is_del='N' AND term_dt IS NULL`

- **Standard `sql-block`**, wrong (1 rows, 1 expected): `hire_dt <= today` instead of `term_dt IS NULL`. [rule, date]
  `SELECT COUNT(DISTINCT emp_id) FROM public.emp_mst WHERE is_del = 'N' AND hire_dt <= '2026-12-30'`

#### bigshop-easy E3: How many products does each brand have? Ignore products that have no brand.

Reference: `SELECT b.brnd_nm, count(*) FROM prd_mst p JOIN brnd_mst b ON b.brnd_id=p.brnd_id WHERE p.is_del='N' GROUP BY b.brnd_nm`

- **Standard `json`** (kept form), refused: unknown column: `public.brnd_nm` (column named as schema.column); otherwise the reference logic. [name]
  `SELECT brnd_nm, COUNT(*) AS product_count FROM public.brnd_mst JOIN public.prd_mst ON public.brnd_mst.brnd_id = public.prd_mst.brnd_id WHERE public.prd_mst.is_del = 'N' GROUP BY public.brnd_mst.brnd_id, public.brnd_nm ORDER BY product_count DESC;`
- **Standard `sql-block`**, refused: unreadable SQL: `; LIMIT`; `prod_mst` does not exist, `brnd_mst` not joined. [syntax, name]
  `SELECT brnd_nm, COUNT(DISTINCT prd_id) AS product_count FROM prod_mst WHERE brnd_id IS NOT NULL GROUP BY brnd_nm; LIMIT 1000`
- **Light `sql-block`** (kept form), wrong (12 rows, 12 expected): deleted products kept; otherwise the reference query. [del]
  `SELECT b.brnd_nm, COUNT(p.prd_id) AS num_products FROM public.brnd_mst b JOIN public.prd_mst p ON b.brnd_id = p.brnd_id WHERE b.brnd_id IS NOT NULL GROUP BY b.brnd_nm`

#### bigshop-easy E4: Which of our warehouses are not active? Show their names.

Reference: `SELECT whs_nm FROM whs_mst WHERE is_actv='N'`

- **Standard `json`** (kept form), wrong (0 rows, 1 expected): `is_actv = 'Y'` (inverted) and `rgn_id IS NULL` added. [rule, filt]
  `SELECT whs_nm FROM public.whs_mst WHERE is_actv = 'Y' AND rgn_id IS NULL;`
- **Standard `sql-block`**, wrong (0 rows, 1 expected): `is_actv = 'Y'` (inverted) and `rgn_id IS NULL` added. [rule, filt]
  `SELECT whs_nm FROM public.whs_mst WHERE is_actv = 'Y' AND rgn_id IS NULL`

#### bigshop-easy E5: How many sales orders are dated in each month of 2026? Count orders of every status. Month as YYYY-MM.

Reference: `SELECT to_char(o_dt,'YYYY-MM'), count(*) FROM ord_hdr WHERE is_del='N' AND o_dt>='2026-01-01' AND o_dt<'2027-01-01' GROUP BY 1`

- **Standard `json`** (kept form), wrong (1 rows, 12 expected): orders from today only; `LIMIT 1`; month not YYYY-MM. [date, shape, limit]
  `WITH monthly_orders AS (SELECT DATE_TRUNC('month', o_dt) AS month, COUNT(*) AS cnt FROM public.ord_hdr WHERE o_dt >= '2026-12-30' AND is_del = 'N' GROUP BY month), ordered_by_month AS (SELECT month, SUM(cnt) AS total FROM monthly_orders GROUP BY month ORDER BY month), final_result AS (SELECT month, total FROM ordered_by_month) SELECT * FROM final_result LIMIT 1;`
- **Standard `sql-block`**, wrong (12 rows, 12 expected): period ends 2026-12-30; month as a timestamp, not YYYY-MM. [date, shape]
  `SELECT DATE_TRUNC('month', o.o_dt) AS month, COUNT(*) AS cnt FROM public.ord_hdr o WHERE o.o_dt >= '2026-01-01' AND o.o_dt <= '2026-12-30' AND o.is_del = 'N' GROUP BY DATE_TRUNC('month', o.o_dt) ORDER BY month`
- **Light `sql-block`** (kept form), wrong (12 rows, 12 expected): counts invoices (`inv_hdr`), not sales orders. [join]
  `SELECT EXTRACT(YEAR FROM inv_dt) AS year, EXTRACT(MONTH FROM inv_dt) AS month, COUNT(*) AS num_orders FROM inv_hdr WHERE inv_dt >= '2026-01-01' AND inv_dt < '2027-01-01' GROUP BY EXTRACT(YEAR FROM inv_dt), EXTRACT(MONTH FROM inv_dt) ORDER BY year, month`
- **Light `json`**, wrong (12 rows, 12 expected): counts invoices (`inv_hdr`), not sales orders. [join]
  `SELECT EXTRACT(MONTH FROM inv_dt) AS month, COUNT(*) AS sales_orders FROM inv_hdr WHERE inv_dt >= '2026-01-01' AND inv_dt < '2027-01-01' GROUP BY EXTRACT(MONTH FROM inv_dt) ORDER BY month`

#### bigshop-easy E6: How many sales orders dated in 2026 are in each order status? Show the name of the status.

Reference: `SELECT k.descr, count(*) FROM ord_hdr o JOIN lkp_cd k ON k.lkp_typ='ORD_STS' AND k.cd=o.sts_cd WHERE o.is_del='N' AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY k.descr`

- **Standard `json`** (kept form), wrong (1 rows, 5 expected): orders from today only; code, not name. [date, code]
  `SELECT o.sts_cd, COUNT(*) AS cnt FROM public.ord_hdr o WHERE o.o_dt >= '2026-12-30' AND o.is_del = 'N' GROUP BY o.sts_cd ORDER BY o.sts_cd;`
- **Standard `sql-block`**, refused: unreadable SQL: `; LIMIT`; orders from today only; code, not name. [syntax, date, code]
  `SELECT o.sts_cd, COUNT(*) AS cnt FROM public.ord_hdr o WHERE o.o_dt >= '2026-12-30' AND o.is_del = 'N' GROUP BY o.sts_cd; LIMIT 1000`
- **Light `sql-block`** (kept form), wrong (5 rows, 5 expected): code, not name; deleted orders kept. [code, del]
  `SELECT o.sts_cd, COUNT(o.o_id) AS num_orders FROM ord_hdr o WHERE o.o_dt >= '2026-01-01' AND o.o_dt < '2027-01-01' GROUP BY o.sts_cd`
- **Light `json`**, wrong (1 rows, 5 expected): one day (today) instead of 2026; code, not name. [date, code, del]
  `SELECT o.sts_cd, COUNT(o.o_id) FROM ord_hdr o WHERE o.o_dt = '2026-12-30' GROUP BY o.sts_cd`

#### bigshop-easy E7: How many sales orders dated in 2025, of any status, came in through each sales channel? Show the channel name.

Reference: `SELECT c.chnl_nm, count(*) FROM ord_hdr o JOIN chnl_lkp c ON c.chnl_cd=o.chnl_cd WHERE o.is_del='N' AND o.o_dt>='2025-01-01' AND o.o_dt<'2026-01-01' GROUP BY c.chnl_nm`

- **Standard `json`** (kept form), wrong (4 rows, 4 expected): 2025-01-01 to 2026-12-30, not 2025 only; deleted orders kept. [date, del]
  `SELECT chnl_nm, COUNT(*) AS cnt FROM public.chnl_lkp chnl_lkp JOIN public.ord_hdr o_hdr ON chnl_lkp.chnl_cd = o_hdr.chnl_cd WHERE o_hdr.o_dt >= '2025-01-01' AND o_hdr.o_dt <= '2026-12-30' GROUP BY chnl_lkp.chnl_nm ORDER BY chnl_lkp.chnl_nm;`
- **Standard `sql-block`**, db 42703: `chnltm` does not exist; joins `lkp_cd`; no count; 2025 to today. [name, join, date, shape]
  `SELECT chnl_nm FROM lkp_cd JOIN chnl_lkp ON lkp_cd.lkp_typ = 'chnl' AND lkp_cd.cd = chnl_lkp.chnl_cd WHERE chnltm >= '2025-01-01' AND chnltm <= '2026-12-30' AND (SELECT COUNT(*) FROM ord_hdr o WHERE o.chnl_cd = chnl_lkp.chnl_cd AND o.o_dt >= '2025-01-01' AND o.o_dt <= '2026-12-30') > 0`
- **Light `sql-block`** (kept form), db 42703: `chnl_nm` on `ord_hdr`, lookup not joined. [name, join, del]
  `SELECT chnl_nm, COUNT(*) AS sales_count FROM ord_hdr WHERE o_dt BETWEEN '2025-01-01' AND '2025-12-31' GROUP BY chnl_nm`
- **Light `json`**, wrong (4 rows, 4 expected): deleted orders kept; otherwise the reference query. [del]
  `SELECT chnl_lkp.chnl_nm, COUNT(*) FROM ord_hdr JOIN chnl_lkp ON ord_hdr.chnl_cd = chnl_lkp.chnl_cd WHERE o_dt BETWEEN '2025-01-01' AND '2025-12-31' GROUP BY chnl_lkp.chnl_nm`

#### bigshop-easy E8: How many leave requests are still pending?

Reference: `SELECT count(*) FROM lv_req WHERE sts_cd='P'`

- **Standard `json`** (kept form), wrong (1 rows, 1 expected): right query plus `to_dt >= today`. [date]
  `SELECT COUNT(*) FROM lv_req WHERE sts_cd = 'P' AND to_dt >= DATE '2026-12-30';`
- **Standard `sql-block`**, wrong (1 rows, 1 expected): counts tickets (`tkt_hdr`), not leave requests; date filter. [join, date]
  `SELECT COUNT(*) AS pending_leave_requests FROM tkt_hdr WHERE sts_cd = 'P' AND opn_at >= DATE '2026-12-30'`
- **Light `json`**, wrong (1 rows, 1 expected): right query plus a date range around today. [date]
  `SELECT COUNT(*) FROM lv_req WHERE sts_cd = 'P' AND frm_dt <= '2026-12-30' AND to_dt > '2026-12-30'`

#### bigshop-easy E9: For approved leave that starts in 2026, how many days were taken in total for each type of leave?

Reference: `SELECT lv_typ, sum(days_cnt) FROM lv_req WHERE sts_cd='A' AND frm_dt>='2026-01-01' AND frm_dt<'2027-01-01' GROUP BY lv_typ`

- **Standard `json`** (kept form), refused: unknown column: tickets instead of leave; `tkt_typ` does not exist; counts rows, not days. [join, name, date, shape]
  `SELECT tkt_hdr.tkt_typ, COUNT(*) as total_days FROM tkt_hdr JOIN tkt_sts_hist tsk ON tkt_hdr.tkt_id = tsk.tkt_id WHERE tsk.sts_cd = 'A' AND tsk.chg_at >= DATE '2026-12-30' GROUP BY tkt_hdr.tkt_typ LIMIT 1000`
- **Standard `sql-block`**, refused: unknown column: tickets instead of leave; `frm_dt` on `tkt_hdr`; counts rows, not days. [join, name, date, shape]
  `SELECT tkt_typ AS leave_type, COUNT(*) AS total_days FROM tkt_hdr JOIN tkt_sts_hist ON tkt_hdr.tkt_id = tkt_sts_hist.tkt_id WHERE tkt_hdr.tkt_id IN ( SELECT lv_id FROM lv_req WHERE emp_id IN (SELECT emp_id FROM emp_mst WHERE is_del = 'N' AND term_dt > '2026-12-30') ) AND tkt_hdr.sts_cd = 'A' AND tkt_hdr.frm_dt >= '2026-12-30' GROUP BY tkt_typ`

#### bigshop-easy E10: Who are the 5 highest paid people working for us today? Show the name and the current annual salary.

Reference: `SELECT e.emp_nm, s.ann_sal FROM emp_mst e JOIN emp_sal_hist s ON s.emp_id=e.emp_id AND s.eff_to IS NULL WHERE e.is_del='N' AND e.term_dt IS NULL ORDER BY s.ann_sal DESC, e.emp_nm LIMIT 5`

- **Standard `json`** (kept form), db 42703: `emp_mst` not joined; `eff_from = today`. [join, name, rule, date]
  `SELECT emp_nm, ann_sal FROM emp_sal_hist WHERE eff_from = '2026-12-30' ORDER BY ann_sal DESC LIMIT 5;`
- **Standard `sql-block`**, wrong (5 rows, 5 expected): `eff_from <= today` instead of `eff_to IS NULL`; people who left kept. [rule, date]
  `SELECT emp_mst.emp_nm, emp_sal_hist.ann_sal FROM emp_mst JOIN emp_sal_hist ON emp_mst.emp_id = emp_sal_hist.emp_id WHERE emp_mst.is_del = 'N' AND emp_sal_hist.eff_from <= '2026-12-30' ORDER BY emp_sal_hist.ann_sal DESC LIMIT 5`
- **Light `sql-block`** (kept form), refused: unknown column: `e.ann_sal` does not exist; `eff_to >= today` drops the current row (`eff_to` is empty). [name, rule, del]
  `SELECT e.emp_nm, e.ann_sal FROM public.emp_mst e JOIN public.emp_sal_hist esh ON e.emp_id = esh.emp_id WHERE esh.eff_from <= '2026-12-30' AND esh.eff_to >= '2026-12-30' ORDER BY esh.ann_sal DESC LIMIT 5`
- **Light `json`**, wrong (5 rows, 5 expected): `eff_from <= today` instead of `eff_to IS NULL`; people who left kept. [rule, del]
  `SELECT e.emp_nm, es.ann_sal FROM public.emp_mst e JOIN public.emp_sal_hist es ON e.emp_id = es.emp_id WHERE es.eff_from <= '2026-12-30' ORDER BY es.ann_sal DESC LIMIT 5`

#### bigshop-easy E11: How many people working for us today belong directly to each department? Show the department name; leave out departments with nobody.

Reference: `SELECT d.dept_nm, count(*) FROM emp_mst e JOIN dept_mst d ON d.dept_id=e.dept_id WHERE e.is_del='N' AND e.term_dt IS NULL GROUP BY d.dept_nm`

- **Standard `json`** (kept form), wrong (14 rows, 14 expected): people who left kept (`hire_dt` filter instead of `term_dt IS NULL`). [rule, date]
  `SELECT d.dept_nm, COUNT(e.emp_id) AS emp_count FROM public.dept_mst d JOIN public.emp_mst e ON d.dept_id = e.dept_id AND e.is_del = 'N' WHERE e.hire_dt <= DATE '2026-12-30' + INTERVAL '1 day' GROUP BY d.dept_nm ORDER BY d.dept_nm;`
- **Standard `sql-block`**, wrong (0 rows, 14 expected): `term_dt > today` instead of `term_dt IS NULL`. [rule, date]
  `SELECT d.dept_nm AS dept_name, COUNT(DISTINCT e.emp_id) AS emp_count FROM public.emp_mst e JOIN public.dept_mst d ON e.dept_id = d.dept_id WHERE e.is_del = 'N' AND e.term_dt > '2026-12-30' GROUP BY d.dept_nm ORDER BY d.dept_nm`
- **Light `sql-block`** (kept form), wrong (14 rows, 14 expected): deleted employees kept; otherwise right. [del]
  `SELECT d.dept_nm, COUNT(e.emp_id) AS emp_count FROM public.emp_mst e JOIN public.dept_mst d ON e.dept_id = d.dept_id WHERE e.hire_dt <= '2026-12-30' AND e.term_dt IS NULL GROUP BY d.dept_nm HAVING COUNT(e.emp_id) > 0`
- **Light `json`**, wrong (10 rows, 14 expected): no `term_dt IS NULL`; `LIMIT 10` returns 10 of 14 departments. [del, rule, limit]
  `SELECT d.dept_nm, COUNT(e.emp_id) FROM dept_mst d JOIN emp_mst e ON d.dept_id = e.dept_id WHERE e.hire_dt <= '2026-12-30' GROUP BY d.dept_nm ORDER BY COUNT(e.emp_id) DESC LIMIT 10`

#### bigshop-easy E12: Which 10 products have the most units on hand across all warehouses? Show the product name and the number of units; if two are level, take the name that comes first.

Reference: `SELECT p.prd_nm, sum(s.on_hand) FROM stk_bal s JOIN prd_mst p ON p.prd_id=s.prd_id WHERE p.is_del='N' GROUP BY p.prd_nm ORDER BY 2 DESC, 1 LIMIT 10`

- **Standard `json`** (kept form), refused: unknown column: reads stock movements; `stk_bal` not joined; date filter; no `SUM`. [join, name, date, shape]
  `SELECT prd_nm, stk_bal.on_hand FROM public.stk_mv mv JOIN public.prd_mst prd ON mv.prd_id = prd.prd_id WHERE mv.mv_dt >= '2026-12-30' ORDER BY prd_nm ASC, stk_bal.on_hand DESC LIMIT 10;`
- **Standard `sql-block`**, wrong (10 rows, 10 expected): no `SUM` and no `GROUP BY`: one stock row per line. [shape, filt]
  `SELECT p.prd_nm AS product_name, stk_bal.on_hand AS units_on_hand FROM public.stk_bal stk_bal JOIN public.prd_mst p ON stk_bal.prd_id = p.prd_id WHERE stk_bal.whs_id IS NOT NULL AND stk_bal.on_hand > 0 AND p.is_del = 'N' ORDER BY stk_bal.on_hand DESC, p.prd_nm ASC LIMIT 10`

#### bigshop-easy E13: How many stock movements dated in 2026 were receipts, how many were issues and how many were adjustments? One row per kind, with its name.

Reference: `SELECT CASE mv_typ WHEN 'IN' THEN 'Receipt' WHEN 'OUT' THEN 'Issue' ELSE 'Adjustment' END, count(*) FROM stk_mv WHERE mv_dt>='2026-01-01' AND mv_dt<'2027-01-01' GROUP BY 1`

- **Standard `json`** (kept form), wrong (3 rows, 3 expected): movements from today only; otherwise right shape. [date]
  `SELECT 'Receipt' as mov_type, COUNT(*) as cnt FROM stk_mv WHERE mv_typ = 'IN' AND mv_dt >= DATE '2026-12-30' UNION ALL SELECT 'Issue' as mov_type, COUNT(*) as cnt FROM stk_mv WHERE mv_typ = 'OUT' AND mv_dt >= DATE '2026-12-30' UNION ALL SELECT 'Adjustment' as mov_type, COUNT(*) as cnt FROM stk_mv WHERE mv_typ = 'ADJ' AND mv_dt >= DATE '2026-12-30';`
- **Standard `sql-block`**, refused: not one SELECT: three statements; movements from today only. [syntax, date]
  `SELECT 'Receipts' AS movement_type, COUNT(*) AS count FROM stk_mv WHERE mv_typ = 'IN' AND mv_dt >= DATE '2026-12-30' GROUP BY 1; SELECT 'Issues' AS movement_type, COUNT(*) AS count FROM stk_mv WHERE mv_typ = 'OUT' AND mv_dt >= DATE '2026-12-30' GROUP BY 1; SELECT 'Adjustments' AS movement_type, COUNT(*) AS count FROM stk_mv WHERE mv_typ = 'ADJ' AND mv_dt >= DATE '2026-12-30' GROUP BY 1`
- **Light `sql-block`** (kept form), refused: unknown table: `stk_mov` does not exist; `mv_dt = today`. [name, date, shape]
  `SELECT 'Receipts' AS movement_type, COUNT(*) AS count FROM stk_mov WHERE mv_dt = '2026-12-30' AND mv_typ = 'IN' UNION ALL SELECT 'Issues' AS movement_type, COUNT(*) AS count FROM stk_mov WHERE mv_dt = '2026-12-30' AND mv_typ = 'OUT' UNION ALL SELECT 'Adjustments' AS movement_type, COUNT(*) AS count FROM stk_mov WHERE mv_dt = '2026-12-30' AND mv_typ = 'ADJ'`
- **Light `json`**, refused: unknown table: `stk_mov` does not exist; three columns where three rows were asked. [name, shape]
  `SELECT COUNT(CASE WHEN mv_typ = 'IN' THEN 1 END) AS receipts, COUNT(CASE WHEN mv_typ = 'OUT' THEN 1 END) AS issues, COUNT(CASE WHEN mv_typ = 'ADJ' THEN 1 END) AS adjustments FROM stk_mov WHERE mv_dt BETWEEN '2026-01-01' AND '2026-12-30'`

#### bigshop-easy E14: How many support tickets were opened in 2026 at each priority?

Reference: `SELECT prty_cd, count(*) FROM tkt_hdr WHERE is_del='N' AND opn_at>='2026-01-01' AND opn_at<'2027-01-01' GROUP BY prty_cd`

- **Standard `json`** (kept form), wrong (0 rows, 4 expected): tickets from today only, joined to employees. [date, join]
  `SELECT tkt_hdr.prty_cd, COUNT(*) AS num_tickets FROM public.tkt_hdr tkt_hdr JOIN public.emp_mst e ON tkt_hdr.asgn_id = e.emp_id WHERE tkt_hdr.opn_at >= '2026-12-30' AND tkt_hdr.is_del = 'N' GROUP BY tkt_hdr.prty_cd ORDER BY tkt_hdr.prty_cd;`
- **Standard `sql-block`**, wrong (0 rows, 4 expected): open tickets from today only, joined to employees. [date, filt, join]
  `SELECT tkt_hdr.prty_cd, COUNT(*) AS num_tickets FROM public.tkt_hdr tkt_hdr JOIN public.emp_mst emp ON tkt_hdr.asgn_id = emp.emp_id WHERE tkt_hdr.sts_cd = 'O' AND tkt_hdr.opn_at >= DATE '2026-12-30' AND tkt_hdr.is_del = 'N' GROUP BY tkt_hdr.prty_cd`
- **Light `sql-block`** (kept form), refused: unknown column: `t1.sla_pol.prty_cd` is not a name; December only. [name, date, del]
  `SELECT t1.sla_pol.prty_cd, COUNT(t1.tkt_id) AS num_tickets FROM tkt_hdr t1 WHERE t1.is_del = 'N' AND t1.opn_at >= '2026-12-01' AND t1.opn_at < '2027-01-01' GROUP BY t1.sla_pol.prty_cd`
- **Light `json`**, wrong (0 rows, 4 expected): tickets from today only; unneeded join. [date, join, del]
  `SELECT T1.prty_cd, COUNT(T1.tkt_id) FROM tkt_hdr AS T1 INNER JOIN sla_pol AS T2 ON T1.prty_cd = T2.prty_cd WHERE T1.opn_at >= '2026-12-30' GROUP BY T1.prty_cd`

#### bigshop-easy E15: How many support tickets are not closed yet, in each status? Show the name of the status.

Reference: `SELECT k.descr, count(*) FROM tkt_hdr t JOIN lkp_cd k ON k.lkp_typ='TKT_STS' AND k.cd=t.sts_cd WHERE t.is_del='N' AND t.sts_cd<>'C' GROUP BY k.descr`

- **Standard `json`** (kept form), refused: unknown column: `tkt_dt` does not exist; invented status codes; code, not name. [name, date, code, filt, join]
  `SELECT tkt_hdr.sts_cd, COUNT(*) AS num_tickets FROM public.tkt_hdr tkt_hdr JOIN public.emp_mst emp ON tkt_hdr.asgn_id = emp.emp_id WHERE tkt_hdr.is_del = 'N' AND tkt_hdr.cls_at IS NULL AND tkt_hdr.sts_cd IN ('A', 'P', 'R') AND tkt_hdr.tkt_dt >= DATE '2026-12-30' GROUP BY tkt_hdr.sts_cd ORDER BY tkt_hdr.sts_cd;`
- **Standard `sql-block`**, refused: unreadable SQL: `; LIMIT`; invented status codes; code, not name. [syntax, code, filt, join]
  `SELECT tkt_hdr.sts_cd, COUNT(*) AS num_tickets FROM public.tkt_hdr tkt_hdr JOIN public.emp_mst emp ON tkt_hdr.asgn_id = emp.emp_id WHERE tkt_hdr.is_del = 'N' AND tkt_hdr.sts_cd IN ('A', 'P', 'R') AND tkt_hdr.cls_at IS NULL GROUP BY tkt_hdr.sts_cd; LIMIT 1000`
- **Light `sql-block`** (kept form), wrong (0 rows, 2 expected): joins status history and keeps changes from today; code, not name; closed tickets not left out. [join, date, code]
  `SELECT t2.sts_cd, COUNT(*) AS num_tickets FROM tkt_hdr AS t1 JOIN tkt_sts_hist AS t2 ON t1.tkt_id = t2.tkt_id WHERE t1.is_del = 'N' AND t2.chg_at >= '2026-12-30' GROUP BY t2.sts_cd`
- **Light `json`**, wrong (0 rows, 2 expected): joins status history and keeps changes from today; code, not name; closed tickets not left out. [join, date, code]
  `SELECT t2.sts_cd AS status, COUNT(*) AS count FROM tkt_hdr AS t1 INNER JOIN tkt_sts_hist AS t2 ON t1.tkt_id = t2.tkt_id WHERE t1.is_del = 'N' AND t2.chg_at >= '2026-12-30' GROUP BY t2.sts_cd`

#### bigshop-easy E16: For each customer segment, what is the average credit limit of the customers who have a limit set? Show the segment name and the average to 2 decimals.

Reference: `SELECT s.seg_nm, round(avg(c.cr_lmt),2) FROM cust_mst c JOIN cust_seg_lkp s ON s.seg_cd=c.seg_cd WHERE c.is_del='N' AND c.cr_lmt IS NOT NULL GROUP BY s.seg_nm`

- **Standard `json`** (kept form), refused: unreadable SQL: aliases in single quotes; `; LIMIT`; lookup not joined; invented segment codes. [syntax, join, filt]
  `SELECT seg_nm AS 'segment_name', AVG(cr_lmt) AS 'avg_credit_limit' FROM cust_mst WHERE cr_lmt IS NOT NULL AND is_del = 'N' AND seg_cd IN ('A', 'B', 'C', 'D', 'E') GROUP BY seg_nm ORDER BY seg_nm; LIMIT 1000;`
- **Standard `sql-block`**, refused: unreadable SQL: aliases in single quotes; `cr_lmt != ''` on a number. [syntax, shape]
  `SELECT seg_nm AS 'segment_name', AVG(CAST(cr_lmt AS NUMERIC(12,2))) AS 'avg_credit_limit' FROM cust_mst cm JOIN cust_seg_lkp csl ON cm.seg_cd = csl.seg_cd WHERE cm.is_del = 'N' AND cr_lmt != '' GROUP BY seg_nm LIMIT 1000`
- **Light `sql-block`** (kept form), refused: unknown column: `c.seg_nm` without the lookup join; joins employees and filters on `term_dt`. [name, join, filt]
  `SELECT c.seg_nm, AVG(c.cr_lmt) AS avg_cr_lmt FROM cust_mst c JOIN emp_mst e ON c.acct_mgr_id = e.emp_id WHERE c.cr_lmt IS NOT NULL AND e.term_dt > '2026-12-30' GROUP BY c.seg_nm`
- **Light `json`**, refused: unknown column: `c.seg_nm` without the lookup join. [name, join]
  `SELECT c.seg_nm, AVG(c.cr_lmt) FROM cust_mst c WHERE c.cr_lmt IS NOT NULL AND c.is_del = 'N' GROUP BY c.seg_nm ORDER BY AVG(c.cr_lmt) DESC LIMIT 10`

#### bigshop-easy E17: How many customers have a credit limit above 1500000 rupees?

Reference: `SELECT count(*) FROM cust_mst WHERE is_del='N' AND cr_lmt>1500000`

- **Standard `sql-block`**, wrong (1 rows, 1 expected): counts customers with an open ticket, not all customers over the limit. [join, filt]
  `SELECT COUNT(DISTINCT cust_id) AS customer_count FROM ( SELECT DISTINCT tkt_hdr.cust_id FROM public.tkt_hdr tkt_hdr JOIN public.cust_mst c ON tkt_hdr.cust_id = c.cust_id WHERE c.is_del = 'N' AND c.cr_lmt > 1500000 AND tkt_hdr.sts_cd = 'O' AND tkt_hdr.prty_cd IS NOT NULL ) AS active_customers`
- **Light `sql-block`** (kept form), wrong (1 rows, 1 expected): deleted customers kept; otherwise the reference query. [del]
  `SELECT COUNT(DISTINCT cust_id) FROM cust_mst WHERE cr_lmt > 1500000`
- **Light `json`**, db 42703: `cr_dt` does not exist, in a date filter nobody asked for. [name, date]
  `SELECT COUNT(DISTINCT cust_id) FROM cust_mst WHERE cr_lmt > 1500000 AND is_del = 'N' AND cr_dt <= '2026-12-30'`

#### bigshop-easy E18: How many suppliers do we have in each country? Show the country name.

Reference: `SELECT n.cntry_nm, count(*) FROM supp_mst s JOIN cntry_mst n ON n.cntry_cd=s.cntry_cd WHERE s.is_del='N' GROUP BY n.cntry_nm`

- **Standard `json`** (kept form), refused: unknown column: lists suppliers instead of counting by country; extra `EXISTS` on purchase tables with `ph` out of scope. [shape, join, filt, name]
  `SELECT s.supp_nm, c.cntry_nm FROM public.supp_mst s JOIN public.cntry_mst c ON s.cntry_cd = c.cntry_cd WHERE s.is_del = 'N' AND EXISTS (SELECT 1 FROM public.po_hdr ph WHERE ph.supp_id = s.supp_id) AND EXISTS (SELECT 1 FROM public.po_ln pl WHERE pl.po_id = ph.po_id) ORDER BY s.supp_nm, c.cntry_nm LIMIT 1000;`
- **Light `sql-block`** (kept form), wrong (1 rows, 5 expected): `cntry_nm = 'India'` added; deleted suppliers kept. [filt, del]
  `SELECT c.cntry_nm, COUNT(s.supp_id) AS num_suppliers FROM cntry_mst c JOIN supp_mst s ON c.cntry_cd = s.cntry_cd WHERE c.cntry_nm = 'India' GROUP BY c.cntry_nm`
- **Light `json`**, wrong (5 rows, 5 expected): deleted suppliers kept; `LIMIT 10`. [del, limit]
  `SELECT T1.cntry_nm, COUNT(T2.supp_id) FROM cntry_mst AS T1 INNER JOIN supp_mst AS T2 ON T1.cntry_cd = T2.cntry_cd GROUP BY T1.cntry_nm ORDER BY COUNT(T2.supp_id) DESC LIMIT 10`

#### bigshop-easy E19: How many purchase orders, of any status, are dated in each quarter of 2026? Show the quarter as a number from 1 to 4.

Reference: `SELECT extract(quarter FROM po_dt)::int, count(*) FROM po_hdr WHERE po_dt>='2026-01-01' AND po_dt<'2027-01-01' GROUP BY 1`

- **Standard `json`** (kept form), db 22007: reads `ord_hdr_arch`, not `po_hdr`; quarter computed from today and compared with text. [join, shape, date]
  `SELECT CASE WHEN DATE_TRUNC('quarter', '2026-12-30') = '2026-Q4' THEN 4 WHEN DATE_TRUNC('quarter', '2026-12-30') = '2026-Q3' THEN 3 WHEN DATE_TRUNC('quarter', '2026-12-30') = '2026-Q2' THEN 2 WHEN DATE_TRUNC('quarter', '2026-12-30') = '2026-Q1' THEN 1 ELSE 0 END AS quarter_num, COUNT(DISTINCT o_id) AS order_count FROM public.ord_hdr_arch WHERE o_dt >= DATE '2026-01-01' AND o_dt <= DATE '2026-12-30' GROUP BY CASE WHEN [...]`
- **Standard `sql-block`**, db 42883: computes the quarter from today, not from `po_dt`; `date - text`; status filter. [date, shape, filt, syntax]
  `SELECT CASE WHEN EXTRACT(EPOCH FROM (CURRENT_DATE - '2026-12-30')) / 86400 <= 59 THEN 1 WHEN EXTRACT(EPOCH FROM (CURRENT_DATE - '2026-12-30')) / 86400 <= 118 THEN 2 WHEN EXTRACT(EPOCH FROM (CURRENT_DATE - '2026-12-30')) / 86400 <= 175 THEN 3 ELSE 4 END AS quarter, COUNT(*) AS count FROM public.po_hdr po WHERE po.po_dt >= DATE '2026-01-01' AND po.po_dt < DATE '2027-01-01' AND (po.sts_cd = 'O' OR po.sts_cd = 'R') GROUP [...]`

#### bigshop-easy E20: Looking only at money received in Indian rupees during 2026, what is the total amount for each payment method? Show the method's name.

Reference: `SELECT k.descr, sum(r.rcpt_amt) FROM pay_rcpt r JOIN lkp_cd k ON k.lkp_typ='PAY_MODE' AND k.cd=r.mode_cd WHERE r.cur_cd='INR' AND r.rcpt_dt>='2026-01-01' AND r.rcpt_dt<'2027-01-01' GROUP BY k.descr`

- **Standard `json`** (kept form), refused: unknown column: `pay_amt` does not exist; date filter; currency codes used as payment methods. [name, date, filt, code, join]
  `SELECT DISTINCT p.mode_cd AS method_name, SUM(p.pay_amt) AS total_amount FROM public.pay_rcpt p JOIN public.cur_mst c ON p.cur_cd = c.cur_cd WHERE p.rcpt_dt >= '2026-12-30' AND p.mode_cd IN ('INR', 'USD', 'EUR', 'GBP', 'AUD', 'CAD', 'JPY', 'HKD', 'SGD', 'NOK', 'DKK', 'SEK', 'NZD', 'MXN', 'CNY', 'BRL', 'ZAR', 'TRY', 'RUB') GROUP BY p.mode_cd;`
- **Standard `sql-block`**, refused: unknown column: `p.mode_nm` does not exist (name is in `lkp_cd`); date after today; invented codes. [name, date, filt, join, code]
  `SELECT p.mode_nm AS method_name, SUM(p.pay_amt) AS total_amount FROM public.pay_rcpt p JOIN public.cust_mst c ON p.cust_id = c.cust_id JOIN public.cur_mst cur ON p.cur_cd = cur.cur_cd WHERE p.rcpt_dt >= '2026-12-30' + INTERVAL '1 day' AND p.mode_cd IN ('EFT', 'BANK') AND cur.cur_nm IN ('INR', 'INR') GROUP BY p.mode_cd, p.mode_nm LIMIT 1000`
- **Light `sql-block`** (kept form), wrong (4 rows, 4 expected): code, not name; joins `pay_alloc`, which repeats receipts in the sum. [code, join, shape]
  `SELECT p.mode_cd, SUM(p.rcpt_amt) AS total_amount FROM pay_rcpt p JOIN pay_alloc pa ON p.rcpt_id = pa.rcpt_id WHERE p.cur_cd = 'INR' AND p.rcpt_dt >= '2026-01-01' AND p.rcpt_dt < '2027-01-01' GROUP BY p.mode_cd`
- **Light `json`**, wrong (4 rows, 4 expected): code, not name; otherwise the reference query. [code]
  `SELECT p.mode_cd AS payment_method, SUM(p.rcpt_amt) AS total_amount FROM pay_rcpt p WHERE p.cur_cd = 'INR' AND p.rcpt_dt >= '2026-01-01' AND p.rcpt_dt < '2027-01-01' GROUP BY p.mode_cd ORDER BY total_amount DESC LIMIT 10`

#### bigshop-easy E21: Across all goods received in 2026, what is the total quantity received and the total quantity rejected?

Reference: `SELECT sum(l.rcv_qty), sum(l.rej_qty) FROM grn_ln l JOIN grn_hdr h ON h.grn_id=l.grn_id WHERE h.rcv_dt>='2026-01-01' AND h.rcv_dt<'2027-01-01'`

- **Standard `json`** (kept form), cut off: a `UNION ALL` list of years until the limit. [loop, join]
  `{"sql":"WITH prev_year AS (SELECT '2025'::date as bdgt_mth UNION ALL SELECT '2024'::date UNION ALL SELECT '2023'::date UNION ALL SELECT '2022'::date UNION ALL SELECT '2021'::date UNION ALL SELECT '2020'::date UNION ALL SELECT '2019'::date UNION ALL SELECT '2018'::date UNION ALL SELECT '2017'::date UNION ALL SELECT '2016'::date UNION ALL SELECT '2015'::date UNION ALL SELECT '2014'::date UNION ALL SELECT '2013'::date U [...]`
- **Standard `sql-block`**, db 22P02: invented values `'GRN_001'`; `grn_hdr` not joined; `ln_qty` does not exist. [filt, name, join, date]
  `SELECT SUM(CASE WHEN ln_no IN ('GRN_001', 'GRN_002') THEN ln_qty END) AS total_received_qty, SUM(CASE WHEN ln_no IN ('GRN_003', 'GRN_004') THEN ln_qty END) AS total_rejected_qty FROM grn_ln WHERE ln_no IN ('GRN_001', 'GRN_002', 'GRN_003', 'GRN_004')`
- **Light `sql-block`** (kept form), db 42703: `rcv_dt` is on `grn_hdr`, not joined. [name, join]
  `SELECT SUM(CASE WHEN ln_no IS NOT NULL THEN rcv_qty ELSE 0 END) AS total_received, SUM(CASE WHEN ln_no IS NOT NULL THEN rej_qty ELSE 0 END) AS total_rejected FROM grn_ln WHERE rcv_dt >= '2026-01-01' AND rcv_dt < '2027-01-01'`
- **Light `json`**, db 42703: `rcv_dt` is on `grn_hdr`, not joined; December only. [name, join, date]
  `SELECT SUM(CASE WHEN ln_no IS NOT NULL THEN rcv_qty ELSE 0 END) AS total_received, SUM(CASE WHEN ln_no IS NOT NULL THEN rej_qty ELSE 0 END) AS total_rejected FROM grn_ln WHERE rcv_dt >= '2026-12-01' AND rcv_dt < '2027-01-01'`

#### bigshop-easy E22: Which 5 customers have the most sales orders dated in 2026, counting every status? Show the customer name and the number of orders; if two are level, take the name that comes first.

Reference: `SELECT c.cust_nm, count(*) FROM ord_hdr o JOIN cust_mst c ON c.cust_id=o.cust_id WHERE o.is_del='N' AND c.is_del='N' AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY c.cust_nm ORDER BY 2 DESC, 1 LIMIT 5`

- **Standard `json`** (kept form), refused: comment: reads tickets instead of orders; `--` comment; no 2026 filter. [join, syntax, filt]
  `SELECT tkt_hdr.cust_id, c.cust_nm, COUNT(DISTINCT o.o_id) AS num_orders FROM public.tkt_hdr tkt_hdr JOIN public.cust_mst c ON tkt_hdr.cust_id = c.cust_id WHERE tkt_hdr.prty_cd IS NULL -- Only active tickets (no priority) AND tkt_hdr.sts_cd IN ('C', 'O', 'W') AND tkt_hdr.o_id IS NOT NULL AND tkt_hdr.cust_id IS NOT NULL GROUP BY tkt_hdr.cust_id, c.cust_nm ORDER BY num_orders DESC, c.cust_nm ASC LIMIT 5;`
- **Standard `sql-block`**, db 42P10: orders from today only; joins channel on currency; `DISTINCT` with `ORDER BY`. [date, join, shape, syntax]
  `SELECT DISTINCT c.cust_nm AS customer_name, COUNT(DISTINCT o.o_id) AS order_count FROM public.cust_mst c JOIN public.chnl_lkp ch ON c.cur_cd = ch.chnl_cd JOIN public.ord_hdr o ON c.cust_id = o.cust_id AND o.o_dt >= DATE '2026-12-30' AND o.o_dt <= DATE '2026-12-30' + INTERVAL '1 day' WHERE c.is_del = 'N' GROUP BY c.cust_nm, ch.chnl_cd ORDER BY order_count DESC, c.cust_id ASC LIMIT 5`
- **Light `sql-block`** (kept form), wrong (5 rows, 5 expected): deleted rows kept; period ends at 2026-12-30. [del, date]
  `SELECT c.cust_nm, COUNT(o.o_id) AS num_orders FROM cust_mst c JOIN ord_hdr o ON c.cust_id = o.cust_id WHERE o.o_dt >= '2026-01-01' AND o.o_dt <= '2026-12-30' GROUP BY c.cust_id ORDER BY num_orders DESC, c.cust_nm ASC LIMIT 5`
- **Light `json`**, wrong (5 rows, 5 expected): deleted rows kept; period ends at 2026-12-30. [del, date]
  `SELECT c.cust_nm, COUNT(o.o_id) FROM cust_mst c JOIN ord_hdr o ON c.cust_id = o.cust_id WHERE o.o_dt >= '2026-01-01' AND o.o_dt <= '2026-12-30' GROUP BY c.cust_nm ORDER BY COUNT(o.o_id) DESC LIMIT 5`

## Result files

- `docs/analysis/local-models-run-20261230-225458-shop-bigshop-easy-o512.json` and `.md` (`0fdee2e`, `sql-block`)
- `docs/analysis/local-models-run-20261230-230643-shop-bigshop-easy-o512.json` and `.md` (`e1e302b`, `json`)

Not run: `bigshop-hard`, SQL Server, the combined winners.

After the runs: no `dbsc-app` process, no listener of mine, no `dbsc-model-test-*` temp folder. `samples/model_test.py` was not changed.
