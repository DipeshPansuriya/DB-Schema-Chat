# Golden questions (PLAN.md 5.4)

Run: `./model-test.command <model> --set shop` (local models only).
Result sets are compared, not SQL text. `clarify` passes only if the app asks back and the answer after the reply is right.

Each question has `scope: promised | stretch` (PLAN.md 9.6), judged from the question text only, not from model results.

## Q1
scope: promised
question: How many customers are there in each city?
expect: rows
```sql
SELECT c_city, COUNT(*) FROM cust_mst GROUP BY c_city
```

## Q2
scope: promised
question: How many orders are there in each status? Show the status name.
expect: rows
```sql
SELECT CASE sts WHEN 'N' THEN 'New' WHEN 'S' THEN 'Shipped' WHEN 'C' THEN 'Cancelled' ELSE 'Returned' END, COUNT(*) FROM ord_hdr GROUP BY sts
```

## Q3
scope: promised
question: How many products are there in each category?
expect: rows
```sql
SELECT p_cat, COUNT(*) FROM prd_mst GROUP BY p_cat
```

## Q4
scope: promised
question: What is the total sales value for orders dated in 2026?
expect: rows
```sql
SELECT SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id WHERE o.sts NOT IN ('C','R') AND o.o_dt BETWEEN '2026-01-01' AND '2026-12-31'
```

## Q5
scope: promised
question: Which 5 products have the highest total sales value?
expect: rows
```sql postgres
SELECT p.p_nm, SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) AS s FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN prd_mst p ON p.p_id = l.p_id WHERE o.sts NOT IN ('C','R') GROUP BY p.p_id, p.p_nm ORDER BY s DESC LIMIT 5
```
```sql sqlserver
SELECT TOP (5) p.p_nm, SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) AS s FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN prd_mst p ON p.p_id = l.p_id WHERE o.sts NOT IN ('C','R') GROUP BY p.p_id, p.p_nm ORDER BY s DESC
```

## Q6
scope: promised
question: Total sales value by customer segment.
expect: rows
```sql
SELECT c.c_seg, SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN cust_mst c ON c.c_id = o.c_id WHERE o.sts NOT IN ('C','R') GROUP BY c.c_seg
```

## Q7
scope: promised
question: How many orders were placed in March 2026? Count every order, whatever its status.
expect: rows
```sql
SELECT COUNT(*) FROM ord_hdr WHERE o_dt BETWEEN '2026-03-01' AND '2026-03-31'
```

## Q8
scope: promised
question: For orders with status Shipped, what is the average number of days between order date and ship date, to two decimals?
expect: rows
```sql postgres
SELECT ROUND(AVG(ship_dt - o_dt), 2) FROM ord_hdr WHERE sts = 'S'
```
```sql sqlserver
SELECT CAST(AVG(DATEDIFF(day, o_dt, ship_dt) * 1.0) AS decimal(10,2)) FROM ord_hdr WHERE sts = 'S'
```

## Q9
scope: promised
question: What is the total amount paid by each payment mode?
expect: rows
```sql
SELECT pay_mode, SUM(amt) FROM pay_txn GROUP BY pay_mode
```

## Q10
scope: promised
question: Show total sales last month.
expect: clarify
reply: Use the order date.
```sql postgres
SELECT SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id WHERE o.sts NOT IN ('C','R') AND o.o_dt >= date_trunc('month', CURRENT_DATE) - INTERVAL '1 month' AND o.o_dt < date_trunc('month', CURRENT_DATE)
```
```sql sqlserver
SELECT SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id WHERE o.sts NOT IN ('C','R') AND o.o_dt >= DATEADD(month, DATEDIFF(month, 0, GETDATE()) - 1, 0) AND o.o_dt < DATEADD(month, DATEDIFF(month, 0, GETDATE()), 0)
```

## Q11
scope: promised
question: Who are our best customers?
expect: clarify
reply: By total sales value. Show the top 5.
```sql postgres
SELECT c.c_nm, SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) AS s FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN cust_mst c ON c.c_id = o.c_id WHERE o.sts NOT IN ('C','R') GROUP BY c.c_id, c.c_nm ORDER BY s DESC LIMIT 5
```
```sql sqlserver
SELECT TOP (5) c.c_nm, SUM(l.qty * l.rate * (1 - l.disc_pct / 100)) AS s FROM ord_ln l JOIN ord_hdr o ON o.o_id = l.o_id JOIN cust_mst c ON c.c_id = o.c_id WHERE o.sts NOT IN ('C','R') GROUP BY c.c_id, c.c_nm ORDER BY s DESC
```

## Q12
scope: promised
question: What is the profit margin by product?
expect: cannot_answer
