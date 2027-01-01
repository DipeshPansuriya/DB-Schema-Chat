-- Sample "bigshop" data: a larger, messier schema for hard-question tests. PostgreSQL only.
-- Deterministic: every value comes from md5(row number, salt); no random().
-- Load into the running sample container (from the project root; uses the dbsc_ro role made by samples/shop):
--   docker exec dbsc-samples-postgres-1 psql -U postgres -c 'CREATE DATABASE bigshop'
--   docker exec -i dbsc-samples-postgres-1 psql -q -U postgres -v ON_ERROR_STOP=1 -d bigshop < samples/bigshop/postgres.sql
-- Tables are UNLOGGED because the container keeps its data in memory (256 MB limit).
-- Down: docker exec dbsc-samples-postgres-1 psql -U postgres -c 'DROP DATABASE bigshop'

BEGIN;
-- seed helper, dropped at the end: stable integer 0..m-1
CREATE FUNCTION r(n bigint, s text, m int) RETURNS int LANGUAGE sql IMMUTABLE AS
$$ SELECT (('x' || substr(md5(n::text || ':' || s), 1, 7))::bit(28)::int) % m $$;

-- ===== reference =====
CREATE UNLOGGED TABLE cur_mst (cur_cd char(3) PRIMARY KEY, cur_nm text NOT NULL);
CREATE UNLOGGED TABLE fx_rt (cur_cd char(3) NOT NULL REFERENCES cur_mst, eff_dt date NOT NULL, rt_inr numeric(12,4) NOT NULL, PRIMARY KEY (cur_cd, eff_dt));
CREATE UNLOGGED TABLE cntry_mst (cntry_cd char(2) PRIMARY KEY, cntry_nm text NOT NULL);
CREATE UNLOGGED TABLE rgn_mst (rgn_id int PRIMARY KEY, rgn_nm text NOT NULL, cntry_cd char(2) NOT NULL REFERENCES cntry_mst);
CREATE UNLOGGED TABLE lkp_cd (lkp_typ text NOT NULL, cd text NOT NULL, descr text NOT NULL, PRIMARY KEY (lkp_typ, cd));

INSERT INTO cur_mst VALUES ('INR','Indian Rupee'),('USD','US Dollar'),('EUR','Euro'),('GBP','Pound Sterling'),('AED','UAE Dirham');
-- one rate per currency per month, in force from the 1st
INSERT INTO fx_rt
SELECT c.cd, (date '2022-01-01' + make_interval(months => m))::date,
       CASE WHEN c.cd = 'INR' THEN 1 ELSE round(c.base * (1 + m * 0.003 + (r(m, c.cd, 41) - 20) / 1000.0), 4) END
FROM (VALUES ('INR',1.0),('USD',76.0),('EUR',85.0),('GBP',100.0),('AED',20.7)) c(cd, base), generate_series(0, 59) m;
INSERT INTO cntry_mst VALUES ('IN','India'),('AE','United Arab Emirates'),('GB','United Kingdom'),('US','United States'),('DE','Germany');
INSERT INTO rgn_mst VALUES (1,'West India','IN'),(2,'North India','IN'),(3,'South India','IN'),(4,'East India','IN'),(5,'Gulf','AE'),(6,'UK','GB'),(7,'US East','US'),(8,'DACH','DE');
INSERT INTO lkp_cd VALUES
 ('ORD_STS','D','Draft'),('ORD_STS','C','Confirmed'),('ORD_STS','S','Shipped'),('ORD_STS','V','Delivered'),('ORD_STS','X','Cancelled'),
 ('INV_STS','O','Open'),('INV_STS','P','Paid'),('INV_STS','V','Void'),
 ('PO_STS','O','Open'),('PO_STS','R','Received'),('PO_STS','X','Cancelled'),
 ('TKT_STS','O','Open'),('TKT_STS','W','Waiting for customer'),('TKT_STS','C','Closed'),
 ('LV_STS','A','Approved'),('LV_STS','R','Rejected'),('LV_STS','P','Pending'),
 ('PAY_MODE','BT','Bank transfer'),('PAY_MODE','CC','Card'),('PAY_MODE','UP','UPI'),('PAY_MODE','CQ','Cheque'),
 ('RTN_RSN','DMG','Damaged'),('RTN_RSN','WRG','Wrong item'),('RTN_RSN','NLK','Not liked');

-- ===== HR =====
CREATE UNLOGGED TABLE dept_mst (dept_id int PRIMARY KEY, dept_nm text NOT NULL, par_dept_id int REFERENCES dept_mst);
CREATE UNLOGGED TABLE job_grd (grd_cd text PRIMARY KEY, grd_nm text NOT NULL, min_sal numeric(12,2) NOT NULL, max_sal numeric(12,2) NOT NULL);
CREATE UNLOGGED TABLE emp_mst (emp_id int PRIMARY KEY, emp_nm text NOT NULL, dept_id int NOT NULL REFERENCES dept_mst, mgr_id int REFERENCES emp_mst,
  grd_cd text NOT NULL REFERENCES job_grd, rgn_id int REFERENCES rgn_mst, hire_dt date NOT NULL, term_dt date, is_del char(1) NOT NULL DEFAULT 'N');
CREATE UNLOGGED TABLE emp_sal_hist (emp_id int NOT NULL REFERENCES emp_mst, eff_from date NOT NULL, eff_to date, ann_sal numeric(12,2) NOT NULL, PRIMARY KEY (emp_id, eff_from));
CREATE UNLOGGED TABLE lv_req (lv_id int PRIMARY KEY, emp_id int NOT NULL REFERENCES emp_mst, lv_typ text NOT NULL, frm_dt date NOT NULL, to_dt date NOT NULL, days_cnt int NOT NULL, sts_cd char(1) NOT NULL);
CREATE UNLOGGED TABLE att_log (emp_id int NOT NULL REFERENCES emp_mst, att_dt date NOT NULL, in_tm time, out_tm time, PRIMARY KEY (emp_id, att_dt));
CREATE UNLOGGED TABLE perf_rvw (emp_id int NOT NULL REFERENCES emp_mst, rvw_yr int NOT NULL, rating int NOT NULL, rvwr_id int REFERENCES emp_mst, PRIMARY KEY (emp_id, rvw_yr));
CREATE UNLOGGED TABLE skl_mst (skl_id int PRIMARY KEY, skl_nm text NOT NULL);
CREATE UNLOGGED TABLE emp_skl (emp_id int NOT NULL REFERENCES emp_mst, skl_id int NOT NULL REFERENCES skl_mst, lvl int NOT NULL, PRIMARY KEY (emp_id, skl_id));
CREATE UNLOGGED TABLE trn_crs (crs_id int PRIMARY KEY, crs_nm text NOT NULL, hrs int NOT NULL);
CREATE UNLOGGED TABLE trn_enr (emp_id int NOT NULL REFERENCES emp_mst, crs_id int NOT NULL REFERENCES trn_crs, enr_dt date NOT NULL, cmpl_dt date, PRIMARY KEY (emp_id, crs_id));
CREATE UNLOGGED TABLE exp_clm (clm_id int PRIMARY KEY, emp_id int NOT NULL REFERENCES emp_mst, clm_dt date NOT NULL, amt numeric(12,2) NOT NULL, cur_cd char(3) NOT NULL REFERENCES cur_mst, sts_cd char(1) NOT NULL);

INSERT INTO dept_mst VALUES (1,'Management',NULL),(2,'Sales',1),(3,'Operations',1),(4,'Finance',1),(5,'People',1),(6,'Support',1),
 (7,'Field Sales',2),(8,'Inside Sales',2),(9,'Warehousing',3),(10,'Procurement',3),(11,'Logistics',3),(12,'Inbound',9),(13,'Outbound',9),(14,'Accounts Receivable',4);
INSERT INTO job_grd VALUES ('G1','Associate',300000,700000),('G2','Senior',600000,1400000),('G3','Lead',1200000,2400000),('G4','Head',2200000,4500000),('G5','Chief',4000000,9000000);
-- 1 = chief; 2..6 report to 1; 7..30 to 2..6; 31..200 to 7..30
INSERT INTO emp_mst
SELECT n, 'Emp ' || lpad(n::text, 3, '0'),
  CASE WHEN n = 1 THEN 1 WHEN n <= 6 THEN n ELSE (ARRAY[7,8,9,10,11,12,13,14,2,3,6,5])[1 + (CASE WHEN n <= 30 THEN n ELSE 7 + (n * 7) % 24 END) % 12] END,
  CASE WHEN n = 1 THEN NULL WHEN n <= 6 THEN 1 WHEN n <= 30 THEN 2 + n % 5 ELSE 7 + (n * 7) % 24 END,
  CASE WHEN n = 1 THEN 'G5' WHEN n <= 6 THEN 'G4' WHEN n <= 30 THEN 'G3' WHEN r(n,'grd',3) = 0 THEN 'G2' ELSE 'G1' END,
  CASE WHEN r(n,'ergn',10) = 0 THEN NULL ELSE 1 + r(n,'rg2',8) END,
  date '2019-01-01' + r(n,'hire',2400),
  CASE WHEN n > 40 AND r(n,'term',9) = 0 THEN date '2025-06-01' + r(n,'tdt',500) END,
  CASE WHEN n > 40 AND r(n,'edel',40) = 0 THEN 'Y' ELSE 'N' END
FROM generate_series(1, 200) n;
INSERT INTO emp_sal_hist
SELECT e.emp_id, v.f, v.t, round((g.min_sal + r(e.emp_id,'sal',1000) * (g.max_sal - g.min_sal) / 1600) * v.k, -2)
FROM emp_mst e JOIN job_grd g USING (grd_cd),
 (VALUES (date '2022-04-01', date '2024-03-31', 1.00), (date '2024-04-01', date '2026-03-31', 1.09), (date '2026-04-01', NULL::date, 1.17)) v(f, t, k);
INSERT INTO lv_req
SELECT n, 1 + r(n,'le',180), (ARRAY['Annual','Sick','Casual'])[1 + r(n,'lt',3)], d, d + x, x + 1, (ARRAY['A','A','A','R','P'])[1 + r(n,'ls',5)]
FROM (SELECT n, date '2025-01-01' + r(n,'ld',720) AS d, r(n,'lx',5) AS x FROM generate_series(1, 700) n) q;
INSERT INTO att_log
SELECT e, d::date, time '09:00' + make_interval(mins => r(e * 1000 + extract(doy FROM d)::int, 'in', 90)), time '17:30' + make_interval(mins => r(e * 1000 + extract(doy FROM d)::int, 'out', 90))
FROM generate_series(1, 200) e, generate_series(date '2026-11-01', date '2026-12-30', interval '1 day') d WHERE extract(isodow FROM d) < 6;
INSERT INTO perf_rvw SELECT e.emp_id, y, 1 + r(e.emp_id * 10 + y, 'rt', 5), e.mgr_id FROM emp_mst e, generate_series(2024, 2025) y;
INSERT INTO skl_mst SELECT n, (ARRAY['Negotiation','Forklift','SQL','Accounting','Hindi','Arabic','German','Six Sigma','Excel','First Aid'])[n] FROM generate_series(1, 10) n;
INSERT INTO emp_skl SELECT e, s, 1 + r(e * 100 + s, 'lv', 5) FROM generate_series(1, 200) e, generate_series(1, 10) s WHERE r(e * 100 + s, 'has', 5) = 0;
INSERT INTO trn_crs SELECT n, 'Course ' || n, 4 + r(n,'h',20) FROM generate_series(1, 12) n;
INSERT INTO trn_enr SELECT e, c, d, CASE WHEN r(e * 100 + c, 'cm', 4) > 0 THEN d + 30 END
FROM (SELECT e, c, date '2025-01-01' + r(e * 100 + c, 'ed', 650) AS d FROM generate_series(1, 200) e, generate_series(1, 12) c WHERE r(e * 100 + c, 'en', 7) = 0) q;
INSERT INTO exp_clm SELECT n, 1 + r(n,'xe',200), date '2025-01-01' + r(n,'xd',725), 500 + r(n,'xa',20000), (ARRAY['INR','INR','INR','USD','AED'])[1 + r(n,'xc',5)], (ARRAY['A','A','P','R'])[1 + r(n,'xs',4)]
FROM generate_series(1, 900) n;

-- ===== product =====
CREATE UNLOGGED TABLE cat_mst (cat_id int PRIMARY KEY, cat_nm text NOT NULL, par_cat_id int REFERENCES cat_mst);
CREATE UNLOGGED TABLE brnd_mst (brnd_id int PRIMARY KEY, brnd_nm text NOT NULL);
CREATE UNLOGGED TABLE prd_mst (prd_id int PRIMARY KEY, sku text NOT NULL UNIQUE, prd_nm text NOT NULL, cat_id int NOT NULL REFERENCES cat_mst,
  brnd_id int REFERENCES brnd_mst, std_cost numeric(12,2) NOT NULL, lnch_dt date NOT NULL, dscn_dt date, is_del char(1) NOT NULL DEFAULT 'N');
CREATE UNLOGGED TABLE prd_prc_hist (prd_id int NOT NULL REFERENCES prd_mst, eff_from date NOT NULL, eff_to date, lst_prc numeric(12,2) NOT NULL, PRIMARY KEY (prd_id, eff_from));

INSERT INTO cat_mst VALUES (1,'Electronics',NULL),(2,'Home',NULL),(3,'Office',NULL),(4,'Outdoor',NULL),
 (5,'Audio',1),(6,'Computing',1),(7,'Kitchen',2),(8,'Decor',2),(9,'Stationery',3),(10,'Furniture',3),(11,'Garden',4),(12,'Camping',4),
 (13,'Headphones',5),(14,'Speakers',5),(15,'Laptops',6),(16,'Accessories',6),(17,'Cookware',7),(18,'Appliances',7),(19,'Chairs',10),(20,'Desks',10);
INSERT INTO brnd_mst SELECT n, (ARRAY['Aster','Borealis','Cinder','Delta','Ember','Falcon','Grove','Harbor','Indus','Juniper','Kite','Lumen'])[n] FROM generate_series(1, 12) n;
-- products sit on leaf categories and on a few middle ones; 271..300 are not sold after 2025; 301..306 are deleted and never sold
INSERT INTO prd_mst
SELECT n, 'SKU-' || lpad(n::text, 4, '0'), 'Item ' || lpad(n::text, 3, '0'),
  (ARRAY[13,14,15,16,17,18,19,20,8,9,11,12,7,5])[1 + r(n,'cat',14)],
  CASE WHEN r(n,'nb',15) = 0 THEN NULL ELSE 1 + r(n,'br',12) END,
  100 + r(n,'cost',4000), date '2021-01-01' + r(n,'ln',700), CASE WHEN n BETWEEN 271 AND 300 THEN date '2025-12-31' END,
  CASE WHEN n > 300 THEN 'Y' ELSE 'N' END
FROM generate_series(1, 306) n;
INSERT INTO prd_prc_hist
SELECT p.prd_id, v.f, v.t, round(p.std_cost * (1.45 + r(p.prd_id,'mk',50) / 100.0) * v.k, 0)
FROM prd_mst p, LATERAL (VALUES
 (date '2022-01-01', date '2024-06-30', 1.00),
 (date '2024-07-01', date '2025-12-31' + r(p.prd_id,'sw',200), 1.06),
 (date '2026-01-01' + r(p.prd_id,'sw',200), NULL::date, CASE WHEN r(p.prd_id,'up',3) = 0 THEN 1.06 ELSE 1.06 + (3 + r(p.prd_id,'inc',12)) / 100.0 END)) v(f, t, k);

-- ===== customers and sales =====
CREATE UNLOGGED TABLE cust_seg_lkp (seg_cd text PRIMARY KEY, seg_nm text NOT NULL);
CREATE UNLOGGED TABLE cust_mst (cust_id int PRIMARY KEY, cust_nm text NOT NULL, seg_cd text NOT NULL REFERENCES cust_seg_lkp, rgn_id int NOT NULL REFERENCES rgn_mst,
  acct_mgr_id int REFERENCES emp_mst, cur_cd char(3) NOT NULL REFERENCES cur_mst, cr_lmt numeric(12,2), crt_dt date NOT NULL, is_del char(1) NOT NULL DEFAULT 'N');
CREATE UNLOGGED TABLE cust_addr (addr_id int PRIMARY KEY, cust_id int NOT NULL REFERENCES cust_mst, addr_typ char(1) NOT NULL, city text NOT NULL, pin text, is_prim char(1) NOT NULL);
CREATE UNLOGGED TABLE cust_cntct (cntct_id int PRIMARY KEY, cust_id int NOT NULL REFERENCES cust_mst, cntct_nm text NOT NULL, email text, ph text);
CREATE UNLOGGED TABLE tag_mst (tag_id int PRIMARY KEY, tag_nm text NOT NULL);
CREATE UNLOGGED TABLE cust_tag (cust_id int NOT NULL REFERENCES cust_mst, tag_id int NOT NULL REFERENCES tag_mst, PRIMARY KEY (cust_id, tag_id));
CREATE UNLOGGED TABLE chnl_lkp (chnl_cd text PRIMARY KEY, chnl_nm text NOT NULL);
CREATE UNLOGGED TABLE promo_mst (promo_id int PRIMARY KEY, promo_cd text NOT NULL, promo_nm text NOT NULL, strt_dt date NOT NULL, end_dt date NOT NULL);
CREATE UNLOGGED TABLE ord_hdr (o_id int PRIMARY KEY, ord_no text NOT NULL, cust_id int NOT NULL REFERENCES cust_mst, sls_rep_id int REFERENCES emp_mst,
  chnl_cd text NOT NULL REFERENCES chnl_lkp, o_dt date NOT NULL, rqd_dt date, sts_cd char(1) NOT NULL, cur_cd char(3) NOT NULL REFERENCES cur_mst,
  tot_amt numeric(14,2) NOT NULL DEFAULT 0, is_del char(1) NOT NULL DEFAULT 'N');
CREATE UNLOGGED TABLE ord_ln (o_id int NOT NULL REFERENCES ord_hdr, ln_no int NOT NULL, prd_id int NOT NULL REFERENCES prd_mst, qty int NOT NULL,
  unit_prc numeric(12,2) NOT NULL, disc_pct numeric(5,2) NOT NULL, tax_amt numeric(12,2) NOT NULL, PRIMARY KEY (o_id, ln_no));
CREATE UNLOGGED TABLE ord_promo (o_id int NOT NULL REFERENCES ord_hdr, promo_id int NOT NULL REFERENCES promo_mst, PRIMARY KEY (o_id, promo_id));
CREATE UNLOGGED TABLE ord_sts_hist (hist_id int PRIMARY KEY, o_id int NOT NULL REFERENCES ord_hdr, sts_cd char(1) NOT NULL, chg_at timestamp NOT NULL);
-- old orders moved out of the live tables; no foreign keys, as is usual for archives
CREATE UNLOGGED TABLE ord_hdr_arch (o_id int PRIMARY KEY, ord_no text NOT NULL, cust_id int NOT NULL, sls_rep_id int, o_dt date NOT NULL, sts_cd char(1) NOT NULL, cur_cd char(3) NOT NULL, tot_amt numeric(14,2) NOT NULL);
CREATE UNLOGGED TABLE ord_ln_arch (o_id int NOT NULL, ln_no int NOT NULL, prd_id int NOT NULL, qty int NOT NULL, unit_prc numeric(12,2) NOT NULL, disc_pct numeric(5,2) NOT NULL, PRIMARY KEY (o_id, ln_no));
CREATE UNLOGGED TABLE qte_hdr (qte_id int PRIMARY KEY, cust_id int NOT NULL REFERENCES cust_mst, qte_dt date NOT NULL, vld_til date NOT NULL, sts_cd char(1) NOT NULL, o_id int REFERENCES ord_hdr);
CREATE UNLOGGED TABLE qte_ln (qte_id int NOT NULL REFERENCES qte_hdr, ln_no int NOT NULL, prd_id int NOT NULL REFERENCES prd_mst, qty int NOT NULL, quo_prc numeric(12,2) NOT NULL, PRIMARY KEY (qte_id, ln_no));

INSERT INTO cust_seg_lkp VALUES ('RT','Retail'),('WS','Wholesale'),('EC','E-commerce'),('GV','Government');
INSERT INTO tag_mst SELECT n, (ARRAY['VIP','Credit hold','Seasonal','Reseller','Key account','New market'])[n] FROM generate_series(1, 6) n;
INSERT INTO chnl_lkp VALUES ('WEB','Website'),('PHN','Phone'),('FLD','Field visit'),('PTN','Partner');
INSERT INTO promo_mst SELECT n, 'PR' || n, 'Promo ' || n, date '2024-01-01' + (n - 1) * 90, date '2024-01-01' + (n - 1) * 90 + 30 FROM generate_series(1, 12) n;
-- 800 customers; 741..760 ordered only in the archive years, 761..800 never
INSERT INTO cust_mst
SELECT n, 'Client ' || lpad(n::text, 3, '0'), (ARRAY['RT','RT','WS','WS','EC','GV'])[1 + r(n,'seg',6)], g,
  CASE WHEN r(n,'noam',8) = 0 THEN NULL ELSE 7 + r(n,'am',20) END,
  CASE g WHEN 5 THEN 'AED' WHEN 6 THEN 'GBP' WHEN 7 THEN 'USD' WHEN 8 THEN 'EUR' ELSE 'INR' END,
  CASE WHEN r(n,'nocr',10) = 0 THEN NULL ELSE 100000 * (1 + r(n,'cr',20)) END,
  date '2021-06-01' + n, CASE WHEN n > 780 AND n % 2 = 0 THEN 'Y' ELSE 'N' END
FROM (SELECT n, 1 + r(n,'rg',8) AS g FROM generate_series(1, 800) n) q;
INSERT INTO cust_addr SELECT n * 2 + k, n, CASE k WHEN 0 THEN 'B' ELSE 'S' END, (ARRAY['Pune','Mumbai','Delhi','Chennai','Kolkata','Dubai','London','Boston','Berlin'])[1 + r(n * 2 + k,'city',9)], lpad(r(n,'pin',999999)::text, 6, '0'), CASE k WHEN 0 THEN 'Y' ELSE 'N' END
FROM generate_series(1, 800) n, generate_series(0, 1) k;
INSERT INTO cust_cntct SELECT n, n, 'Contact ' || n, 'c' || n || '@example.com', NULL FROM generate_series(1, 800) n;
INSERT INTO cust_tag SELECT c, t FROM generate_series(1, 800) c, generate_series(1, 6) t WHERE r(c * 10 + t, 'tg', 9) = 0;

-- live orders 2024-01-01 .. 2026-12-30; new customers keep joining (pool grows from 200 to 740)
CREATE TEMP TABLE o0 AS
SELECT n AS o_id, d, 1 + floor((200 + d * 540 / 1095) * power(r(n,'cu',1000000) / 1000000.0, 1.6))::int AS cust_id
FROM (SELECT n, floor(1095 * power(r(n,'od',1000000) / 1000000.0, 0.85))::int AS d FROM generate_series(1, 7000) n) q;
INSERT INTO ord_hdr
SELECT o.o_id, 'SO-' || lpad(o.o_id::text, 6, '0'), o.cust_id,
  CASE WHEN r(o.o_id,'norep',7) = 0 THEN NULL ELSE 31 + r(o.o_id,'rep',9) END,
  (ARRAY['WEB','WEB','PHN','FLD','PTN'])[1 + r(o.o_id,'ch',5)], date '2024-01-01' + o.d, date '2024-01-01' + o.d + 7,
  CASE WHEN r(o.o_id,'st',100) < 7 THEN 'X' WHEN r(o.o_id,'st',100) < 10 THEN 'D' WHEN o.d > 1080 THEN 'C' WHEN o.d > 1065 THEN 'S' ELSE 'V' END,
  c.cur_cd, 0, CASE WHEN r(o.o_id,'odel',50) = 0 THEN 'Y' ELSE 'N' END
FROM o0 o JOIN cust_mst c ON c.cust_id = o.cust_id ORDER BY o.o_id;
-- unit price = list price in force on the order date, expressed in the order currency
INSERT INTO ord_ln
SELECT o.o_id, k, x.pid, x.q, u.prc, x.disc, round(x.q * u.prc * (1 - x.disc / 100) * 0.18, 2)
FROM ord_hdr o CROSS JOIN LATERAL generate_series(1, 1 + r(o.o_id,'nl',4)) k
CROSS JOIN LATERAL (SELECT 1 + r(o.o_id * 10 + k, 'p', CASE WHEN o.o_dt >= '2026-01-01' THEN 270 ELSE 300 END) AS pid,
  1 + r(o.o_id * 10 + k, 'q', 12) AS q, (ARRAY[0,0,0,5,10,15])[1 + r(o.o_id * 10 + k, 'd', 6)]::numeric AS disc) x
CROSS JOIN LATERAL (SELECT round(h.lst_prc / f.rt_inr, 2) AS prc FROM prd_prc_hist h, fx_rt f
  WHERE h.prd_id = x.pid AND o.o_dt >= h.eff_from AND (h.eff_to IS NULL OR o.o_dt <= h.eff_to)
    AND f.cur_cd = o.cur_cd AND f.eff_dt = date_trunc('month', o.o_dt)::date) u;
UPDATE ord_hdr o SET tot_amt = s.t FROM (SELECT o_id, round(sum(qty * unit_prc * (1 - disc_pct / 100) + tax_amt), 2) t FROM ord_ln GROUP BY o_id) s WHERE s.o_id = o.o_id;
INSERT INTO ord_promo SELECT o.o_id, p.promo_id FROM ord_hdr o JOIN promo_mst p ON o.o_dt BETWEEN p.strt_dt AND p.end_dt WHERE r(o.o_id,'pm',4) = 0;
INSERT INTO ord_sts_hist SELECT row_number() OVER (ORDER BY o.o_id, v.k), o.o_id, v.s, o.o_dt + time '10:00' + make_interval(days => v.k)
FROM ord_hdr o, (VALUES ('D',0),('C',1),('S',3),('V',6)) v(s, k)
WHERE (o.sts_cd = 'D' AND v.k = 0) OR (o.sts_cd IN ('C','X') AND v.k <= 1) OR (o.sts_cd = 'S' AND v.k <= 3) OR o.sts_cd = 'V';
UPDATE ord_sts_hist h SET sts_cd = 'X' FROM ord_hdr o WHERE o.o_id = h.o_id AND o.sts_cd = 'X' AND h.sts_cd = 'C';

INSERT INTO ord_hdr_arch
SELECT 100000 + n, 'SO-A' || n, CASE WHEN n <= 20 THEN 740 + n ELSE 1 + r(n,'acu',200) END, 31 + r(n,'arep',9), date '2022-01-01' + r(n,'ad',729),
  CASE WHEN r(n,'ast',10) = 0 THEN 'X' ELSE 'V' END, 'INR', 0 FROM generate_series(1, 2000) n;
INSERT INTO ord_ln_arch SELECT h.o_id, k, 1 + r(h.o_id * 10 + k,'ap',300), 1 + r(h.o_id * 10 + k,'aq',12), 500 + r(h.o_id * 10 + k,'apr',6000), 0
FROM ord_hdr_arch h CROSS JOIN LATERAL generate_series(1, 1 + r(h.o_id,'anl',3)) k;
UPDATE ord_hdr_arch o SET tot_amt = s.t FROM (SELECT o_id, round(sum(qty * unit_prc * 1.18), 2) t FROM ord_ln_arch GROUP BY o_id) s WHERE s.o_id = o.o_id;

INSERT INTO qte_hdr SELECT n, o.cust_id, o.o_dt - 5, o.o_dt + 25, CASE WHEN r(n,'qc',3) = 0 THEN 'W' ELSE 'L' END, CASE WHEN r(n,'qc',3) = 0 THEN o.o_id END
FROM generate_series(1, 1200) n JOIN ord_hdr o ON o.o_id = n * 5;
INSERT INTO qte_ln SELECT q.qte_id, k, 1 + r(q.qte_id * 10 + k,'qp',270), 1 + r(q.qte_id * 10 + k,'qq',20), 200 + r(q.qte_id * 10 + k,'qr',5000) FROM qte_hdr q, generate_series(1, 2) k;

-- ===== warehousing and shipping =====
CREATE UNLOGGED TABLE whs_mst (whs_id int PRIMARY KEY, whs_nm text NOT NULL, rgn_id int NOT NULL REFERENCES rgn_mst, is_actv char(1) NOT NULL);
CREATE UNLOGGED TABLE carr_mst (carr_id int PRIMARY KEY, carr_nm text NOT NULL);
CREATE UNLOGGED TABLE shp_hdr (shp_id int PRIMARY KEY, o_id int NOT NULL REFERENCES ord_hdr, whs_id int NOT NULL REFERENCES whs_mst, carr_id int REFERENCES carr_mst, shp_dt date NOT NULL, dlv_dt date);
CREATE UNLOGGED TABLE shp_ln (shp_id int NOT NULL REFERENCES shp_hdr, o_id int NOT NULL, ln_no int NOT NULL, shp_qty int NOT NULL, PRIMARY KEY (shp_id, ln_no), FOREIGN KEY (o_id, ln_no) REFERENCES ord_ln);
CREATE UNLOGGED TABLE rtn_hdr (rtn_id int PRIMARY KEY, o_id int NOT NULL REFERENCES ord_hdr, rtn_dt date NOT NULL, rsn_cd text NOT NULL);
CREATE UNLOGGED TABLE rtn_ln (rtn_id int NOT NULL REFERENCES rtn_hdr, ln_no int NOT NULL, rtn_qty int NOT NULL, rfnd_amt numeric(12,2) NOT NULL, PRIMARY KEY (rtn_id, ln_no));
CREATE UNLOGGED TABLE stk_bal (whs_id int NOT NULL REFERENCES whs_mst, prd_id int NOT NULL REFERENCES prd_mst, on_hand int NOT NULL, rsvd_qty int NOT NULL, reord_lvl int, PRIMARY KEY (whs_id, prd_id));
CREATE UNLOGGED TABLE stk_mv (mv_id int PRIMARY KEY, whs_id int NOT NULL REFERENCES whs_mst, prd_id int NOT NULL REFERENCES prd_mst, mv_dt date NOT NULL, mv_typ text NOT NULL, qty int NOT NULL, ref_no text);
CREATE UNLOGGED TABLE stk_trf_hdr (trf_id int PRIMARY KEY, frm_whs int NOT NULL REFERENCES whs_mst, to_whs int NOT NULL REFERENCES whs_mst, trf_dt date NOT NULL, sts_cd char(1) NOT NULL);
CREATE UNLOGGED TABLE stk_trf_ln (trf_id int NOT NULL REFERENCES stk_trf_hdr, ln_no int NOT NULL, prd_id int NOT NULL REFERENCES prd_mst, qty int NOT NULL, PRIMARY KEY (trf_id, ln_no));
CREATE UNLOGGED TABLE cyc_cnt (cnt_id int PRIMARY KEY, whs_id int NOT NULL REFERENCES whs_mst, prd_id int NOT NULL REFERENCES prd_mst, cnt_dt date NOT NULL, sys_qty int NOT NULL, cnt_qty int NOT NULL);

INSERT INTO whs_mst VALUES (1,'Pune DC',1,'Y'),(2,'Delhi DC',2,'Y'),(3,'Chennai DC',3,'Y'),(4,'Dubai Hub',5,'Y'),(5,'London Store',6,'N');
INSERT INTO carr_mst VALUES (1,'BlueLine'),(2,'SwiftCargo'),(3,'Postal'),(4,'OwnFleet');
INSERT INTO shp_hdr SELECT row_number() OVER (ORDER BY o_id), o_id, 1 + r(o_id,'wh',4), CASE WHEN r(o_id,'nc',20) = 0 THEN NULL ELSE 1 + r(o_id,'ca',4) END, o_dt + 1 + r(o_id,'sd',4),
  CASE WHEN sts_cd = 'V' THEN o_dt + 1 + r(o_id,'sd',4) + 1 + r(o_id,'dd',8) END FROM ord_hdr WHERE sts_cd IN ('S','V');
INSERT INTO shp_ln SELECT s.shp_id, l.o_id, l.ln_no, l.qty FROM shp_hdr s JOIN ord_ln l USING (o_id);
INSERT INTO rtn_hdr SELECT row_number() OVER (ORDER BY o_id), o_id, o_dt + 15, (ARRAY['DMG','WRG','NLK'])[1 + r(o_id,'rs',3)] FROM ord_hdr WHERE sts_cd = 'V' AND r(o_id,'rt',12) = 0;
INSERT INTO rtn_ln SELECT h.rtn_id, l.ln_no, 1 + r(h.rtn_id * 10 + l.ln_no,'rq',l.qty), 0 FROM rtn_hdr h JOIN ord_ln l USING (o_id) WHERE l.ln_no = 1 OR r(h.rtn_id * 10 + l.ln_no,'rl',3) = 0;
UPDATE rtn_ln x SET rfnd_amt = round(x.rtn_qty * l.unit_prc * (1 - l.disc_pct / 100), 2) FROM rtn_hdr h, ord_ln l WHERE h.rtn_id = x.rtn_id AND l.o_id = h.o_id AND l.ln_no = x.ln_no;
INSERT INTO stk_bal SELECT w, p, r(w * 1000 + p,'oh',200), r(w * 1000 + p,'rv',20), CASE WHEN r(w * 1000 + p,'nr',6) = 0 THEN NULL ELSE 10 + r(w * 1000 + p,'ro',40) END FROM generate_series(1, 4) w, generate_series(1, 300) p;
INSERT INTO stk_mv SELECT n, 1 + r(n,'mw',4), 1 + r(n,'mp',300), date '2025-01-01' + r(n,'md',725), t, CASE t WHEN 'OUT' THEN -1 ELSE 1 END * (1 + r(n,'mq',30)), 'R' || n
FROM (SELECT n, (ARRAY['IN','OUT','OUT','ADJ'])[1 + r(n,'mt',4)] AS t FROM generate_series(1, 9000) n) q;
INSERT INTO stk_trf_hdr SELECT n, 1 + r(n,'f',4), 1 + (r(n,'f',4) + 1 + r(n,'t',3)) % 4, date '2025-01-01' + r(n,'td',725), (ARRAY['C','C','C','P'])[1 + r(n,'ts',4)] FROM generate_series(1, 300) n;
INSERT INTO stk_trf_ln SELECT h.trf_id, k, 1 + r(h.trf_id * 10 + k,'tp',300), 1 + r(h.trf_id * 10 + k,'tq',25) FROM stk_trf_hdr h, generate_series(1, 3) k;
INSERT INTO cyc_cnt SELECT n, 1 + r(n,'cw',4), 1 + r(n,'cp',300), date '2026-01-01' + r(n,'cd',360), q, q + r(n,'cv',7) - 3 FROM (SELECT n, 20 + r(n,'cs',150) AS q FROM generate_series(1, 600) n) x;

-- ===== purchasing =====
CREATE UNLOGGED TABLE supp_mst (supp_id int PRIMARY KEY, supp_nm text NOT NULL, cntry_cd char(2) NOT NULL REFERENCES cntry_mst, cur_cd char(3) NOT NULL REFERENCES cur_mst, rtg int, is_del char(1) NOT NULL DEFAULT 'N');
CREATE UNLOGGED TABLE prd_supp (prd_id int NOT NULL REFERENCES prd_mst, supp_id int NOT NULL REFERENCES supp_mst, lead_days int NOT NULL, unit_cost numeric(12,2) NOT NULL, pref_flg char(1) NOT NULL, PRIMARY KEY (prd_id, supp_id));
CREATE UNLOGGED TABLE po_hdr (po_id int PRIMARY KEY, supp_id int NOT NULL REFERENCES supp_mst, whs_id int NOT NULL REFERENCES whs_mst, po_dt date NOT NULL, exp_dt date NOT NULL, sts_cd char(1) NOT NULL, cur_cd char(3) NOT NULL REFERENCES cur_mst, buyer_id int REFERENCES emp_mst);
CREATE UNLOGGED TABLE po_ln (po_id int NOT NULL REFERENCES po_hdr, ln_no int NOT NULL, prd_id int NOT NULL REFERENCES prd_mst, qty int NOT NULL, unit_cost numeric(12,2) NOT NULL, PRIMARY KEY (po_id, ln_no));
CREATE UNLOGGED TABLE grn_hdr (grn_id int PRIMARY KEY, po_id int NOT NULL REFERENCES po_hdr, rcv_dt date NOT NULL);
CREATE UNLOGGED TABLE grn_ln (grn_id int NOT NULL REFERENCES grn_hdr, po_id int NOT NULL, ln_no int NOT NULL, rcv_qty int NOT NULL, rej_qty int NOT NULL, PRIMARY KEY (grn_id, ln_no), FOREIGN KEY (po_id, ln_no) REFERENCES po_ln);
CREATE UNLOGGED TABLE supp_inv (sinv_id int PRIMARY KEY, po_id int NOT NULL REFERENCES po_hdr, supp_id int NOT NULL REFERENCES supp_mst, inv_dt date NOT NULL, due_dt date NOT NULL, amt numeric(14,2) NOT NULL, sts_cd char(1) NOT NULL);
CREATE UNLOGGED TABLE supp_pay (spay_id int PRIMARY KEY, sinv_id int NOT NULL REFERENCES supp_inv, pay_dt date NOT NULL, amt numeric(14,2) NOT NULL);

INSERT INTO supp_mst SELECT n, 'Vendor ' || lpad(n::text, 2, '0'), c, CASE c WHEN 'IN' THEN 'INR' WHEN 'AE' THEN 'AED' WHEN 'GB' THEN 'GBP' WHEN 'US' THEN 'USD' ELSE 'EUR' END,
  CASE WHEN r(n,'nr',8) = 0 THEN NULL ELSE 1 + r(n,'rg',5) END, CASE WHEN n > 57 THEN 'Y' ELSE 'N' END
FROM (SELECT n, (ARRAY['IN','IN','IN','AE','GB','US','DE'])[1 + r(n,'sc',7)] AS c FROM generate_series(1, 60) n) q;
INSERT INTO prd_supp SELECT p.prd_id, s, 5 + r(p.prd_id * 100 + s,'ld',30), round(p.std_cost * (90 + r(p.prd_id * 100 + s,'uc',20)) / 100, 2), CASE WHEN s = 1 + p.prd_id % 55 THEN 'Y' ELSE 'N' END
FROM prd_mst p CROSS JOIN LATERAL (VALUES (1 + p.prd_id % 55), (1 + (p.prd_id + 7) % 55)) v(s);
INSERT INTO po_hdr SELECT n, s.supp_id, 1 + r(n,'pw',4), d, d + 14, CASE WHEN r(n,'px',12) = 0 THEN 'X' WHEN d > date '2026-12-05' THEN 'O' ELSE 'R' END, s.cur_cd, 31 + r(n,'by',20)
FROM (SELECT n, date '2025-01-01' + r(n,'pd',725) AS d FROM generate_series(1, 1500) n) q JOIN supp_mst s ON s.supp_id = 1 + r(q.n,'ps',55);
INSERT INTO po_ln SELECT h.po_id, k, x.pid, x.q, round(p.std_cost / f.rt_inr, 2) FROM po_hdr h CROSS JOIN LATERAL generate_series(1, 1 + r(h.po_id,'pl',4)) k
CROSS JOIN LATERAL (SELECT 1 + r(h.po_id * 10 + k,'pp',300) AS pid, 10 + r(h.po_id * 10 + k,'pq',90) AS q) x
JOIN prd_mst p ON p.prd_id = x.pid JOIN fx_rt f ON f.cur_cd = h.cur_cd AND f.eff_dt = date_trunc('month', h.po_dt)::date;
INSERT INTO grn_hdr SELECT row_number() OVER (ORDER BY po_id), po_id, po_dt + 7 + r(po_id,'gd',16) FROM po_hdr WHERE sts_cd = 'R';
INSERT INTO grn_ln SELECT g.grn_id, l.po_id, l.ln_no, l.qty, CASE WHEN r(l.po_id * 10 + l.ln_no,'rj',5 + r(h.supp_id,'bad',12)) = 0 THEN 1 + r(l.po_id * 10 + l.ln_no,'rjq',8) ELSE 0 END
FROM grn_hdr g JOIN po_hdr h USING (po_id) JOIN po_ln l USING (po_id);
INSERT INTO supp_inv SELECT g.grn_id, h.po_id, h.supp_id, g.rcv_dt + 2, g.rcv_dt + 32, s.t, CASE WHEN g.rcv_dt < date '2026-10-15' THEN 'P' ELSE 'O' END
FROM grn_hdr g JOIN po_hdr h USING (po_id) JOIN (SELECT po_id, round(sum(qty * unit_cost), 2) t FROM po_ln GROUP BY po_id) s USING (po_id);
INSERT INTO supp_pay SELECT sinv_id, sinv_id, due_dt - 3, amt FROM supp_inv WHERE sts_cd = 'P';

-- ===== receivables and ledger =====
CREATE UNLOGGED TABLE inv_hdr (inv_id int PRIMARY KEY, o_id int NOT NULL REFERENCES ord_hdr, cust_id int NOT NULL REFERENCES cust_mst, inv_dt date NOT NULL, due_dt date NOT NULL,
  net_amt numeric(14,2) NOT NULL, tax_amt numeric(14,2) NOT NULL, gross_amt numeric(14,2) NOT NULL, cur_cd char(3) NOT NULL REFERENCES cur_mst, sts_cd char(1) NOT NULL);
CREATE UNLOGGED TABLE pay_rcpt (rcpt_id int PRIMARY KEY, cust_id int NOT NULL REFERENCES cust_mst, rcpt_dt date NOT NULL, rcpt_amt numeric(14,2) NOT NULL, bnk_chg numeric(10,2) NOT NULL, cur_cd char(3) NOT NULL REFERENCES cur_mst, mode_cd text NOT NULL);
CREATE UNLOGGED TABLE pay_alloc (rcpt_id int NOT NULL REFERENCES pay_rcpt, inv_id int NOT NULL REFERENCES inv_hdr, alloc_amt numeric(14,2) NOT NULL, PRIMARY KEY (rcpt_id, inv_id));
CREATE UNLOGGED TABLE cr_note (cn_id int PRIMARY KEY, inv_id int NOT NULL REFERENCES inv_hdr, cn_dt date NOT NULL, cn_amt numeric(14,2) NOT NULL);
CREATE UNLOGGED TABLE gl_acct (acct_cd text PRIMARY KEY, acct_nm text NOT NULL, par_acct_cd text REFERENCES gl_acct, acct_typ char(1) NOT NULL);
CREATE UNLOGGED TABLE gl_jrnl_hdr (jrnl_id int PRIMARY KEY, jrnl_dt date NOT NULL, src_cd text NOT NULL);
CREATE UNLOGGED TABLE gl_jrnl_ln (jrnl_id int NOT NULL REFERENCES gl_jrnl_hdr, ln_no int NOT NULL, acct_cd text NOT NULL REFERENCES gl_acct, dept_id int REFERENCES dept_mst, dr_amt numeric(14,2) NOT NULL, cr_amt numeric(14,2) NOT NULL, PRIMARY KEY (jrnl_id, ln_no));
CREATE UNLOGGED TABLE bdgt (dept_id int NOT NULL REFERENCES dept_mst, bdgt_mth date NOT NULL, acct_cd text NOT NULL REFERENCES gl_acct, amt numeric(14,2) NOT NULL, PRIMARY KEY (dept_id, bdgt_mth, acct_cd));

INSERT INTO inv_hdr SELECT row_number() OVER (ORDER BY o.o_id), o.o_id, o.cust_id, s.shp_dt, s.shp_dt + 30, a.net, a.tax, a.net + a.tax, o.cur_cd, CASE WHEN r(o.o_id,'void',60) = 0 THEN 'V' ELSE 'O' END
FROM ord_hdr o JOIN shp_hdr s USING (o_id) JOIN (SELECT o_id, round(sum(qty * unit_prc * (1 - disc_pct / 100)), 2) net, sum(tax_amt) tax FROM ord_ln GROUP BY o_id) a USING (o_id) WHERE o.is_del = 'N';
-- one receipt per paid invoice: about 80% of older invoices, some part-paid
INSERT INTO pay_rcpt SELECT inv_id, cust_id, least(inv_dt + 5 + r(inv_id,'pdl',60), date '2026-12-30'),
  CASE WHEN r(inv_id,'part',8) = 0 THEN round(gross_amt / 2, 2) ELSE gross_amt END, r(inv_id,'bc',50), cur_cd, (ARRAY['BT','CC','UP','CQ'])[1 + r(inv_id,'md',4)]
FROM inv_hdr WHERE sts_cd <> 'V' AND inv_dt < date '2026-12-10' AND r(inv_id,'paid',100) < 85;
INSERT INTO pay_alloc SELECT rcpt_id, rcpt_id, rcpt_amt FROM pay_rcpt;
UPDATE inv_hdr i SET sts_cd = 'P' FROM pay_alloc a WHERE a.inv_id = i.inv_id AND a.alloc_amt >= i.gross_amt;
INSERT INTO cr_note SELECT row_number() OVER (ORDER BY inv_id), inv_id, inv_dt + 20, round(gross_amt * 0.1, 2) FROM inv_hdr WHERE sts_cd = 'O' AND r(inv_id,'cn',7) = 0;

INSERT INTO gl_acct VALUES ('4000','Revenue',NULL,'I'),('4100','Product revenue','4000','I'),('5000','Expenses',NULL,'E'),('5100','Salaries','5000','E'),('5200','Travel','5000','E'),('5300','Freight','5000','E'),('1200','Receivables',NULL,'A');
INSERT INTO gl_jrnl_hdr SELECT n, date '2025-01-01' + r(n,'jd',725), (ARRAY['AP','PAY','MAN'])[1 + r(n,'js',3)] FROM generate_series(1, 2500) n;
INSERT INTO gl_jrnl_ln SELECT h.jrnl_id, k, CASE k WHEN 1 THEN (ARRAY['5100','5200','5300'])[1 + r(h.jrnl_id,'ja',3)] ELSE '1200' END, CASE k WHEN 1 THEN 2 + r(h.jrnl_id,'jdp',13) END,
  CASE k WHEN 1 THEN 1000 + r(h.jrnl_id,'jam',90000) ELSE 0 END, CASE k WHEN 2 THEN 1000 + r(h.jrnl_id,'jam',90000) ELSE 0 END FROM gl_jrnl_hdr h, generate_series(1, 2) k;
INSERT INTO bdgt SELECT d, (date '2025-01-01' + make_interval(months => m))::date, a, 100000 + r(d * 1000 + m,'bg' || a, 400000) FROM generate_series(2, 14) d, generate_series(0, 23) m, unnest(ARRAY['5100','5200','5300']) a;

-- ===== support =====
CREATE UNLOGGED TABLE sla_pol (prty_cd text PRIMARY KEY, rsp_hrs int NOT NULL, rsl_hrs int NOT NULL);
CREATE UNLOGGED TABLE tkt_hdr (tkt_id int PRIMARY KEY, cust_id int NOT NULL REFERENCES cust_mst, o_id int, prd_id int REFERENCES prd_mst, asgn_id int REFERENCES emp_mst,
  prty_cd text NOT NULL REFERENCES sla_pol, sts_cd char(1) NOT NULL, opn_at timestamp NOT NULL, cls_at timestamp, is_del char(1) NOT NULL DEFAULT 'N');
CREATE UNLOGGED TABLE tkt_cmt (cmt_id int PRIMARY KEY, tkt_id int NOT NULL REFERENCES tkt_hdr, emp_id int REFERENCES emp_mst, cmt_at timestamp NOT NULL, is_intl char(1) NOT NULL);
CREATE UNLOGGED TABLE tkt_sts_hist (hist_id int PRIMARY KEY, tkt_id int NOT NULL REFERENCES tkt_hdr, sts_cd char(1) NOT NULL, chg_at timestamp NOT NULL);
CREATE UNLOGGED TABLE csat_rsp (tkt_id int PRIMARY KEY REFERENCES tkt_hdr, scr int NOT NULL, rsp_at timestamp NOT NULL);

INSERT INTO sla_pol VALUES ('P1',1,8),('P2',4,24),('P3',8,72),('P4',24,168);
INSERT INTO tkt_hdr
SELECT n, 1 + r(n,'tc',740), NULL, CASE WHEN r(n,'np',4) = 0 THEN NULL ELSE 1 + r(n,'tpr',300) END,
  CASE WHEN r(n,'na',12) = 0 THEN NULL ELSE 50 + r(n,'ta',10) END, p, CASE WHEN closed THEN 'C' WHEN r(n,'w',3) = 0 THEN 'W' ELSE 'O' END, o,
  CASE WHEN closed THEN o + make_interval(hours => 1 + r(n,'dur', CASE p WHEN 'P1' THEN 14 WHEN 'P2' THEN 40 WHEN 'P3' THEN 110 ELSE 220 END)) END,
  CASE WHEN r(n,'tdel',60) = 0 THEN 'Y' ELSE 'N' END
FROM (SELECT n, p, o, o < timestamp '2026-12-01' AND r(n,'cl',25) > 0 AS closed FROM (
  SELECT n, (ARRAY['P1','P2','P2','P3','P3','P3','P4','P4'])[1 + r(n,'pr',8)] AS p, timestamp '2025-01-01' + make_interval(hours => r(n,'op',17400)) AS o FROM generate_series(1, 3000) n) a) b;
INSERT INTO tkt_cmt SELECT row_number() OVER (ORDER BY t.tkt_id, k), t.tkt_id, CASE WHEN k = 1 THEN NULL ELSE coalesce(t.asgn_id, 50) END,
  t.opn_at + make_interval(hours => (k - 1) * (1 + r(t.tkt_id,'fr',6))), CASE WHEN k = 3 THEN 'Y' ELSE 'N' END FROM tkt_hdr t, generate_series(1, 3) k;
INSERT INTO tkt_sts_hist SELECT row_number() OVER (ORDER BY tkt_id, chg), tkt_id, s, chg FROM (SELECT tkt_id, 'O' AS s, opn_at AS chg FROM tkt_hdr UNION ALL SELECT tkt_id, 'C', cls_at FROM tkt_hdr WHERE cls_at IS NOT NULL) q;
INSERT INTO csat_rsp SELECT tkt_id, 1 + r(tkt_id,'cs',5), cls_at + interval '1 day' FROM tkt_hdr WHERE sts_cd = 'C' AND r(tkt_id,'cr',3) = 0;

-- ===== indexes: join and date columns of the larger tables (primary keys cover the header-to-line joins) =====
CREATE INDEX ON ord_hdr (cust_id); CREATE INDEX ON ord_hdr (o_dt); CREATE INDEX ON ord_ln (prd_id); CREATE INDEX ON ord_hdr_arch (cust_id);
CREATE INDEX ON shp_hdr (o_id); CREATE INDEX ON inv_hdr (cust_id); CREATE INDEX ON inv_hdr (o_id); CREATE INDEX ON pay_alloc (inv_id); CREATE INDEX ON cr_note (inv_id);
CREATE INDEX ON po_hdr (supp_id); CREATE INDEX ON grn_hdr (po_id); CREATE INDEX ON grn_ln (po_id, ln_no); CREATE INDEX ON tkt_hdr (cust_id); CREATE INDEX ON tkt_cmt (tkt_id);
CREATE INDEX ON stk_mv (prd_id, mv_dt); CREATE INDEX ON rtn_hdr (o_id);

COMMENT ON TABLE ord_hdr IS 'Sales order header';
COMMENT ON COLUMN ord_hdr.tot_amt IS 'Order total incl. tax, order currency';

DROP FUNCTION r(bigint, text, int);
DROP TABLE o0;
COMMIT;
ANALYZE;

GRANT CONNECT ON DATABASE bigshop TO dbsc_ro;
GRANT USAGE ON SCHEMA public TO dbsc_ro;
GRANT SELECT ON ALL TABLES IN SCHEMA public TO dbsc_ro;
