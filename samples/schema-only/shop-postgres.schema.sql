--
-- PostgreSQL database dump
--

\restrict sample

-- Dumped from database version 16.16 (Debian 16.16-1.pgdg13+1)
-- Dumped by pg_dump version 16.16 (Debian 16.16-1.pgdg13+1)

SET statement_timeout = 0;
SET lock_timeout = 0;
SET idle_in_transaction_session_timeout = 0;
SET client_encoding = 'UTF8';
SET standard_conforming_strings = on;
SELECT pg_catalog.set_config('search_path', '', false);
SET check_function_bodies = false;
SET xmloption = content;
SET client_min_messages = warning;
SET row_security = off;

SET default_tablespace = '';

SET default_table_access_method = heap;

--
-- Name: cust_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.cust_mst (
    c_id integer NOT NULL,
    c_nm character varying(60) NOT NULL,
    c_city character varying(40) NOT NULL,
    c_seg character varying(10) NOT NULL
);


--
-- Name: ord_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.ord_hdr (
    o_id integer NOT NULL,
    c_id integer NOT NULL,
    o_dt date NOT NULL,
    ship_dt date,
    sts character(1) NOT NULL
);


--
-- Name: TABLE ord_hdr; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON TABLE public.ord_hdr IS 'Order header, one row per order';


--
-- Name: COLUMN ord_hdr.sts; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.ord_hdr.sts IS 'N=New, S=Shipped, C=Cancelled, R=Returned';


--
-- Name: ord_ln; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.ord_ln (
    o_id integer NOT NULL,
    p_id integer NOT NULL,
    qty integer NOT NULL,
    rate numeric(10,2) NOT NULL,
    disc_pct numeric(5,2) NOT NULL
);


--
-- Name: pay_txn; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.pay_txn (
    pay_id integer NOT NULL,
    o_id integer NOT NULL,
    pay_dt date NOT NULL,
    amt numeric(12,2) NOT NULL,
    pay_mode character varying(10) NOT NULL
);


--
-- Name: prd_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.prd_mst (
    p_id integer NOT NULL,
    p_nm character varying(60) NOT NULL,
    p_cat character varying(30) NOT NULL,
    price numeric(10,2) NOT NULL
);


--
-- Name: v_order_total; Type: VIEW; Schema: public; Owner: -
--

CREATE VIEW public.v_order_total AS
 SELECT o_id,
    sum(round((((qty)::numeric * rate) * ((1)::numeric - (disc_pct / (100)::numeric))), 2)) AS total
   FROM public.ord_ln
  GROUP BY o_id;


--
-- Name: cust_mst cust_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_mst
    ADD CONSTRAINT cust_mst_pkey PRIMARY KEY (c_id);


--
-- Name: ord_hdr ord_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_hdr
    ADD CONSTRAINT ord_hdr_pkey PRIMARY KEY (o_id);


--
-- Name: ord_ln ord_ln_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_ln
    ADD CONSTRAINT ord_ln_pkey PRIMARY KEY (o_id, p_id);


--
-- Name: pay_txn pay_txn_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pay_txn
    ADD CONSTRAINT pay_txn_pkey PRIMARY KEY (pay_id);


--
-- Name: prd_mst prd_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prd_mst
    ADD CONSTRAINT prd_mst_pkey PRIMARY KEY (p_id);


--
-- Name: ord_hdr ord_hdr_c_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_hdr
    ADD CONSTRAINT ord_hdr_c_id_fkey FOREIGN KEY (c_id) REFERENCES public.cust_mst(c_id);


--
-- Name: ord_ln ord_ln_o_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_ln
    ADD CONSTRAINT ord_ln_o_id_fkey FOREIGN KEY (o_id) REFERENCES public.ord_hdr(o_id);


--
-- Name: ord_ln ord_ln_p_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_ln
    ADD CONSTRAINT ord_ln_p_id_fkey FOREIGN KEY (p_id) REFERENCES public.prd_mst(p_id);


--
-- PostgreSQL database dump complete
--

\unrestrict sample

