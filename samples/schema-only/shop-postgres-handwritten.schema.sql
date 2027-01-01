-- The shop sample written by hand: keys on the column lines and short type names.
-- load_log is not part of the sample; it is here for the other type spellings.

CREATE TABLE cust_mst (
    c_id    serial PRIMARY KEY,
    c_nm    varchar(60) NOT NULL,
    c_city  varchar(40) NOT NULL,
    c_seg   varchar(10) NOT NULL
);

CREATE TABLE PRD_MST (
    P_ID    SERIAL PRIMARY KEY,
    p_nm    VARCHAR(60) NOT NULL,
    p_cat   VARCHAR(30) NOT NULL,
    price   DECIMAL(10, 2) NOT NULL
);

CREATE TABLE public.ord_hdr (
    o_id    serial PRIMARY KEY,
    c_id    int NOT NULL REFERENCES cust_mst (c_id),
    o_dt    date NOT NULL,
    ship_dt date,
    sts     char(1) NOT NULL
);

CREATE TABLE ord_ln (
    o_id     integer NOT NULL REFERENCES ord_hdr,
    p_id     integer NOT NULL REFERENCES prd_mst,
    qty      int NOT NULL,
    rate     decimal(10,2) NOT NULL,
    disc_pct decimal(5,2) NOT NULL,
    PRIMARY KEY (o_id, p_id)
);

CREATE TABLE pay_txn (
    pay_id   int PRIMARY KEY,
    o_id     int NOT NULL,
    pay_dt   date NOT NULL,
    amt      decimal(12,2) NOT NULL,
    pay_mode varchar(10) NOT NULL
);

CREATE TABLE load_log (
    log_id    bigserial PRIMARY KEY,
    loaded_at timestamptz NOT NULL DEFAULT now(),
    seen_at   timestamp,
    ok        bool NOT NULL DEFAULT true,
    rows_in   int8,
    took      float8,
    note      text
);

CREATE VIEW v_order_total AS
SELECT o_id, sum(round(qty * rate * (1 - disc_pct / 100), 2)) AS total FROM ord_ln GROUP BY o_id;

COMMENT ON TABLE ord_hdr IS 'Order header, one row per order';
COMMENT ON COLUMN ord_hdr.sts IS 'N=New, S=Shipped, C=Cancelled, R=Returned';
