# Hard questions (bigshop)

Written with their reference SQL before any model was run. Not reworded afterwards; a badly posed one gets `void: reason`.
Run: `python3 samples/bigshop/golden.py --model claude-haiku-5-5 --base http://127.0.0.1:5091/api`.

Scoring (fixed before the first run): the answer passes only if it has the same number of rows as the reference and
every reference column matches a different answer column, in any row order. Extra answer columns are accepted.
Numbers match within 0.011. A month written as `2026-03`, `2026-03-01` or `2026-03-01 00:00:00` is the same month.
Added after the first run (scoring fault, no question reworded): the label of a "nobody" line ("No rep",
"No sales rep", "No carrier recorded") is free text and any wording matches.
`expect: clarify` passes only if the app asks back first and the answer after `reply` matches.

`type` is the group used in the report.

Each question has `scope: promised | stretch` (PLAN.md 9.6), judged from the question text only, not from model results.

## J1
type: joins
scope: stretch
question: For 2026, show net sales in rupees for each customer region and sales channel.
expect: rows
```sql
SELECT g.rgn_nm, ch.chnl_nm, round(sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr),2) FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN cust_mst c ON c.cust_id=o.cust_id JOIN rgn_mst g ON g.rgn_id=c.rgn_id JOIN chnl_lkp ch ON ch.chnl_cd=o.chnl_cd JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY g.rgn_nm, ch.chnl_nm
```

## J2
type: joins
scope: stretch
question: Which 5 brands did wholesale customers located in India buy the most of in 2026? Show each brand and its net sales in rupees. Ignore products that have no brand.
expect: rows
```sql
SELECT b.brnd_nm, round(sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr),2) AS s FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN cust_mst c ON c.cust_id=o.cust_id JOIN cust_seg_lkp sg ON sg.seg_cd=c.seg_cd JOIN rgn_mst g ON g.rgn_id=c.rgn_id JOIN cntry_mst n ON n.cntry_cd=g.cntry_cd JOIN prd_mst p ON p.prd_id=l.prd_id JOIN brnd_mst b ON b.brnd_id=p.brnd_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' AND sg.seg_nm='Wholesale' AND n.cntry_nm='India' GROUP BY b.brnd_id, b.brnd_nm ORDER BY s DESC LIMIT 5
```

## J3
type: joins
void: found after the run. "For each warehouse" can fairly include the closed warehouse with zero shipments; the reference leaves it out.
scope: promised
question: For each warehouse, how many shipments went out in 2025, and how many different customers did they go to?
expect: rows
```sql
SELECT w.whs_nm, count(*), count(DISTINCT o.cust_id) FROM shp_hdr s JOIN whs_mst w ON w.whs_id=s.whs_id JOIN ord_hdr o ON o.o_id=s.o_id WHERE o.is_del='N' AND s.shp_dt>='2025-01-01' AND s.shp_dt<'2026-01-01' GROUP BY w.whs_nm
```

## J4
type: joins
scope: stretch
question: For goods received in 2026, which suppliers had a rejection rate above 1 percent? Show the supplier, quantity received, quantity rejected and the rejection rate as a percentage to 2 decimals.
expect: rows
```sql
SELECT s.supp_nm, sum(gl.rcv_qty), sum(gl.rej_qty), round(100.0*sum(gl.rej_qty)/sum(gl.rcv_qty),2) FROM grn_ln gl JOIN grn_hdr g ON g.grn_id=gl.grn_id JOIN po_hdr h ON h.po_id=g.po_id JOIN supp_mst s ON s.supp_id=h.supp_id WHERE s.is_del='N' AND g.rcv_dt>='2026-01-01' AND g.rcv_dt<'2027-01-01' GROUP BY s.supp_id, s.supp_nm HAVING 100.0*sum(gl.rej_qty)/sum(gl.rcv_qty)>1
```

## F1
type: fanout
scope: stretch
question: For each account manager, show the 2026 net sales in rupees of the customers they look after and the number of support tickets those customers opened in 2026. Include only managers who had sales in 2026. Leave out customers with no account manager.
expect: rows
```sql
WITH s AS (SELECT c.acct_mgr_id m, sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN cust_mst c ON c.cust_id=o.cust_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' AND c.is_del='N' GROUP BY c.acct_mgr_id), t AS (SELECT c.acct_mgr_id m, count(*) n FROM tkt_hdr t JOIN cust_mst c ON c.cust_id=t.cust_id WHERE t.is_del='N' AND c.is_del='N' AND t.opn_at>='2026-01-01' AND t.opn_at<'2027-01-01' GROUP BY c.acct_mgr_id) SELECT e.emp_nm, round(s.v,2), coalesce(t.n,0) FROM s JOIN emp_mst e ON e.emp_id=s.m LEFT JOIN t ON t.m=s.m
```

## F2
type: fanout
scope: stretch
question: For each customer segment in 2026, show the number of orders, total net sales in rupees and the average net value of an order in rupees.
expect: rows
```sql
SELECT sg.seg_nm, count(DISTINCT o.o_id), round(sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr),2), round(sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr)/count(DISTINCT o.o_id),2) FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN cust_mst c ON c.cust_id=o.cust_id JOIN cust_seg_lkp sg ON sg.seg_cd=c.seg_cd JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY sg.seg_nm
```

## F3
type: fanout
scope: stretch
question: What is the gross margin percentage of each brand for 2026 sales? Margin is net sales in rupees minus standard cost, divided by net sales in rupees. Show it to 2 decimals and ignore products with no brand.
expect: rows
```sql
SELECT b.brnd_nm, round(100*(sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr)-sum(l.qty*p.std_cost))/sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr),2) FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN prd_mst p ON p.prd_id=l.prd_id JOIN brnd_mst b ON b.brnd_id=p.brnd_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY b.brnd_id, b.brnd_nm
```

## F4
type: fanout
scope: stretch
question: For each product category, of the units ordered in 2026 (on orders that count as sales), what percentage was later returned? Show units ordered, units returned and the percentage to 2 decimals. Use the category the product is directly in.
expect: rows
```sql
SELECT k.cat_nm, sum(l.qty), coalesce(sum(r.q),0), round(100.0*coalesce(sum(r.q),0)/sum(l.qty),2) FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN prd_mst p ON p.prd_id=l.prd_id JOIN cat_mst k ON k.cat_id=p.cat_id LEFT JOIN (SELECT h.o_id, x.ln_no, sum(x.rtn_qty) q FROM rtn_hdr h JOIN rtn_ln x ON x.rtn_id=h.rtn_id GROUP BY h.o_id, x.ln_no) r ON r.o_id=l.o_id AND r.ln_no=l.ln_no WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY k.cat_id, k.cat_nm
```

## M1
type: multi-step
scope: stretch
question: Which customers bought more than three times as much in 2026 as in 2025, in rupee net sales? Only customers who bought something in 2025. Show the customer and both amounts.
expect: rows
```sql
WITH s AS (SELECT o.cust_id, sum(CASE WHEN o.o_dt<'2026-01-01' THEN l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr ELSE 0 END) a, sum(CASE WHEN o.o_dt>='2026-01-01' THEN l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr ELSE 0 END) b FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2025-01-01' AND o.o_dt<'2027-01-01' GROUP BY o.cust_id) SELECT c.cust_nm, round(s.a,2), round(s.b,2) FROM s JOIN cust_mst c ON c.cust_id=s.cust_id WHERE c.is_del='N' AND s.a>0 AND s.b>3*s.a
```

## M2
type: multi-step
scope: stretch
question: Take the customers who bought anything in 2026 and look at the top 20 percent of them by net sales (round the number of customers up). What percentage of total 2026 net sales do they account for? Give the percentage to 2 decimals.
expect: rows
```sql
WITH s AS (SELECT o.cust_id, sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY o.cust_id), k AS (SELECT v, row_number() OVER (ORDER BY v DESC) rn, count(*) OVER () n FROM s) SELECT round(100*sum(CASE WHEN rn<=ceil(n*0.2) THEN v ELSE 0 END)/sum(v),2) FROM k
```

## M3
type: multi-step
scope: stretch
question: For each customer region, which month of 2026 had the highest net sales in rupees? Show the region, the month as YYYY-MM and the amount.
expect: rows
```sql
WITH s AS (SELECT c.rgn_id, date_trunc('month',o.o_dt)::date m, sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN cust_mst c ON c.cust_id=o.cust_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY c.rgn_id, date_trunc('month',o.o_dt)), k AS (SELECT *, row_number() OVER (PARTITION BY rgn_id ORDER BY v DESC) rn FROM s) SELECT g.rgn_nm, to_char(k.m,'YYYY-MM'), round(k.v,2) FROM k JOIN rgn_mst g ON g.rgn_id=k.rgn_id WHERE k.rn=1
```

## W1
type: window
scope: stretch
question: For each product category (the one the product is directly in), show the top 3 products by 2026 net sales in rupees.
expect: rows
```sql
WITH s AS (SELECT p.cat_id, p.prd_nm, sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN prd_mst p ON p.prd_id=l.prd_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY p.cat_id, p.prd_id, p.prd_nm), k AS (SELECT *, row_number() OVER (PARTITION BY cat_id ORDER BY v DESC) rn FROM s) SELECT c.cat_nm, k.prd_nm, round(k.v,2) FROM k JOIN cat_mst c ON c.cat_id=k.cat_id WHERE rn<=3
```

## W2
type: window
scope: stretch
question: Show net sales in rupees for each month of 2026 together with the running total for the year so far. Month as YYYY-MM.
expect: rows
```sql
WITH s AS (SELECT to_char(o.o_dt,'YYYY-MM') m, sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY to_char(o.o_dt,'YYYY-MM')) SELECT m, round(v,2), round(sum(v) OVER (ORDER BY m),2) FROM s
```

## W3
type: window
scope: stretch
question: For each month of 2026, what was the percentage change in rupee net sales compared with the month before? January is compared with December 2025. Month as YYYY-MM, percentage to 2 decimals.
expect: rows
```sql
WITH s AS (SELECT to_char(o.o_dt,'YYYY-MM') m, sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2025-12-01' AND o.o_dt<'2027-01-01' GROUP BY to_char(o.o_dt,'YYYY-MM')), k AS (SELECT m, v, lag(v) OVER (ORDER BY m) p FROM s) SELECT m, round(100*(v-p)/p,2) FROM k WHERE m>='2026-01'
```

## W4
type: window
scope: stretch
question: Among the 10 customers with the most orders in 2026, what is the average number of days between one order and the next for each of them, looking at their 2026 orders? Ignore draft and cancelled orders. Days to 2 decimals. If there is a tie for tenth place take the customer whose name comes first.
expect: rows
```sql
WITH o AS (SELECT o.cust_id, o.o_dt, o.o_dt-lag(o.o_dt) OVER (PARTITION BY o.cust_id ORDER BY o.o_dt, o.o_id) g FROM ord_hdr o WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01'), t AS (SELECT c.cust_nm, count(*) n, avg(o.g) a FROM o JOIN cust_mst c ON c.cust_id=o.cust_id GROUP BY c.cust_nm ORDER BY n DESC, c.cust_nm LIMIT 10) SELECT cust_nm, round(a,2) FROM t
```

## R1
type: recursive
scope: stretch
question: Show 2026 net sales in rupees for each top-level product category, including everything in its sub-categories.
expect: rows
```sql
WITH RECURSIVE t AS (SELECT cat_id, cat_nm AS top FROM cat_mst WHERE par_cat_id IS NULL UNION ALL SELECT c.cat_id, t.top FROM cat_mst c JOIN t ON c.par_cat_id=t.cat_id) SELECT t.top, round(sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr),2) FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN prd_mst p ON p.prd_id=l.prd_id JOIN t ON t.cat_id=p.cat_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY t.top
```

## R2
type: recursive
scope: stretch
question: For each person who reports directly to the top boss, how many current employees are under them in the whole reporting chain, not counting themselves?
expect: rows
```sql
WITH RECURSIVE t AS (SELECT e.emp_id, e.emp_id AS head FROM emp_mst e WHERE e.mgr_id=(SELECT emp_id FROM emp_mst WHERE mgr_id IS NULL) UNION ALL SELECT e.emp_id, t.head FROM emp_mst e JOIN t ON e.mgr_id=t.emp_id) SELECT h.emp_nm, count(*) FILTER (WHERE e.term_dt IS NULL AND e.is_del='N' AND e.emp_id<>t.head) FROM t JOIN emp_mst e ON e.emp_id=t.emp_id JOIN emp_mst h ON h.emp_id=t.head GROUP BY h.emp_nm
```

## R3
type: recursive
scope: stretch
question: What is the total current annual salary of everyone now working in Operations, including all the departments under it? Also say how many people that is.
expect: rows
```sql
WITH RECURSIVE t AS (SELECT dept_id FROM dept_mst WHERE dept_nm='Operations' UNION ALL SELECT d.dept_id FROM dept_mst d JOIN t ON d.par_dept_id=t.dept_id) SELECT sum(s.ann_sal), count(*) FROM emp_mst e JOIN t ON t.dept_id=e.dept_id JOIN emp_sal_hist s ON s.emp_id=e.emp_id AND s.eff_to IS NULL WHERE e.term_dt IS NULL AND e.is_del='N'
```

## A1
type: anti-join
scope: stretch
question: Which customers have no order at all on record with us, of any status, not even in the old archived years?
expect: rows
```sql
SELECT c.cust_nm FROM cust_mst c WHERE c.is_del='N' AND NOT EXISTS (SELECT 1 FROM ord_hdr o WHERE o.cust_id=c.cust_id AND o.is_del='N') AND NOT EXISTS (SELECT 1 FROM ord_hdr_arch a WHERE a.cust_id=c.cust_id)
```

## A2
type: anti-join
scope: stretch
question: Which products have stock on hand in some warehouse but sold nothing in 2026? Show the product and the total quantity on hand.
expect: rows
```sql
SELECT p.prd_nm, sum(s.on_hand) FROM prd_mst p JOIN stk_bal s ON s.prd_id=p.prd_id WHERE p.is_del='N' AND NOT EXISTS (SELECT 1 FROM ord_ln l JOIN ord_hdr o ON o.o_id=l.o_id WHERE l.prd_id=p.prd_id AND o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01') GROUP BY p.prd_id, p.prd_nm HAVING sum(s.on_hand)>0
```

## A3
type: anti-join
scope: promised
question: Which current employees have never put in a leave request?
expect: rows
```sql
SELECT e.emp_nm FROM emp_mst e WHERE e.is_del='N' AND e.term_dt IS NULL AND NOT EXISTS (SELECT 1 FROM lv_req l WHERE l.emp_id=e.emp_id)
```

## P1
type: pivot
scope: promised
question: For 2026 orders, show one row per customer region with the number of orders in each status as separate columns, in this order: draft, confirmed, shipped, delivered, cancelled.
expect: rows
```sql
SELECT g.rgn_nm, count(*) FILTER (WHERE o.sts_cd='D'), count(*) FILTER (WHERE o.sts_cd='C'), count(*) FILTER (WHERE o.sts_cd='S'), count(*) FILTER (WHERE o.sts_cd='V'), count(*) FILTER (WHERE o.sts_cd='X') FROM ord_hdr o JOIN cust_mst c ON c.cust_id=o.cust_id JOIN rgn_mst g ON g.rgn_id=c.rgn_id WHERE o.is_del='N' AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY g.rgn_nm
```

## P2
type: pivot
scope: stretch
question: Show 2026 net sales in rupees with one row per sales channel and a separate column for each quarter.
expect: rows
```sql
SELECT ch.chnl_nm, round(sum(CASE WHEN extract(quarter FROM o.o_dt)=1 THEN l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr ELSE 0 END),2), round(sum(CASE WHEN extract(quarter FROM o.o_dt)=2 THEN l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr ELSE 0 END),2), round(sum(CASE WHEN extract(quarter FROM o.o_dt)=3 THEN l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr ELSE 0 END),2), round(sum(CASE WHEN extract(quarter FROM o.o_dt)=4 THEN l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr ELSE 0 END),2) FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN chnl_lkp ch ON ch.chnl_cd=o.chnl_cd JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY ch.chnl_nm
```

## P3
type: pivot
scope: promised
question: For support tickets opened in 2026, show for each priority: how many were opened, how many were closed within the allowed time, how many were closed late, and how many are still not closed.
expect: rows
```sql
SELECT t.prty_cd, count(*), count(*) FILTER (WHERE t.cls_at IS NOT NULL AND t.cls_at<=t.opn_at+p.rsl_hrs*interval '1 hour'), count(*) FILTER (WHERE t.cls_at>t.opn_at+p.rsl_hrs*interval '1 hour'), count(*) FILTER (WHERE t.cls_at IS NULL) FROM tkt_hdr t JOIN sla_pol p ON p.prty_cd=t.prty_cd WHERE t.is_del='N' AND t.opn_at>='2026-01-01' AND t.opn_at<'2027-01-01' GROUP BY t.prty_cd
```

## C1
type: cohort
scope: stretch
question: Of the customers who bought in January 2026, what percentage bought again in February, in March and in April 2026? One row per month with the month as YYYY-MM and the percentage to 2 decimals.
expect: rows
```sql
WITH j AS (SELECT DISTINCT cust_id FROM ord_hdr WHERE is_del='N' AND sts_cd NOT IN ('X','D') AND o_dt>='2026-01-01' AND o_dt<'2026-02-01') SELECT to_char(o.o_dt,'YYYY-MM'), round(100.0*count(DISTINCT o.cust_id)/(SELECT count(*) FROM j),2) FROM ord_hdr o JOIN j ON j.cust_id=o.cust_id WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-02-01' AND o.o_dt<'2026-05-01' GROUP BY to_char(o.o_dt,'YYYY-MM')
```

## C2
type: cohort
scope: stretch
question: For each month of 2026, how many of the customers who bought that month were buying for the first time ever and how many had bought before? Count archived orders from earlier years as buying before. Month as YYYY-MM, then new customers, then returning customers.
expect: rows
```sql
WITH b AS (SELECT cust_id, o_dt FROM ord_hdr WHERE is_del='N' AND sts_cd NOT IN ('X','D') UNION ALL SELECT cust_id, o_dt FROM ord_hdr_arch WHERE sts_cd<>'X'), f AS (SELECT cust_id, date_trunc('month',min(o_dt)) fm FROM b GROUP BY cust_id), m AS (SELECT DISTINCT cust_id, date_trunc('month',o_dt) mm FROM b WHERE o_dt>='2026-01-01' AND o_dt<'2027-01-01') SELECT to_char(m.mm,'YYYY-MM'), count(*) FILTER (WHERE f.fm=m.mm), count(*) FILTER (WHERE f.fm<m.mm) FROM m JOIN f ON f.cust_id=m.cust_id GROUP BY m.mm
```

## S1
type: price-history
scope: stretch
question: How many products had a higher list price on 30 December 2026 than on 1 January 2026, and what was the average percentage increase among those? Percentage to 2 decimals.
expect: rows
```sql
SELECT count(*), round(avg(100*(b.lst_prc-a.lst_prc)/a.lst_prc),2) FROM prd_mst p JOIN prd_prc_hist a ON a.prd_id=p.prd_id AND '2026-01-01'>=a.eff_from AND (a.eff_to IS NULL OR '2026-01-01'<=a.eff_to) JOIN prd_prc_hist b ON b.prd_id=p.prd_id AND '2026-12-30'>=b.eff_from AND (b.eff_to IS NULL OR '2026-12-30'<=b.eff_to) WHERE p.is_del='N' AND b.lst_prc>a.lst_prc
```

## S2
type: price-history
scope: stretch
question: For each top-level product category, how much in rupees did we give away in discounts on 2026 sales, measured as the list price that applied on the order date times quantity, minus net sales in rupees?
expect: rows
```sql
WITH RECURSIVE t AS (SELECT cat_id, cat_nm AS top FROM cat_mst WHERE par_cat_id IS NULL UNION ALL SELECT c.cat_id, t.top FROM cat_mst c JOIN t ON c.par_cat_id=t.cat_id) SELECT t.top, round(sum(l.qty*h.lst_prc - l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr),2) FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN prd_mst p ON p.prd_id=l.prd_id JOIN t ON t.cat_id=p.cat_id JOIN prd_prc_hist h ON h.prd_id=l.prd_id AND o.o_dt>=h.eff_from AND (h.eff_to IS NULL OR o.o_dt<=h.eff_to) JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY t.top
```

## X1
type: currency
scope: stretch
question: How much money did we receive from customers in 2026, in rupees, by payment method? Use the amounts before bank charges.
expect: rows
```sql
SELECT k.descr, round(sum(r.rcpt_amt*f.rt_inr),2) FROM pay_rcpt r JOIN fx_rt f ON f.cur_cd=r.cur_cd AND f.eff_dt=date_trunc('month',r.rcpt_dt)::date JOIN lkp_cd k ON k.lkp_typ='PAY_MODE' AND k.cd=r.mode_cd WHERE r.rcpt_dt>='2026-01-01' AND r.rcpt_dt<'2027-01-01' GROUP BY k.descr
```

## X2
type: currency
scope: stretch
question: Who are the 10 customers who owe us the most on overdue invoices as of 30 December 2026? Overdue means the due date is before that day and something is still unpaid. Show the amount in rupees using the rate on the invoice date.
expect: rows
```sql
WITH a AS (SELECT inv_id, sum(alloc_amt) v FROM pay_alloc GROUP BY inv_id), n AS (SELECT inv_id, sum(cn_amt) v FROM cr_note GROUP BY inv_id), d AS (SELECT i.cust_id, (i.gross_amt-coalesce(a.v,0)-coalesce(n.v,0))*f.rt_inr due FROM inv_hdr i LEFT JOIN a ON a.inv_id=i.inv_id LEFT JOIN n ON n.inv_id=i.inv_id JOIN fx_rt f ON f.cur_cd=i.cur_cd AND f.eff_dt=date_trunc('month',i.inv_dt)::date WHERE i.sts_cd<>'V' AND i.due_dt<'2026-12-30' AND i.gross_amt-coalesce(a.v,0)-coalesce(n.v,0)>0) SELECT c.cust_nm, round(sum(d.due),2) s FROM d JOIN cust_mst c ON c.cust_id=d.cust_id WHERE c.is_del='N' GROUP BY c.cust_id, c.cust_nm ORDER BY s DESC LIMIT 10
```

## N1
type: null-handling
scope: stretch
question: Split 2026 net sales in rupees by the sales rep who took the order. Orders without a rep should appear as one line of their own.
expect: rows
```sql
SELECT coalesce(e.emp_nm,'No rep'), round(sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr),2) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id LEFT JOIN emp_mst e ON e.emp_id=o.sls_rep_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY e.emp_nm
```

## N2
type: null-handling
scope: promised
question: For shipments delivered in July to September 2026, what was the average number of days from order to delivery for each carrier? Show shipments with no carrier recorded as their own line. Days to 2 decimals.
expect: rows
```sql
SELECT coalesce(c.carr_nm,'No carrier'), round(avg(s.dlv_dt-o.o_dt),2) FROM shp_hdr s JOIN ord_hdr o ON o.o_id=s.o_id LEFT JOIN carr_mst c ON c.carr_id=s.carr_id WHERE o.is_del='N' AND s.dlv_dt>='2026-07-01' AND s.dlv_dt<'2026-10-01' GROUP BY c.carr_nm
```

## U1
type: ambiguous
scope: promised
question: Who are our top 10 customers?
expect: clarify
reply: By net sales in rupees for orders in 2026.
```sql
SELECT c.cust_nm, round(sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr),2) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN cust_mst c ON c.cust_id=o.cust_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY c.cust_id, c.cust_nm ORDER BY v DESC LIMIT 10
```

## U2
type: ambiguous
scope: promised
question: What was the invoiced amount in each month of 2026?
expect: clarify
reply: The amount including tax, in rupees at the rate on the invoice date, leaving out void invoices. Month as YYYY-MM.
```sql
SELECT to_char(i.inv_dt,'YYYY-MM'), round(sum(i.gross_amt*f.rt_inr),2) FROM inv_hdr i JOIN fx_rt f ON f.cur_cd=i.cur_cd AND f.eff_dt=date_trunc('month',i.inv_dt)::date WHERE i.sts_cd<>'V' AND i.inv_dt>='2026-01-01' AND i.inv_dt<'2027-01-01' GROUP BY to_char(i.inv_dt,'YYYY-MM')
```

## U3
type: ambiguous
scope: promised
question: Which products are doing badly?
expect: clarify
reply: The 10 products with the lowest 2026 net sales in rupees, counting only products that sold at least one unit in 2026.
```sql
SELECT p.prd_nm, round(sum(l.qty*l.unit_prc*(1-l.disc_pct/100)*f.rt_inr),2) v FROM ord_hdr o JOIN ord_ln l ON l.o_id=o.o_id JOIN prd_mst p ON p.prd_id=l.prd_id JOIN fx_rt f ON f.cur_cd=o.cur_cd AND f.eff_dt=date_trunc('month',o.o_dt)::date WHERE p.is_del='N' AND o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY p.prd_id, p.prd_nm ORDER BY v LIMIT 10
```

## U4
type: ambiguous
scope: promised
question: How long do we take to deal with support tickets?
expect: clarify
reply: Average hours from opening to closing, for tickets opened in 2026 that are closed, by priority. 2 decimals.
```sql
SELECT prty_cd, round(avg(extract(epoch FROM cls_at-opn_at)/3600),2) FROM tkt_hdr WHERE is_del='N' AND cls_at IS NOT NULL AND opn_at>='2026-01-01' AND opn_at<'2027-01-01' GROUP BY prty_cd
```

## U5
type: ambiguous
scope: stretch
question: How many customers did we lose this year?
expect: clarify
reply: Count customers who bought in 2025 but bought nothing in 2026.
```sql
SELECT count(*) FROM cust_mst c WHERE c.is_del='N' AND EXISTS (SELECT 1 FROM ord_hdr o WHERE o.cust_id=c.cust_id AND o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2025-01-01' AND o.o_dt<'2026-01-01') AND NOT EXISTS (SELECT 1 FROM ord_hdr o WHERE o.cust_id=c.cust_id AND o.is_del='N' AND o.sts_cd NOT IN ('X','D') AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01')
```
