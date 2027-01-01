-- Sample "shop" data (PLAN.md 5.1). Same rows as sqlserver.sql: every value comes from the row number.
\getenv ro_password DEMO_RO_PASSWORD

CREATE TABLE cust_mst (c_id int PRIMARY KEY, c_nm varchar(60) NOT NULL, c_city varchar(40) NOT NULL, c_seg varchar(10) NOT NULL);
CREATE TABLE prd_mst  (p_id int PRIMARY KEY, p_nm varchar(60) NOT NULL, p_cat varchar(30) NOT NULL, price numeric(10,2) NOT NULL);
CREATE TABLE ord_hdr  (o_id int PRIMARY KEY, c_id int NOT NULL REFERENCES cust_mst, o_dt date NOT NULL, ship_dt date, sts char(1) NOT NULL);
CREATE TABLE ord_ln   (o_id int NOT NULL REFERENCES ord_hdr, p_id int NOT NULL REFERENCES prd_mst, qty int NOT NULL,
                       rate numeric(10,2) NOT NULL, disc_pct numeric(5,2) NOT NULL, PRIMARY KEY (o_id, p_id));
CREATE TABLE pay_txn  (pay_id int PRIMARY KEY, o_id int NOT NULL, pay_dt date NOT NULL, amt numeric(12,2) NOT NULL, pay_mode varchar(10) NOT NULL);

INSERT INTO cust_mst
SELECT n, 'Customer ' || lpad(n::text, 2, '0'),
       (ARRAY['Pune','Mumbai','Delhi','Surat','Indore','Nagpur'])[1 + n % 6],
       (ARRAY['Retail','Wholesale','Online'])[1 + n % 3]
FROM generate_series(1, 50) n;

INSERT INTO prd_mst
SELECT n, 'Product ' || lpad(n::text, 2, '0'), (ARRAY['Grocery','Home','Office','Toys','Garden'])[1 + n % 5], 50 + (n * 37) % 950
FROM generate_series(1, 30) n;

INSERT INTO ord_hdr
SELECT n, 1 + (n * 7) % 50, o_dt, CASE WHEN sts IN ('S','R') THEN o_dt + 1 + n % 9 END, sts
FROM (SELECT n, date '2026-01-01' + (n * 11) % 360 AS o_dt,
             CASE n % 10 WHEN 0 THEN 'N' WHEN 1 THEN 'C' WHEN 2 THEN 'R' ELSE 'S' END AS sts
      FROM generate_series(1, 1000) n) x;

INSERT INTO ord_ln
SELECT o.n, p.p_id, 1 + (o.n + k) % 5, p.price, ((o.n + k) % 4) * 2.5
FROM generate_series(1, 1000) o(n)
CROSS JOIN LATERAL generate_series(1, 1 + o.n % 3) k
JOIN prd_mst p ON p.p_id = 1 + (o.n * 3 + k * 5) % 30;

INSERT INTO pay_txn
SELECT h.o_id, h.o_id, h.ship_dt, sum(round(l.qty * l.rate * (1 - l.disc_pct / 100), 2)), (ARRAY['UPI','Card','Cash'])[1 + h.o_id % 3]
FROM ord_hdr h JOIN ord_ln l ON l.o_id = h.o_id WHERE h.sts = 'S' GROUP BY h.o_id, h.ship_dt;

CREATE VIEW v_order_total AS
SELECT o_id, sum(round(qty * rate * (1 - disc_pct / 100), 2)) AS total FROM ord_ln GROUP BY o_id;

COMMENT ON TABLE ord_hdr IS 'Order header, one row per order';
COMMENT ON COLUMN ord_hdr.sts IS 'N=New, S=Shipped, C=Cancelled, R=Returned';

CREATE ROLE dbsc_ro LOGIN PASSWORD :'ro_password';
GRANT CONNECT ON DATABASE shop TO dbsc_ro;
GRANT USAGE ON SCHEMA public TO dbsc_ro;
GRANT SELECT ON ALL TABLES IN SCHEMA public TO dbsc_ro;
