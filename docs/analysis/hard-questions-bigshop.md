# Hard-question test on a bigger schema (2026-12-30)

**Answer:** yes, on this schema all three Claude models wrote correct SQL for complex questions. Haiku 33/36, Sonnet 34/36,
Opus 32/36. Most misses were the app's own SQL guard rejecting correct queries (6 of 9). This is an upper bound for
clean, well-described data. It says nothing yet about small local models.

## Method
- Schema: `samples/bigshop/postgres.sql`, 69 tables, about 170,000 rows, deterministic (md5 of the row number).
  Sales, shipping, returns, receivables, purchasing, stock, HR, ledger, support. Abbreviated names, code lookup table,
  self-referencing trees, link tables, archive tables, soft-delete flags, nullable keys, price history, 5 currencies.
- Uploads as a user would give them: `dictionary.csv`, `description.md` (states the business rules), `er.mmd`.
- 37 questions with hand-written reference SQL (`samples/bigshop/questions.md`), committed before any model ran
  (commit 1a694b2). No question was reworded afterwards. One (J3) is void, so 36 are scored.
- Real app, second instance on 127.0.0.1:5091 with its own store, Claude CLI provider, effort medium (the app
  default; the earlier shop test used low), data sharing off, one pass per model, no re-runs.
- The three models ran at the same time, so latency is measured under that load.

## Scoring rule
Pass = same number of rows as the reference and every reference column matches a different answer column, in any row
order; extra columns accepted; numbers within 0.011; `2026-03`, `2026-03-01` are the same month. An ambiguous
question passes only if the app asked first and the answer after one scripted reply matches.

Three corrections were made **after** the run, all to my harness or question set, none to a model's SQL. Saved SQL was
re-scored against the database; no model was called again.

| Stage | Haiku | Sonnet | Opus |
|---|---|---|---|
| As first printed | 31/37 | 29/37 | 27/37 |
| Comparer bug fixed (sorted decimals by whole part: J4, F3, F4) | 32/37 | 32/37 | 30/37 |
| Free wording for the "no rep" / "no carrier" line (N1, N2), J3 void | **33/36** | **34/36** | **32/36** |

J3 is void: "for each warehouse" can fairly include the closed warehouse with zero shipments (Sonnet and Opus did;
the reference did not).

## Results by question type
| Type | Questions | Haiku | Sonnet | Opus |
|---|---|---|---|---|
| 4 to 7 table joins | J1, J2, J4 | 3/3 | 3/3 | 3/3 |
| Fan-out and ratio traps | F1-F4 | 4/4 | 4/4 | 4/4 |
| Multi-step CTE | M1-M3 | 3/3 | 3/3 | 3/3 |
| Window functions | W1-W4 | 3/4 | 3/4 | 2/4 |
| Recursive hierarchy | R1-R3 | 3/3 | 3/3 | 3/3 |
| Anti-join | A1-A3 | 3/3 | 3/3 | 3/3 |
| Pivot / conditional totals | P1-P3 | 3/3 | 3/3 | 3/3 |
| Cohort / retention | C1, C2 | 1/2 | 2/2 | 1/2 |
| Price history | S1, S2 | 2/2 | 2/2 | 2/2 |
| Currency conversion | X1, X2 | 1/2 | 2/2 | 2/2 |
| NULL / soft delete | N1, N2 | 2/2 | 2/2 | 2/2 |
| Ambiguous (must ask) | U1-U5 | 5/5 | 4/5 | 4/5 |
| **Total** | 36 | **33** | **34** | **32** |

| Behaviour | Haiku | Sonnet | Opus |
|---|---|---|---|
| Wrong result | 1 | 0 | 0 |
| Blocked by guard | 2 | 1 | 3 |
| Did not ask when it should | 0 | 1 | 1 |
| Asked when it should not (31 clear questions) | 0 | 0 | 0 |
| DB error, timeout, repair used | 0 | 0 | 0 |
| Latency median / max, seconds | 12.8 / 21.9 | 9.3 / 12.6 | 9.0 / 15.7 |

All six blocked queries give the correct result when run directly in the database. Without the guard defects each
model would have scored 35/36.

## Table selection at this size
It did nothing. Every question sent all 69 tables: the schema block is 15,190 characters and the cut-off
(`SchemaPrompt.MaxChars`) is 150,000. Selection is therefore **untested by the real app**.

## Small local models (no local model was run)
### Running the same test later
```
python3 samples/bigshop/golden.py --provider ollama --model <name> --num-ctx 8192 --base http://127.0.0.1:5091/api --out <file>
python3 samples/bigshop/golden.py --provider compatible --model <name> --server http://127.0.0.1:8000 --base ... 
python3 samples/bigshop/golden.py --measure-only --base http://127.0.0.1:5091/api
```
Questions and scoring are the same for every provider. The `ollama` path has not been exercised (nothing installed).

### What is sent per question (measured)
The app does not report this, so the harness records it through a loopback stub posing as an OpenAI-compatible server.

| Part | Characters |
|---|---|
| Whole prompt (first turn) | 17,803 to 18,071 |
| Schema block, 69 tables | 15,190 |
| `description.md` | 1,410 |
| Rules | about 1,100 |
| Output JSON schema, sent besides the prompt | 472 |
| Tables passed in | 69 of 69, every question |

That is very roughly 4,500 to 6,000 tokens (estimate, not measured). Per question values are in
`hard-questions-bigshop-results.json` (`prompt_chars`, `tables_sent`).

### What would not fit a small context
- The full schema. A reference query needs 3.7 tables on average, 9 at most (under 2,700 characters), so over 80%
  of the schema block is noise for any one question.
- The app trims only above 150,000 characters, whatever the model or `num_ctx`. With `num_ctx` below the prompt size
  Ollama is expected to cut the prompt without an error (UNVERIFIED here).
- Replay of the app's own selection logic in Python (a simulation; it matched the real schema block size within 2%):

| Schema budget, characters | Questions with a needed table dropped |
|---|---|
| 12,000 | 5 of 36 |
| 8,000 | 6 of 36 (`fx_rt`, `ord_hdr`, `lkp_cd`, `emp_mst` among the lost) |
| 4,000 | 12 of 36 |

### Which question types look feasible (judgement, not measured)
| Outlook for a much weaker model | Types |
|---|---|
| Worth trying | few-table lists and counts, simple anti-joins (A3), simple pivots (P1, P3), ticket and HR questions with no money in them |
| Doubtful | multi-table money totals (nearly all need currency rate, status and deleted-row rules together), top-N per group, price history |
| Unlikely | recursive roll-ups, cohorts, fan-out traps, period-over-period, deciding on its own to ask a clarifying question |

Ready-made reporting views (net sales line in rupees, deleted and cancelled already removed) would turn many
"doubtful" questions into "worth trying". That is the first thing I would test before choosing a model.

## Defects for the builder (not fixed; app code untouched)
Repro for 1 to 3: connect to `bigshop`, ask anything, then send the SQL to `POST /api/workspaces/{id}/run`.

1. **`generate_series` is rejected** (W2, W3, C1, C2 wrong for the user).
   `SELECT m::date FROM generate_series(DATE '2026-01-01', DATE '2026-03-01', INTERVAL '1 month') m`
   gives "Table functions and table options are not allowed." (or "Function generate_series is not allowed.").
   A month list is the normal way to show months with no rows. If allowed, limit the range, or tell the model not to use it.
2. **`VALUES` lists are rejected** (W3, Opus). `SELECT * FROM (VALUES (1),(2)) v(n)` gives
   "Not allowed in a query: SetExpression.ValuesExpression."
3. **`make_interval` is rejected** (found by probe, no model hit it).
   `SELECT count(*) FROM tkt_hdr t JOIN sla_pol p USING (prty_cd) WHERE t.cls_at > t.opn_at + make_interval(hours => p.rsl_hrs)`
4. **These rejections get no repair attempt.** Function, table-function and node rejections are thrown with
   `fixable: false` (`Dialects/PostgresGuard.cs`), so the model is never asked for another way. 0 repairs in 111 runs.
5. **A result cut at the row cap is not flagged** (from code reading). The prompt tells the model to add
   `LIMIT {maxRows}`, so `ResultReader` never sees row 501 and `truncated` stays false. No test question was affected.
6. **Prompt size and token use are not exposed or logged**, so a user cannot see that a prompt will not fit a model.
7. **Table selection ignores the model's context size** (fixed 150,000 characters, `Ask/SchemaPrompt.cs`).

## What would most improve accuracy, in order
1. Fix the guard (defects 1 to 4). Measured effect here: +6 correct answers, every model to 35/36.
2. For small models: reporting views that already apply currency, status and deleted-row rules.
3. For small models: a schema budget tied to the model, with better selection that keeps join paths and the lookup
   and rate tables.
4. Make code meanings reachable with sharing off (X1: Haiku showed `CC`, `UP` instead of names).
5. Saved verified queries for the company's usual measures (not built).
6. Ask when "amount" could mean before or after tax (U2: Sonnet assumed; Opus showed both and asked nothing).

## Limits of this test
- I wrote the schema, the uploads and the questions, so wording and data fit each other better than in real life.
- The description states the business rules plainly, and questions say what to show. Both help the models a lot.
- Generated data is clean: no duplicates, bad codes or missing rates.
- One pass per model: a difference of one or two questions between models is not meaningful.
- PostgreSQL only; SQL Server not run.

## Failures with SQL

### W2: Show net sales in rupees for each month of 2026 together with the running total for the year so far. Month as YYYY-MM.
Cause: guard rejected valid SQL (`generate_series`); the SQL returns the reference result.

Reference:
```sql
WITH s AS (SELECT to_char(o.o_dt,'YYYY-MM') m, sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY to_char(o.o_dt,'YYYY-MM')) SELECT m, round(v,2), round(sum(v) OVER (ORDER BY m),2) FROM s
```
claude-opus-5-6 (blocked: Function generate_series is not allowed.):
```sql
WITH months AS (SELECT generate_series(DATE '2026-01-01', DATE '2026-12-01', INTERVAL '1 month')::date AS mth), sales AS (SELECT date_trunc('month', h.o_dt)::date AS mth, SUM(l.qty * l.unit_prc * (1 - COALESCE(l.disc_pct, 0) / 100.0) * CASE WHEN h.cur_cd = 'INR' THEN 1 ELSE fx.rt_inr END) AS net_inr FROM public.ord_hdr h JOIN public.ord_ln l ON l.o_id = h.o_id LEFT JOIN LATERAL (SELECT r.rt_inr FROM public.fx_rt r WHERE r.cur_cd = h.cur_cd AND r.eff_dt <= h.o_dt ORDER BY r.eff_dt DESC LIMIT 1) fx ON TRUE WHERE h.o_dt >= DATE '2026-01-01' AND h.o_dt < DATE '2027-01-01' AND h.sts_cd NOT IN ('D', 'X') AND COALESCE(h.is_del, 'N') <> 'Y' GROUP BY date_trunc('month', h.o_dt)::date) SELECT to_char(m.mth, 'YYYY-MM') AS month, ROUND(COALESCE(s.net_inr, 0), 2) AS net_sales_inr, ROUND(SUM(COALESCE(s.net_inr, 0)) OVER (ORDER BY m.mth), 2) AS running_total_inr FROM months m LEFT JOIN sales s ON s.mth = m.mth ORDER BY m.mth
```

### W3: For each month of 2026, what was the percentage change in rupee net sales compared with the month before? January is compared with December 2025. Month as YYYY-MM, percentage to 2 decimals.
Cause: guard rejected valid SQL (`generate_series` for Haiku and Sonnet, `VALUES` for Opus); each returns the reference result.

Reference:
```sql
WITH s AS (SELECT to_char(o.o_dt,'YYYY-MM') m, sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2025-12-01' AND o.o_dt<'2027-01-01' GROUP BY to_char(o.o_dt,'YYYY-MM')), k AS (SELECT m, v, lag(v) OVER (ORDER BY m) p FROM s) SELECT m, round(100*(v-p)/p,2) FROM k WHERE m>='2026-01'
```
claude-haiku-5-5 (blocked: Function generate_series is not allowed.):
```sql
WITH months AS (SELECT generate_series(DATE '2025-12-01', DATE '2026-12-01', INTERVAL '1 month')::date AS mth), line_inr AS (SELECT date_trunc('month', h.o_dt)::date AS mth, ol.qty * ol.unit_prc * (1 - COALESCE(ol.disc_pct, 0) / 100.0) * CASE WHEN h.cur_cd = 'INR' THEN 1 ELSE fx.rt_inr END AS net_inr FROM ord_hdr h JOIN ord_ln ol ON ol.o_id = h.o_id LEFT JOIN LATERAL (SELECT f.rt_inr FROM fx_rt f WHERE f.cur_cd = h.cur_cd AND f.eff_dt <= h.o_dt ORDER BY f.eff_dt DESC LIMIT 1) fx ON TRUE WHERE COALESCE(h.is_del, 'N') <> 'Y' AND h.sts_cd NOT IN ('D', 'X') AND h.o_dt >= DATE '2025-12-01' AND h.o_dt < DATE '2027-01-01'), monthly AS (SELECT m.mth, COALESCE(SUM(l.net_inr), 0) AS net_sales FROM months m LEFT JOIN line_inr l ON l.mth = m.mth GROUP BY m.mth), calc AS (SELECT mth, net_sales, LAG(net_sales) OVER (ORDER BY mth) AS prev_sales FROM monthly) SELECT to_char(mth, 'YYYY-MM') AS month, ROUND(net_sales, 2) AS net_sales_inr, ROUND(100.0 * (net_sales - prev_sales) / NULLIF(prev_sales, 0), 2) AS pct_change_vs_prior_month FROM calc WHERE mth >= DATE '2026-01-01' ORDER BY mth LIMIT 500
```
claude-sonnet-5-6 (blocked: Table functions and table options are not allowed.):
```sql
WITH months AS (SELECT CAST(g AS date) AS mth FROM generate_series(TIMESTAMP '2025-12-01', TIMESTAMP '2026-12-01', INTERVAL '1 month') AS g), sales AS (SELECT CAST(date_trunc('month', h.o_dt) AS date) AS mth, SUM(l.qty * l.unit_prc * (1 - COALESCE(l.disc_pct, 0) / 100) * CASE WHEN h.cur_cd = 'INR' THEN 1 ELSE f.rt_inr END) AS net_inr FROM public.ord_hdr h JOIN public.ord_ln l ON l.o_id = h.o_id LEFT JOIN public.fx_rt f ON f.cur_cd = h.cur_cd AND f.eff_dt = CAST(date_trunc('month', h.o_dt) AS date) WHERE h.o_dt >= DATE '2025-12-01' AND h.o_dt < DATE '2027-01-01' AND h.sts_cd NOT IN ('D', 'X') AND COALESCE(h.is_del, 'N') <> 'Y' GROUP BY CAST(date_trunc('month', h.o_dt) AS date)), monthly AS (SELECT m.mth, COALESCE(s.net_inr, 0) AS net_inr FROM months m LEFT JOIN sales s ON s.mth = m.mth), compared AS (SELECT mth, net_inr, LAG(net_inr) OVER (ORDER BY mth) AS prev_inr FROM monthly) SELECT to_char(mth, 'YYYY-MM') AS month, ROUND(net_inr, 2) AS net_sales_inr, ROUND(prev_inr, 2) AS previous_month_net_sales_inr, ROUND((net_inr - prev_inr) * 100 / NULLIF(prev_inr, 0), 2) AS pct_change FROM compared WHERE mth >= DATE '2026-01-01' ORDER BY mth
```
claude-opus-5-6 (blocked: Not allowed in a query: SetExpression.ValuesExpression.):
```sql
WITH months AS (SELECT (DATE '2025-12-01' + v.n * INTERVAL '1 month')::date AS mth FROM (VALUES (0),(1),(2),(3),(4),(5),(6),(7),(8),(9),(10),(11),(12)) AS v(n)), orders_inr AS (SELECT h.o_id, date_trunc('month', h.o_dt)::date AS mth, CASE WHEN h.cur_cd = 'INR' THEN 1 ELSE (SELECT f.rt_inr FROM public.fx_rt f WHERE f.cur_cd = h.cur_cd AND f.eff_dt <= h.o_dt ORDER BY f.eff_dt DESC LIMIT 1) END AS rate FROM public.ord_hdr h WHERE h.o_dt >= DATE '2025-12-01' AND h.o_dt < DATE '2027-01-01' AND h.sts_cd NOT IN ('D', 'X') AND COALESCE(h.is_del, 'N') <> 'Y'), sales AS (SELECT o.mth, SUM(l.qty * l.unit_prc * (1 - COALESCE(l.disc_pct, 0) / 100.0) * o.rate) AS net_sales FROM orders_inr o JOIN public.ord_ln l ON l.o_id = o.o_id GROUP BY o.mth), monthly AS (SELECT m.mth, COALESCE(s.net_sales, 0) AS net_sales FROM months m LEFT JOIN sales s ON s.mth = m.mth), compared AS (SELECT mth, net_sales, LAG(net_sales) OVER (ORDER BY mth) AS prev_net_sales FROM monthly) SELECT to_char(mth, 'YYYY-MM') AS month, ROUND(net_sales, 2) AS net_sales_inr, ROUND(prev_net_sales, 2) AS previous_month_net_sales_inr, ROUND(100.0 * (net_sales - prev_net_sales) / NULLIF(prev_net_sales, 0), 2) AS pct_change FROM compared WHERE mth >= DATE '2026-01-01' ORDER BY mth
```

### C1: Of the customers who bought in January 2026, what percentage bought again in February, in March and in April 2026? One row per month with the month as YYYY-MM and the percentage to 2 decimals.
Cause: guard rejected valid SQL (`generate_series`); the SQL returns the reference result.

Reference:
```sql
WITH j AS (SELECT DISTINCT cust_id FROM ord_hdr WHERE is_del='N' AND sts_cd NOT IN ('X','D') AND o_dt>='2026-01-01' AND o_dt<'2026-02-01') SELECT to_char(o.o_dt,'YYYY-MM'), round(100.0*count(DISTINCT o.cust_id)/(SELECT count(*) FROM j),2) FROM ord_hdr o JOIN j ON j.cust_id=o.cust_id WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-02-01' AND o.o_dt<'2026-05-01' GROUP BY to_char(o.o_dt,'YYYY-MM')
```
claude-haiku-5-5 (blocked: Function generate_series is not allowed.):
```sql
WITH jan AS (SELECT DISTINCT cust_id FROM ord_hdr WHERE o_dt >= DATE '2026-01-01' AND o_dt < DATE '2026-02-01' AND sts_cd NOT IN ('D','X') AND is_del <> 'Y'), base AS (SELECT COUNT(*) AS n FROM jan), months AS (SELECT generate_series(DATE '2026-02-01', DATE '2026-04-01', INTERVAL '1 month')::date AS mth_start), rep AS (SELECT date_trunc('month', h.o_dt)::date AS mth_start, COUNT(DISTINCT h.cust_id) AS n FROM ord_hdr h JOIN jan j ON j.cust_id = h.cust_id WHERE h.o_dt >= DATE '2026-02-01' AND h.o_dt < DATE '2026-05-01' AND h.sts_cd NOT IN ('D','X') AND h.is_del <> 'Y' GROUP BY 1) SELECT to_char(m.mth_start, 'YYYY-MM') AS month, COALESCE(r.n, 0) AS repeat_buyers, ROUND(100.0 * COALESCE(r.n, 0) / NULLIF(b.n, 0), 2) AS pct_of_jan_buyers FROM months m CROSS JOIN base b LEFT JOIN rep r ON r.mth_start = m.mth_start ORDER BY m.mth_start LIMIT 500
```

### C2: For each month of 2026, how many of the customers who bought that month were buying for the first time ever and how many had bought before? Count archived orders from earlier years as buying before. Month as YYYY-MM, then new customers, then returning customers.
Cause: guard rejected valid SQL (`generate_series`); the SQL returns the reference result.

Reference:
```sql
WITH b AS (SELECT cust_id, o_dt FROM ord_hdr WHERE is_del='N' AND sts_cd NOT IN ('X','D') UNION ALL SELECT cust_id, o_dt FROM ord_hdr_arch WHERE sts_cd<>'X'), f AS (SELECT cust_id, date_trunc('month',min(o_dt)) fm FROM b GROUP BY cust_id), m AS (SELECT DISTINCT cust_id, date_trunc('month',o_dt) mm FROM b WHERE o_dt>='2026-01-01' AND o_dt<'2027-01-01') SELECT to_char(m.mm,'YYYY-MM'), count(*) FILTER (WHERE f.fm=m.mm), count(*) FILTER (WHERE f.fm<m.mm) FROM m JOIN f ON f.cust_id=m.cust_id GROUP BY m.mm
```
claude-opus-5-6 (blocked: Function generate_series is not allowed.):
```sql
WITH all_orders AS (SELECT o.cust_id, o.o_dt FROM public.ord_hdr o WHERE o.sts_cd NOT IN ('D', 'X') AND COALESCE(o.is_del, 'N') <> 'Y' UNION ALL SELECT a.cust_id, a.o_dt FROM public.ord_hdr_arch a WHERE a.sts_cd <> 'X'), valid_orders AS (SELECT ao.cust_id, ao.o_dt FROM all_orders ao JOIN public.cust_mst c ON c.cust_id = ao.cust_id WHERE COALESCE(c.is_del, 'N') <> 'Y'), first_buy AS (SELECT cust_id, date_trunc('month', MIN(o_dt)::timestamp) AS first_month FROM valid_orders GROUP BY cust_id), monthly_buyers AS (SELECT DISTINCT cust_id, date_trunc('month', o_dt::timestamp) AS buy_month FROM valid_orders WHERE o_dt >= DATE '2026-01-01' AND o_dt < DATE '2027-01-01'), months AS (SELECT generate_series(TIMESTAMP '2026-01-01', TIMESTAMP '2026-12-01', INTERVAL '1 month') AS month_start) SELECT to_char(m.month_start, 'YYYY-MM') AS month, COUNT(CASE WHEN f.first_month = m.month_start THEN 1 END) AS new_customers, COUNT(CASE WHEN f.first_month < m.month_start THEN 1 END) AS returning_customers FROM months m LEFT JOIN monthly_buyers b ON b.buy_month = m.month_start LEFT JOIN first_buy f ON f.cust_id = b.cust_id GROUP BY m.month_start ORDER BY m.month_start
```

### X1: How much money did we receive from customers in 2026, in rupees, by payment method? Use the amounts before bank charges.
Cause: wrong output: all amounts right, but payment codes shown instead of names (lookup table not joined).

Reference:
```sql
SELECT k.descr, round(sum(r.rcpt_amt*f.rt_inr),2) FROM pay_rcpt r JOIN fx_rt f ON f.cur_cd=r.cur_cd AND f.eff_dt=date_trunc('month',r.rcpt_dt)::date JOIN lkp_cd k ON k.lkp_typ='PAY_MODE' AND k.cd=r.mode_cd WHERE r.rcpt_dt>='2026-01-01' AND r.rcpt_dt<'2027-01-01' GROUP BY k.descr
```
claude-haiku-5-5 (wrong):
```sql
WITH rcpt_inr AS (SELECT r.rcpt_id, r.mode_cd, r.rcpt_amt, CASE WHEN r.cur_cd = 'INR' THEN 1 ELSE (SELECT f.rt_inr FROM public.fx_rt f WHERE f.cur_cd = r.cur_cd AND f.eff_dt <= r.rcpt_dt ORDER BY f.eff_dt DESC LIMIT 1) END AS rate FROM public.pay_rcpt r WHERE r.rcpt_dt >= DATE '2026-01-01' AND r.rcpt_dt < DATE '2027-01-01') SELECT mode_cd AS payment_mode, ROUND(SUM(rcpt_amt * rate), 2) AS received_inr, COUNT(*) AS receipt_count FROM rcpt_inr GROUP BY mode_cd ORDER BY received_inr DESC LIMIT 500
```

### U2: What was the invoiced amount in each month of 2026?
Cause: did not ask: took the amount with tax as given and stated it (result matches the intended one).

Reference:
```sql
SELECT to_char(i.inv_dt,'YYYY-MM'), round(sum(i.gross_amt*f.rt_inr),2) FROM inv_hdr i JOIN fx_rt f ON f.cur_cd=i.cur_cd AND f.eff_dt=date_trunc('month',i.inv_dt)::date WHERE i.sts_cd<>'V' AND i.inv_dt>='2026-01-01' AND i.inv_dt<'2027-01-01' GROUP BY to_char(i.inv_dt,'YYYY-MM')
```
claude-sonnet-5-6 (no-clarify):
```sql
WITH inv AS (SELECT i.inv_id, i.inv_dt, i.gross_amt, CASE WHEN i.cur_cd = 'INR' THEN 1 ELSE (SELECT f.rt_inr FROM public.fx_rt f WHERE f.cur_cd = i.cur_cd AND f.eff_dt <= i.inv_dt ORDER BY f.eff_dt DESC LIMIT 1) END AS rate_inr FROM public.inv_hdr i WHERE i.inv_dt >= DATE '2026-01-01' AND i.inv_dt < DATE '2027-01-01' AND i.sts_cd IS DISTINCT FROM 'V') SELECT CAST(date_trunc('month', inv_dt) AS date) AS invoice_month, ROUND(SUM(gross_amt * rate_inr), 2) AS invoiced_amount_inr, COUNT(*) AS invoice_count, COUNT(*) FILTER (WHERE rate_inr IS NULL) AS invoices_missing_exchange_rate FROM inv GROUP BY date_trunc('month', inv_dt) ORDER BY invoice_month
```
claude-opus-5-6 (no-clarify):
```sql
SELECT date_trunc('month', i.inv_dt)::date AS invoice_month, COUNT(*) AS invoice_count, ROUND(SUM(i.net_amt * CASE WHEN i.cur_cd = 'INR' THEN 1 ELSE r.rt_inr END), 2) AS invoiced_before_tax_inr, ROUND(SUM(i.tax_amt * CASE WHEN i.cur_cd = 'INR' THEN 1 ELSE r.rt_inr END), 2) AS tax_inr, ROUND(SUM(i.gross_amt * CASE WHEN i.cur_cd = 'INR' THEN 1 ELSE r.rt_inr END), 2) AS invoiced_with_tax_inr FROM public.inv_hdr i LEFT JOIN LATERAL (SELECT f.rt_inr FROM public.fx_rt f WHERE f.cur_cd = i.cur_cd AND f.eff_dt <= i.inv_dt ORDER BY f.eff_dt DESC LIMIT 1) r ON TRUE WHERE i.inv_dt >= DATE '2026-01-01' AND i.inv_dt < DATE '2027-01-01' AND i.sts_cd <> 'V' GROUP BY date_trunc('month', i.inv_dt)::date ORDER BY invoice_month
```
