-- Sample "shop" data (PLAN.md 5.1). Same rows as postgres.sql. Safe to run again.
SET NOCOUNT ON;
IF DB_ID('shop') IS NULL CREATE DATABASE shop;
GO
IF SUSER_ID('dbsc_ro') IS NULL CREATE LOGIN dbsc_ro WITH PASSWORD = '$(DEMO_RO_PASSWORD)';
GO
USE shop;
GO
IF OBJECT_ID('dbo.cust_mst') IS NOT NULL SET NOEXEC ON;
GO
CREATE TABLE cust_mst (c_id int PRIMARY KEY, c_nm varchar(60) NOT NULL, c_city varchar(40) NOT NULL, c_seg varchar(10) NOT NULL);
CREATE TABLE prd_mst  (p_id int PRIMARY KEY, p_nm varchar(60) NOT NULL, p_cat varchar(30) NOT NULL, price decimal(10,2) NOT NULL);
CREATE TABLE ord_hdr  (o_id int PRIMARY KEY, c_id int NOT NULL REFERENCES cust_mst, o_dt date NOT NULL, ship_dt date, sts char(1) NOT NULL);
CREATE TABLE ord_ln   (o_id int NOT NULL REFERENCES ord_hdr, p_id int NOT NULL REFERENCES prd_mst, qty int NOT NULL,
                       rate decimal(10,2) NOT NULL, disc_pct decimal(5,2) NOT NULL, PRIMARY KEY (o_id, p_id));
CREATE TABLE pay_txn  (pay_id int PRIMARY KEY, o_id int NOT NULL, pay_dt date NOT NULL, amt decimal(12,2) NOT NULL, pay_mode varchar(10) NOT NULL);

SELECT TOP (1000) n = ROW_NUMBER() OVER (ORDER BY (SELECT NULL)) INTO #n FROM sys.all_objects a CROSS JOIN sys.all_objects b;

INSERT INTO cust_mst
SELECT n, CONCAT('Customer ', RIGHT(CONCAT('0', n), 2)),
       CHOOSE(1 + n % 6, 'Pune','Mumbai','Delhi','Surat','Indore','Nagpur'), CHOOSE(1 + n % 3, 'Retail','Wholesale','Online')
FROM #n WHERE n <= 50;

INSERT INTO prd_mst
SELECT n, CONCAT('Product ', RIGHT(CONCAT('0', n), 2)), CHOOSE(1 + n % 5, 'Grocery','Home','Office','Toys','Garden'), 50 + (n * 37) % 950
FROM #n WHERE n <= 30;

INSERT INTO ord_hdr
SELECT n, 1 + (n * 7) % 50, o_dt, CASE WHEN sts IN ('S','R') THEN DATEADD(day, 1 + n % 9, o_dt) END, sts
FROM (SELECT n, DATEADD(day, (n * 11) % 360, CAST('2026-01-01' AS date)) AS o_dt,
             CASE n % 10 WHEN 0 THEN 'N' WHEN 1 THEN 'C' WHEN 2 THEN 'R' ELSE 'S' END AS sts FROM #n) x;

INSERT INTO ord_ln
SELECT o.n, p.p_id, 1 + (o.n + k.n) % 5, p.price, ((o.n + k.n) % 4) * 2.5
FROM #n o JOIN #n k ON k.n <= 1 + o.n % 3 JOIN prd_mst p ON p.p_id = 1 + (o.n * 3 + k.n * 5) % 30;

INSERT INTO pay_txn
SELECT h.o_id, h.o_id, h.ship_dt, SUM(ROUND(l.qty * l.rate * (1 - l.disc_pct / 100), 2)), CHOOSE(1 + h.o_id % 3, 'UPI','Card','Cash')
FROM ord_hdr h JOIN ord_ln l ON l.o_id = h.o_id WHERE h.sts = 'S' GROUP BY h.o_id, h.ship_dt;

EXEC sys.sp_addextendedproperty 'MS_Description', 'Order header, one row per order', 'SCHEMA', 'dbo', 'TABLE', 'ord_hdr';
EXEC sys.sp_addextendedproperty 'MS_Description', 'N=New, S=Shipped, C=Cancelled, R=Returned', 'SCHEMA', 'dbo', 'TABLE', 'ord_hdr', 'COLUMN', 'sts';
GO
CREATE VIEW v_order_total AS
SELECT o_id, SUM(ROUND(qty * rate * (1 - disc_pct / 100), 2)) AS total FROM ord_ln GROUP BY o_id;
GO
CREATE USER dbsc_ro FOR LOGIN dbsc_ro;
GRANT SELECT ON SCHEMA::dbo TO dbsc_ro;
GO
SET NOEXEC OFF;
GO
