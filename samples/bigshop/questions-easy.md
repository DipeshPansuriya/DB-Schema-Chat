# Easy and medium questions (bigshop)

Written with their reference SQL before any local model was run. Not reworded afterwards; a badly posed one gets
`void: reason`. Run: `./model-test.command <model> --set bigshop-easy`. Same scoring rule as `questions.md`.
Rows flagged as deleted are ignored, as `description.md` says.

Each question has `scope: promised | stretch` (PLAN.md 9.6), judged from the question text only, not from model results.

## E1
type: count
scope: promised
question: How many customers do we have in each customer segment? Show the segment name.
expect: rows
```sql
SELECT s.seg_nm, count(*) FROM cust_mst c JOIN cust_seg_lkp s ON s.seg_cd=c.seg_cd WHERE c.is_del='N' GROUP BY s.seg_nm
```

## E2
type: count
scope: promised
question: How many employees work for us today? Do not count people who have left.
expect: rows
```sql
SELECT count(*) FROM emp_mst WHERE is_del='N' AND term_dt IS NULL
```

## E3
type: count
scope: promised
question: How many products does each brand have? Ignore products that have no brand.
expect: rows
```sql
SELECT b.brnd_nm, count(*) FROM prd_mst p JOIN brnd_mst b ON b.brnd_id=p.brnd_id WHERE p.is_del='N' GROUP BY b.brnd_nm
```

## E4
type: filter
scope: promised
question: Which of our warehouses are not active? Show their names.
expect: rows
```sql
SELECT whs_nm FROM whs_mst WHERE is_actv='N'
```

## E5
type: date-group
scope: promised
question: How many sales orders are dated in each month of 2026? Count orders of every status. Month as YYYY-MM.
expect: rows
```sql
SELECT to_char(o_dt,'YYYY-MM'), count(*) FROM ord_hdr WHERE is_del='N' AND o_dt>='2026-01-01' AND o_dt<'2027-01-01' GROUP BY 1
```

## E6
type: code-name
scope: promised
question: How many sales orders dated in 2026 are in each order status? Show the name of the status.
expect: rows
```sql
SELECT k.descr, count(*) FROM ord_hdr o JOIN lkp_cd k ON k.lkp_typ='ORD_STS' AND k.cd=o.sts_cd WHERE o.is_del='N' AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY k.descr
```

## E7
type: code-name
scope: promised
question: How many sales orders dated in 2025, of any status, came in through each sales channel? Show the channel name.
expect: rows
```sql
SELECT c.chnl_nm, count(*) FROM ord_hdr o JOIN chnl_lkp c ON c.chnl_cd=o.chnl_cd WHERE o.is_del='N' AND o.o_dt>='2025-01-01' AND o.o_dt<'2026-01-01' GROUP BY c.chnl_nm
```

## E8
type: filter
scope: promised
question: How many leave requests are still pending?
expect: rows
```sql
SELECT count(*) FROM lv_req WHERE sts_cd='P'
```

## E9
type: sum
scope: promised
question: For approved leave that starts in 2026, how many days were taken in total for each type of leave?
expect: rows
```sql
SELECT lv_typ, sum(days_cnt) FROM lv_req WHERE sts_cd='A' AND frm_dt>='2026-01-01' AND frm_dt<'2027-01-01' GROUP BY lv_typ
```

## E10
type: top-n
scope: promised
question: Who are the 5 highest paid people working for us today? Show the name and the current annual salary.
expect: rows
```sql
SELECT e.emp_nm, s.ann_sal FROM emp_mst e JOIN emp_sal_hist s ON s.emp_id=e.emp_id AND s.eff_to IS NULL WHERE e.is_del='N' AND e.term_dt IS NULL ORDER BY s.ann_sal DESC, e.emp_nm LIMIT 5
```

## E11
type: join
scope: promised
question: How many people working for us today belong directly to each department? Show the department name; leave out departments with nobody.
expect: rows
```sql
SELECT d.dept_nm, count(*) FROM emp_mst e JOIN dept_mst d ON d.dept_id=e.dept_id WHERE e.is_del='N' AND e.term_dt IS NULL GROUP BY d.dept_nm
```

## E12
type: top-n
scope: promised
question: Which 10 products have the most units on hand across all warehouses? Show the product name and the number of units; if two are level, take the name that comes first.
expect: rows
```sql
SELECT p.prd_nm, sum(s.on_hand) FROM stk_bal s JOIN prd_mst p ON p.prd_id=s.prd_id WHERE p.is_del='N' GROUP BY p.prd_nm ORDER BY 2 DESC, 1 LIMIT 10
```

## E13
type: code-name
scope: promised
question: How many stock movements dated in 2026 were receipts, how many were issues and how many were adjustments? One row per kind, with its name.
expect: rows
```sql
SELECT CASE mv_typ WHEN 'IN' THEN 'Receipt' WHEN 'OUT' THEN 'Issue' ELSE 'Adjustment' END, count(*) FROM stk_mv WHERE mv_dt>='2026-01-01' AND mv_dt<'2027-01-01' GROUP BY 1
```

## E14
type: count
scope: promised
question: How many support tickets were opened in 2026 at each priority?
expect: rows
```sql
SELECT prty_cd, count(*) FROM tkt_hdr WHERE is_del='N' AND opn_at>='2026-01-01' AND opn_at<'2027-01-01' GROUP BY prty_cd
```

## E15
type: code-name
scope: promised
question: How many support tickets are not closed yet, in each status? Show the name of the status.
expect: rows
```sql
SELECT k.descr, count(*) FROM tkt_hdr t JOIN lkp_cd k ON k.lkp_typ='TKT_STS' AND k.cd=t.sts_cd WHERE t.is_del='N' AND t.sts_cd<>'C' GROUP BY k.descr
```

## E16
type: average
scope: promised
question: For each customer segment, what is the average credit limit of the customers who have a limit set? Show the segment name and the average to 2 decimals.
expect: rows
```sql
SELECT s.seg_nm, round(avg(c.cr_lmt),2) FROM cust_mst c JOIN cust_seg_lkp s ON s.seg_cd=c.seg_cd WHERE c.is_del='N' AND c.cr_lmt IS NOT NULL GROUP BY s.seg_nm
```

## E17
type: filter
scope: promised
question: How many customers have a credit limit above 1500000 rupees?
expect: rows
```sql
SELECT count(*) FROM cust_mst WHERE is_del='N' AND cr_lmt>1500000
```

## E18
type: join
scope: promised
question: How many suppliers do we have in each country? Show the country name.
expect: rows
```sql
SELECT n.cntry_nm, count(*) FROM supp_mst s JOIN cntry_mst n ON n.cntry_cd=s.cntry_cd WHERE s.is_del='N' GROUP BY n.cntry_nm
```

## E19
type: date-group
scope: promised
question: How many purchase orders, of any status, are dated in each quarter of 2026? Show the quarter as a number from 1 to 4.
expect: rows
```sql
SELECT extract(quarter FROM po_dt)::int, count(*) FROM po_hdr WHERE po_dt>='2026-01-01' AND po_dt<'2027-01-01' GROUP BY 1
```

## E20
type: code-name
scope: promised
question: Looking only at money received in Indian rupees during 2026, what is the total amount for each payment method? Show the method's name.
expect: rows
```sql
SELECT k.descr, sum(r.rcpt_amt) FROM pay_rcpt r JOIN lkp_cd k ON k.lkp_typ='PAY_MODE' AND k.cd=r.mode_cd WHERE r.cur_cd='INR' AND r.rcpt_dt>='2026-01-01' AND r.rcpt_dt<'2027-01-01' GROUP BY k.descr
```

## E21
type: sum
scope: promised
question: Across all goods received in 2026, what is the total quantity received and the total quantity rejected?
expect: rows
```sql
SELECT sum(l.rcv_qty), sum(l.rej_qty) FROM grn_ln l JOIN grn_hdr h ON h.grn_id=l.grn_id WHERE h.rcv_dt>='2026-01-01' AND h.rcv_dt<'2027-01-01'
```

## E22
type: top-n
scope: promised
question: Which 5 customers have the most sales orders dated in 2026, counting every status? Show the customer name and the number of orders; if two are level, take the name that comes first.
expect: rows
```sql
SELECT c.cust_nm, count(*) FROM ord_hdr o JOIN cust_mst c ON c.cust_id=o.cust_id WHERE o.is_del='N' AND c.is_del='N' AND o.o_dt>='2026-01-01' AND o.o_dt<'2027-01-01' GROUP BY c.cust_nm ORDER BY 2 DESC, 1 LIMIT 5
```
