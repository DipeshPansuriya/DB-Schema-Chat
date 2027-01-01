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
-- Name: att_log; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.att_log (
    emp_id integer NOT NULL,
    att_dt date NOT NULL,
    in_tm time without time zone,
    out_tm time without time zone
);


--
-- Name: bdgt; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.bdgt (
    dept_id integer NOT NULL,
    bdgt_mth date NOT NULL,
    acct_cd text NOT NULL,
    amt numeric(14,2) NOT NULL
);


--
-- Name: brnd_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.brnd_mst (
    brnd_id integer NOT NULL,
    brnd_nm text NOT NULL
);


--
-- Name: carr_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.carr_mst (
    carr_id integer NOT NULL,
    carr_nm text NOT NULL
);


--
-- Name: cat_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.cat_mst (
    cat_id integer NOT NULL,
    cat_nm text NOT NULL,
    par_cat_id integer
);


--
-- Name: chnl_lkp; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.chnl_lkp (
    chnl_cd text NOT NULL,
    chnl_nm text NOT NULL
);


--
-- Name: cntry_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.cntry_mst (
    cntry_cd character(2) NOT NULL,
    cntry_nm text NOT NULL
);


--
-- Name: cr_note; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.cr_note (
    cn_id integer NOT NULL,
    inv_id integer NOT NULL,
    cn_dt date NOT NULL,
    cn_amt numeric(14,2) NOT NULL
);


--
-- Name: csat_rsp; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.csat_rsp (
    tkt_id integer NOT NULL,
    scr integer NOT NULL,
    rsp_at timestamp without time zone NOT NULL
);


--
-- Name: cur_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.cur_mst (
    cur_cd character(3) NOT NULL,
    cur_nm text NOT NULL
);


--
-- Name: cust_addr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.cust_addr (
    addr_id integer NOT NULL,
    cust_id integer NOT NULL,
    addr_typ character(1) NOT NULL,
    city text NOT NULL,
    pin text,
    is_prim character(1) NOT NULL
);


--
-- Name: cust_cntct; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.cust_cntct (
    cntct_id integer NOT NULL,
    cust_id integer NOT NULL,
    cntct_nm text NOT NULL,
    email text,
    ph text
);


--
-- Name: cust_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.cust_mst (
    cust_id integer NOT NULL,
    cust_nm text NOT NULL,
    seg_cd text NOT NULL,
    rgn_id integer NOT NULL,
    acct_mgr_id integer,
    cur_cd character(3) NOT NULL,
    cr_lmt numeric(12,2),
    crt_dt date NOT NULL,
    is_del character(1) DEFAULT 'N'::bpchar NOT NULL
);


--
-- Name: cust_seg_lkp; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.cust_seg_lkp (
    seg_cd text NOT NULL,
    seg_nm text NOT NULL
);


--
-- Name: cust_tag; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.cust_tag (
    cust_id integer NOT NULL,
    tag_id integer NOT NULL
);


--
-- Name: cyc_cnt; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.cyc_cnt (
    cnt_id integer NOT NULL,
    whs_id integer NOT NULL,
    prd_id integer NOT NULL,
    cnt_dt date NOT NULL,
    sys_qty integer NOT NULL,
    cnt_qty integer NOT NULL
);


--
-- Name: dept_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.dept_mst (
    dept_id integer NOT NULL,
    dept_nm text NOT NULL,
    par_dept_id integer
);


--
-- Name: emp_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.emp_mst (
    emp_id integer NOT NULL,
    emp_nm text NOT NULL,
    dept_id integer NOT NULL,
    mgr_id integer,
    grd_cd text NOT NULL,
    rgn_id integer,
    hire_dt date NOT NULL,
    term_dt date,
    is_del character(1) DEFAULT 'N'::bpchar NOT NULL
);


--
-- Name: emp_sal_hist; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.emp_sal_hist (
    emp_id integer NOT NULL,
    eff_from date NOT NULL,
    eff_to date,
    ann_sal numeric(12,2) NOT NULL
);


--
-- Name: emp_skl; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.emp_skl (
    emp_id integer NOT NULL,
    skl_id integer NOT NULL,
    lvl integer NOT NULL
);


--
-- Name: exp_clm; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.exp_clm (
    clm_id integer NOT NULL,
    emp_id integer NOT NULL,
    clm_dt date NOT NULL,
    amt numeric(12,2) NOT NULL,
    cur_cd character(3) NOT NULL,
    sts_cd character(1) NOT NULL
);


--
-- Name: fx_rt; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.fx_rt (
    cur_cd character(3) NOT NULL,
    eff_dt date NOT NULL,
    rt_inr numeric(12,4) NOT NULL
);


--
-- Name: gl_acct; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.gl_acct (
    acct_cd text NOT NULL,
    acct_nm text NOT NULL,
    par_acct_cd text,
    acct_typ character(1) NOT NULL
);


--
-- Name: gl_jrnl_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.gl_jrnl_hdr (
    jrnl_id integer NOT NULL,
    jrnl_dt date NOT NULL,
    src_cd text NOT NULL
);


--
-- Name: gl_jrnl_ln; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.gl_jrnl_ln (
    jrnl_id integer NOT NULL,
    ln_no integer NOT NULL,
    acct_cd text NOT NULL,
    dept_id integer,
    dr_amt numeric(14,2) NOT NULL,
    cr_amt numeric(14,2) NOT NULL
);


--
-- Name: grn_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.grn_hdr (
    grn_id integer NOT NULL,
    po_id integer NOT NULL,
    rcv_dt date NOT NULL
);


--
-- Name: grn_ln; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.grn_ln (
    grn_id integer NOT NULL,
    po_id integer NOT NULL,
    ln_no integer NOT NULL,
    rcv_qty integer NOT NULL,
    rej_qty integer NOT NULL
);


--
-- Name: inv_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.inv_hdr (
    inv_id integer NOT NULL,
    o_id integer NOT NULL,
    cust_id integer NOT NULL,
    inv_dt date NOT NULL,
    due_dt date NOT NULL,
    net_amt numeric(14,2) NOT NULL,
    tax_amt numeric(14,2) NOT NULL,
    gross_amt numeric(14,2) NOT NULL,
    cur_cd character(3) NOT NULL,
    sts_cd character(1) NOT NULL
);


--
-- Name: job_grd; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.job_grd (
    grd_cd text NOT NULL,
    grd_nm text NOT NULL,
    min_sal numeric(12,2) NOT NULL,
    max_sal numeric(12,2) NOT NULL
);


--
-- Name: lkp_cd; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.lkp_cd (
    lkp_typ text NOT NULL,
    cd text NOT NULL,
    descr text NOT NULL
);


--
-- Name: lv_req; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.lv_req (
    lv_id integer NOT NULL,
    emp_id integer NOT NULL,
    lv_typ text NOT NULL,
    frm_dt date NOT NULL,
    to_dt date NOT NULL,
    days_cnt integer NOT NULL,
    sts_cd character(1) NOT NULL
);


--
-- Name: ord_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.ord_hdr (
    o_id integer NOT NULL,
    ord_no text NOT NULL,
    cust_id integer NOT NULL,
    sls_rep_id integer,
    chnl_cd text NOT NULL,
    o_dt date NOT NULL,
    rqd_dt date,
    sts_cd character(1) NOT NULL,
    cur_cd character(3) NOT NULL,
    tot_amt numeric(14,2) DEFAULT 0 NOT NULL,
    is_del character(1) DEFAULT 'N'::bpchar NOT NULL
);


--
-- Name: TABLE ord_hdr; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON TABLE public.ord_hdr IS 'Sales order header';


--
-- Name: COLUMN ord_hdr.tot_amt; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.ord_hdr.tot_amt IS 'Order total incl. tax, order currency';


--
-- Name: ord_hdr_arch; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.ord_hdr_arch (
    o_id integer NOT NULL,
    ord_no text NOT NULL,
    cust_id integer NOT NULL,
    sls_rep_id integer,
    o_dt date NOT NULL,
    sts_cd character(1) NOT NULL,
    cur_cd character(3) NOT NULL,
    tot_amt numeric(14,2) NOT NULL
);


--
-- Name: ord_ln; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.ord_ln (
    o_id integer NOT NULL,
    ln_no integer NOT NULL,
    prd_id integer NOT NULL,
    qty integer NOT NULL,
    unit_prc numeric(12,2) NOT NULL,
    disc_pct numeric(5,2) NOT NULL,
    tax_amt numeric(12,2) NOT NULL
);


--
-- Name: ord_ln_arch; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.ord_ln_arch (
    o_id integer NOT NULL,
    ln_no integer NOT NULL,
    prd_id integer NOT NULL,
    qty integer NOT NULL,
    unit_prc numeric(12,2) NOT NULL,
    disc_pct numeric(5,2) NOT NULL
);


--
-- Name: ord_promo; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.ord_promo (
    o_id integer NOT NULL,
    promo_id integer NOT NULL
);


--
-- Name: ord_sts_hist; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.ord_sts_hist (
    hist_id integer NOT NULL,
    o_id integer NOT NULL,
    sts_cd character(1) NOT NULL,
    chg_at timestamp without time zone NOT NULL
);


--
-- Name: pay_alloc; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.pay_alloc (
    rcpt_id integer NOT NULL,
    inv_id integer NOT NULL,
    alloc_amt numeric(14,2) NOT NULL
);


--
-- Name: pay_rcpt; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.pay_rcpt (
    rcpt_id integer NOT NULL,
    cust_id integer NOT NULL,
    rcpt_dt date NOT NULL,
    rcpt_amt numeric(14,2) NOT NULL,
    bnk_chg numeric(10,2) NOT NULL,
    cur_cd character(3) NOT NULL,
    mode_cd text NOT NULL
);


--
-- Name: perf_rvw; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.perf_rvw (
    emp_id integer NOT NULL,
    rvw_yr integer NOT NULL,
    rating integer NOT NULL,
    rvwr_id integer
);


--
-- Name: po_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.po_hdr (
    po_id integer NOT NULL,
    supp_id integer NOT NULL,
    whs_id integer NOT NULL,
    po_dt date NOT NULL,
    exp_dt date NOT NULL,
    sts_cd character(1) NOT NULL,
    cur_cd character(3) NOT NULL,
    buyer_id integer
);


--
-- Name: po_ln; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.po_ln (
    po_id integer NOT NULL,
    ln_no integer NOT NULL,
    prd_id integer NOT NULL,
    qty integer NOT NULL,
    unit_cost numeric(12,2) NOT NULL
);


--
-- Name: prd_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.prd_mst (
    prd_id integer NOT NULL,
    sku text NOT NULL,
    prd_nm text NOT NULL,
    cat_id integer NOT NULL,
    brnd_id integer,
    std_cost numeric(12,2) NOT NULL,
    lnch_dt date NOT NULL,
    dscn_dt date,
    is_del character(1) DEFAULT 'N'::bpchar NOT NULL
);


--
-- Name: prd_prc_hist; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.prd_prc_hist (
    prd_id integer NOT NULL,
    eff_from date NOT NULL,
    eff_to date,
    lst_prc numeric(12,2) NOT NULL
);


--
-- Name: prd_supp; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.prd_supp (
    prd_id integer NOT NULL,
    supp_id integer NOT NULL,
    lead_days integer NOT NULL,
    unit_cost numeric(12,2) NOT NULL,
    pref_flg character(1) NOT NULL
);


--
-- Name: promo_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.promo_mst (
    promo_id integer NOT NULL,
    promo_cd text NOT NULL,
    promo_nm text NOT NULL,
    strt_dt date NOT NULL,
    end_dt date NOT NULL
);


--
-- Name: qte_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.qte_hdr (
    qte_id integer NOT NULL,
    cust_id integer NOT NULL,
    qte_dt date NOT NULL,
    vld_til date NOT NULL,
    sts_cd character(1) NOT NULL,
    o_id integer
);


--
-- Name: qte_ln; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.qte_ln (
    qte_id integer NOT NULL,
    ln_no integer NOT NULL,
    prd_id integer NOT NULL,
    qty integer NOT NULL,
    quo_prc numeric(12,2) NOT NULL
);


--
-- Name: rgn_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.rgn_mst (
    rgn_id integer NOT NULL,
    rgn_nm text NOT NULL,
    cntry_cd character(2) NOT NULL
);


--
-- Name: rtn_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.rtn_hdr (
    rtn_id integer NOT NULL,
    o_id integer NOT NULL,
    rtn_dt date NOT NULL,
    rsn_cd text NOT NULL
);


--
-- Name: rtn_ln; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.rtn_ln (
    rtn_id integer NOT NULL,
    ln_no integer NOT NULL,
    rtn_qty integer NOT NULL,
    rfnd_amt numeric(12,2) NOT NULL
);


--
-- Name: shp_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.shp_hdr (
    shp_id integer NOT NULL,
    o_id integer NOT NULL,
    whs_id integer NOT NULL,
    carr_id integer,
    shp_dt date NOT NULL,
    dlv_dt date
);


--
-- Name: shp_ln; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.shp_ln (
    shp_id integer NOT NULL,
    o_id integer NOT NULL,
    ln_no integer NOT NULL,
    shp_qty integer NOT NULL
);


--
-- Name: skl_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.skl_mst (
    skl_id integer NOT NULL,
    skl_nm text NOT NULL
);


--
-- Name: sla_pol; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.sla_pol (
    prty_cd text NOT NULL,
    rsp_hrs integer NOT NULL,
    rsl_hrs integer NOT NULL
);


--
-- Name: stk_bal; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.stk_bal (
    whs_id integer NOT NULL,
    prd_id integer NOT NULL,
    on_hand integer NOT NULL,
    rsvd_qty integer NOT NULL,
    reord_lvl integer
);


--
-- Name: stk_mv; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.stk_mv (
    mv_id integer NOT NULL,
    whs_id integer NOT NULL,
    prd_id integer NOT NULL,
    mv_dt date NOT NULL,
    mv_typ text NOT NULL,
    qty integer NOT NULL,
    ref_no text
);


--
-- Name: stk_trf_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.stk_trf_hdr (
    trf_id integer NOT NULL,
    frm_whs integer NOT NULL,
    to_whs integer NOT NULL,
    trf_dt date NOT NULL,
    sts_cd character(1) NOT NULL
);


--
-- Name: stk_trf_ln; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.stk_trf_ln (
    trf_id integer NOT NULL,
    ln_no integer NOT NULL,
    prd_id integer NOT NULL,
    qty integer NOT NULL
);


--
-- Name: supp_inv; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.supp_inv (
    sinv_id integer NOT NULL,
    po_id integer NOT NULL,
    supp_id integer NOT NULL,
    inv_dt date NOT NULL,
    due_dt date NOT NULL,
    amt numeric(14,2) NOT NULL,
    sts_cd character(1) NOT NULL
);


--
-- Name: supp_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.supp_mst (
    supp_id integer NOT NULL,
    supp_nm text NOT NULL,
    cntry_cd character(2) NOT NULL,
    cur_cd character(3) NOT NULL,
    rtg integer,
    is_del character(1) DEFAULT 'N'::bpchar NOT NULL
);


--
-- Name: supp_pay; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.supp_pay (
    spay_id integer NOT NULL,
    sinv_id integer NOT NULL,
    pay_dt date NOT NULL,
    amt numeric(14,2) NOT NULL
);


--
-- Name: tag_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.tag_mst (
    tag_id integer NOT NULL,
    tag_nm text NOT NULL
);


--
-- Name: tkt_cmt; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.tkt_cmt (
    cmt_id integer NOT NULL,
    tkt_id integer NOT NULL,
    emp_id integer,
    cmt_at timestamp without time zone NOT NULL,
    is_intl character(1) NOT NULL
);


--
-- Name: tkt_hdr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.tkt_hdr (
    tkt_id integer NOT NULL,
    cust_id integer NOT NULL,
    o_id integer,
    prd_id integer,
    asgn_id integer,
    prty_cd text NOT NULL,
    sts_cd character(1) NOT NULL,
    opn_at timestamp without time zone NOT NULL,
    cls_at timestamp without time zone,
    is_del character(1) DEFAULT 'N'::bpchar NOT NULL
);


--
-- Name: tkt_sts_hist; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.tkt_sts_hist (
    hist_id integer NOT NULL,
    tkt_id integer NOT NULL,
    sts_cd character(1) NOT NULL,
    chg_at timestamp without time zone NOT NULL
);


--
-- Name: trn_crs; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.trn_crs (
    crs_id integer NOT NULL,
    crs_nm text NOT NULL,
    hrs integer NOT NULL
);


--
-- Name: trn_enr; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.trn_enr (
    emp_id integer NOT NULL,
    crs_id integer NOT NULL,
    enr_dt date NOT NULL,
    cmpl_dt date
);


--
-- Name: whs_mst; Type: TABLE; Schema: public; Owner: -
--

CREATE UNLOGGED TABLE public.whs_mst (
    whs_id integer NOT NULL,
    whs_nm text NOT NULL,
    rgn_id integer NOT NULL,
    is_actv character(1) NOT NULL
);


--
-- Name: att_log att_log_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.att_log
    ADD CONSTRAINT att_log_pkey PRIMARY KEY (emp_id, att_dt);


--
-- Name: bdgt bdgt_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.bdgt
    ADD CONSTRAINT bdgt_pkey PRIMARY KEY (dept_id, bdgt_mth, acct_cd);


--
-- Name: brnd_mst brnd_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.brnd_mst
    ADD CONSTRAINT brnd_mst_pkey PRIMARY KEY (brnd_id);


--
-- Name: carr_mst carr_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.carr_mst
    ADD CONSTRAINT carr_mst_pkey PRIMARY KEY (carr_id);


--
-- Name: cat_mst cat_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cat_mst
    ADD CONSTRAINT cat_mst_pkey PRIMARY KEY (cat_id);


--
-- Name: chnl_lkp chnl_lkp_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.chnl_lkp
    ADD CONSTRAINT chnl_lkp_pkey PRIMARY KEY (chnl_cd);


--
-- Name: cntry_mst cntry_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cntry_mst
    ADD CONSTRAINT cntry_mst_pkey PRIMARY KEY (cntry_cd);


--
-- Name: cr_note cr_note_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cr_note
    ADD CONSTRAINT cr_note_pkey PRIMARY KEY (cn_id);


--
-- Name: csat_rsp csat_rsp_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.csat_rsp
    ADD CONSTRAINT csat_rsp_pkey PRIMARY KEY (tkt_id);


--
-- Name: cur_mst cur_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cur_mst
    ADD CONSTRAINT cur_mst_pkey PRIMARY KEY (cur_cd);


--
-- Name: cust_addr cust_addr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_addr
    ADD CONSTRAINT cust_addr_pkey PRIMARY KEY (addr_id);


--
-- Name: cust_cntct cust_cntct_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_cntct
    ADD CONSTRAINT cust_cntct_pkey PRIMARY KEY (cntct_id);


--
-- Name: cust_mst cust_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_mst
    ADD CONSTRAINT cust_mst_pkey PRIMARY KEY (cust_id);


--
-- Name: cust_seg_lkp cust_seg_lkp_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_seg_lkp
    ADD CONSTRAINT cust_seg_lkp_pkey PRIMARY KEY (seg_cd);


--
-- Name: cust_tag cust_tag_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_tag
    ADD CONSTRAINT cust_tag_pkey PRIMARY KEY (cust_id, tag_id);


--
-- Name: cyc_cnt cyc_cnt_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cyc_cnt
    ADD CONSTRAINT cyc_cnt_pkey PRIMARY KEY (cnt_id);


--
-- Name: dept_mst dept_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.dept_mst
    ADD CONSTRAINT dept_mst_pkey PRIMARY KEY (dept_id);


--
-- Name: emp_mst emp_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.emp_mst
    ADD CONSTRAINT emp_mst_pkey PRIMARY KEY (emp_id);


--
-- Name: emp_sal_hist emp_sal_hist_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.emp_sal_hist
    ADD CONSTRAINT emp_sal_hist_pkey PRIMARY KEY (emp_id, eff_from);


--
-- Name: emp_skl emp_skl_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.emp_skl
    ADD CONSTRAINT emp_skl_pkey PRIMARY KEY (emp_id, skl_id);


--
-- Name: exp_clm exp_clm_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.exp_clm
    ADD CONSTRAINT exp_clm_pkey PRIMARY KEY (clm_id);


--
-- Name: fx_rt fx_rt_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.fx_rt
    ADD CONSTRAINT fx_rt_pkey PRIMARY KEY (cur_cd, eff_dt);


--
-- Name: gl_acct gl_acct_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gl_acct
    ADD CONSTRAINT gl_acct_pkey PRIMARY KEY (acct_cd);


--
-- Name: gl_jrnl_hdr gl_jrnl_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gl_jrnl_hdr
    ADD CONSTRAINT gl_jrnl_hdr_pkey PRIMARY KEY (jrnl_id);


--
-- Name: gl_jrnl_ln gl_jrnl_ln_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gl_jrnl_ln
    ADD CONSTRAINT gl_jrnl_ln_pkey PRIMARY KEY (jrnl_id, ln_no);


--
-- Name: grn_hdr grn_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.grn_hdr
    ADD CONSTRAINT grn_hdr_pkey PRIMARY KEY (grn_id);


--
-- Name: grn_ln grn_ln_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.grn_ln
    ADD CONSTRAINT grn_ln_pkey PRIMARY KEY (grn_id, ln_no);


--
-- Name: inv_hdr inv_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.inv_hdr
    ADD CONSTRAINT inv_hdr_pkey PRIMARY KEY (inv_id);


--
-- Name: job_grd job_grd_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.job_grd
    ADD CONSTRAINT job_grd_pkey PRIMARY KEY (grd_cd);


--
-- Name: lkp_cd lkp_cd_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lkp_cd
    ADD CONSTRAINT lkp_cd_pkey PRIMARY KEY (lkp_typ, cd);


--
-- Name: lv_req lv_req_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lv_req
    ADD CONSTRAINT lv_req_pkey PRIMARY KEY (lv_id);


--
-- Name: ord_hdr_arch ord_hdr_arch_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_hdr_arch
    ADD CONSTRAINT ord_hdr_arch_pkey PRIMARY KEY (o_id);


--
-- Name: ord_hdr ord_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_hdr
    ADD CONSTRAINT ord_hdr_pkey PRIMARY KEY (o_id);


--
-- Name: ord_ln_arch ord_ln_arch_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_ln_arch
    ADD CONSTRAINT ord_ln_arch_pkey PRIMARY KEY (o_id, ln_no);


--
-- Name: ord_ln ord_ln_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_ln
    ADD CONSTRAINT ord_ln_pkey PRIMARY KEY (o_id, ln_no);


--
-- Name: ord_promo ord_promo_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_promo
    ADD CONSTRAINT ord_promo_pkey PRIMARY KEY (o_id, promo_id);


--
-- Name: ord_sts_hist ord_sts_hist_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_sts_hist
    ADD CONSTRAINT ord_sts_hist_pkey PRIMARY KEY (hist_id);


--
-- Name: pay_alloc pay_alloc_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pay_alloc
    ADD CONSTRAINT pay_alloc_pkey PRIMARY KEY (rcpt_id, inv_id);


--
-- Name: pay_rcpt pay_rcpt_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pay_rcpt
    ADD CONSTRAINT pay_rcpt_pkey PRIMARY KEY (rcpt_id);


--
-- Name: perf_rvw perf_rvw_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.perf_rvw
    ADD CONSTRAINT perf_rvw_pkey PRIMARY KEY (emp_id, rvw_yr);


--
-- Name: po_hdr po_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.po_hdr
    ADD CONSTRAINT po_hdr_pkey PRIMARY KEY (po_id);


--
-- Name: po_ln po_ln_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.po_ln
    ADD CONSTRAINT po_ln_pkey PRIMARY KEY (po_id, ln_no);


--
-- Name: prd_mst prd_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prd_mst
    ADD CONSTRAINT prd_mst_pkey PRIMARY KEY (prd_id);


--
-- Name: prd_mst prd_mst_sku_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prd_mst
    ADD CONSTRAINT prd_mst_sku_key UNIQUE (sku);


--
-- Name: prd_prc_hist prd_prc_hist_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prd_prc_hist
    ADD CONSTRAINT prd_prc_hist_pkey PRIMARY KEY (prd_id, eff_from);


--
-- Name: prd_supp prd_supp_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prd_supp
    ADD CONSTRAINT prd_supp_pkey PRIMARY KEY (prd_id, supp_id);


--
-- Name: promo_mst promo_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.promo_mst
    ADD CONSTRAINT promo_mst_pkey PRIMARY KEY (promo_id);


--
-- Name: qte_hdr qte_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.qte_hdr
    ADD CONSTRAINT qte_hdr_pkey PRIMARY KEY (qte_id);


--
-- Name: qte_ln qte_ln_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.qte_ln
    ADD CONSTRAINT qte_ln_pkey PRIMARY KEY (qte_id, ln_no);


--
-- Name: rgn_mst rgn_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.rgn_mst
    ADD CONSTRAINT rgn_mst_pkey PRIMARY KEY (rgn_id);


--
-- Name: rtn_hdr rtn_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.rtn_hdr
    ADD CONSTRAINT rtn_hdr_pkey PRIMARY KEY (rtn_id);


--
-- Name: rtn_ln rtn_ln_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.rtn_ln
    ADD CONSTRAINT rtn_ln_pkey PRIMARY KEY (rtn_id, ln_no);


--
-- Name: shp_hdr shp_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.shp_hdr
    ADD CONSTRAINT shp_hdr_pkey PRIMARY KEY (shp_id);


--
-- Name: shp_ln shp_ln_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.shp_ln
    ADD CONSTRAINT shp_ln_pkey PRIMARY KEY (shp_id, ln_no);


--
-- Name: skl_mst skl_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.skl_mst
    ADD CONSTRAINT skl_mst_pkey PRIMARY KEY (skl_id);


--
-- Name: sla_pol sla_pol_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sla_pol
    ADD CONSTRAINT sla_pol_pkey PRIMARY KEY (prty_cd);


--
-- Name: stk_bal stk_bal_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_bal
    ADD CONSTRAINT stk_bal_pkey PRIMARY KEY (whs_id, prd_id);


--
-- Name: stk_mv stk_mv_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_mv
    ADD CONSTRAINT stk_mv_pkey PRIMARY KEY (mv_id);


--
-- Name: stk_trf_hdr stk_trf_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_trf_hdr
    ADD CONSTRAINT stk_trf_hdr_pkey PRIMARY KEY (trf_id);


--
-- Name: stk_trf_ln stk_trf_ln_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_trf_ln
    ADD CONSTRAINT stk_trf_ln_pkey PRIMARY KEY (trf_id, ln_no);


--
-- Name: supp_inv supp_inv_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.supp_inv
    ADD CONSTRAINT supp_inv_pkey PRIMARY KEY (sinv_id);


--
-- Name: supp_mst supp_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.supp_mst
    ADD CONSTRAINT supp_mst_pkey PRIMARY KEY (supp_id);


--
-- Name: supp_pay supp_pay_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.supp_pay
    ADD CONSTRAINT supp_pay_pkey PRIMARY KEY (spay_id);


--
-- Name: tag_mst tag_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tag_mst
    ADD CONSTRAINT tag_mst_pkey PRIMARY KEY (tag_id);


--
-- Name: tkt_cmt tkt_cmt_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tkt_cmt
    ADD CONSTRAINT tkt_cmt_pkey PRIMARY KEY (cmt_id);


--
-- Name: tkt_hdr tkt_hdr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tkt_hdr
    ADD CONSTRAINT tkt_hdr_pkey PRIMARY KEY (tkt_id);


--
-- Name: tkt_sts_hist tkt_sts_hist_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tkt_sts_hist
    ADD CONSTRAINT tkt_sts_hist_pkey PRIMARY KEY (hist_id);


--
-- Name: trn_crs trn_crs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.trn_crs
    ADD CONSTRAINT trn_crs_pkey PRIMARY KEY (crs_id);


--
-- Name: trn_enr trn_enr_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.trn_enr
    ADD CONSTRAINT trn_enr_pkey PRIMARY KEY (emp_id, crs_id);


--
-- Name: whs_mst whs_mst_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.whs_mst
    ADD CONSTRAINT whs_mst_pkey PRIMARY KEY (whs_id);


--
-- Name: cr_note_inv_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX cr_note_inv_id_idx ON public.cr_note USING btree (inv_id);


--
-- Name: grn_hdr_po_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX grn_hdr_po_id_idx ON public.grn_hdr USING btree (po_id);


--
-- Name: grn_ln_po_id_ln_no_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX grn_ln_po_id_ln_no_idx ON public.grn_ln USING btree (po_id, ln_no);


--
-- Name: inv_hdr_cust_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX inv_hdr_cust_id_idx ON public.inv_hdr USING btree (cust_id);


--
-- Name: inv_hdr_o_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX inv_hdr_o_id_idx ON public.inv_hdr USING btree (o_id);


--
-- Name: ord_hdr_arch_cust_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ord_hdr_arch_cust_id_idx ON public.ord_hdr_arch USING btree (cust_id);


--
-- Name: ord_hdr_cust_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ord_hdr_cust_id_idx ON public.ord_hdr USING btree (cust_id);


--
-- Name: ord_hdr_o_dt_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ord_hdr_o_dt_idx ON public.ord_hdr USING btree (o_dt);


--
-- Name: ord_ln_prd_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ord_ln_prd_id_idx ON public.ord_ln USING btree (prd_id);


--
-- Name: pay_alloc_inv_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX pay_alloc_inv_id_idx ON public.pay_alloc USING btree (inv_id);


--
-- Name: po_hdr_supp_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX po_hdr_supp_id_idx ON public.po_hdr USING btree (supp_id);


--
-- Name: rtn_hdr_o_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX rtn_hdr_o_id_idx ON public.rtn_hdr USING btree (o_id);


--
-- Name: shp_hdr_o_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX shp_hdr_o_id_idx ON public.shp_hdr USING btree (o_id);


--
-- Name: stk_mv_prd_id_mv_dt_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX stk_mv_prd_id_mv_dt_idx ON public.stk_mv USING btree (prd_id, mv_dt);


--
-- Name: tkt_cmt_tkt_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX tkt_cmt_tkt_id_idx ON public.tkt_cmt USING btree (tkt_id);


--
-- Name: tkt_hdr_cust_id_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX tkt_hdr_cust_id_idx ON public.tkt_hdr USING btree (cust_id);


--
-- Name: att_log att_log_emp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.att_log
    ADD CONSTRAINT att_log_emp_id_fkey FOREIGN KEY (emp_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: bdgt bdgt_acct_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.bdgt
    ADD CONSTRAINT bdgt_acct_cd_fkey FOREIGN KEY (acct_cd) REFERENCES public.gl_acct(acct_cd);


--
-- Name: bdgt bdgt_dept_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.bdgt
    ADD CONSTRAINT bdgt_dept_id_fkey FOREIGN KEY (dept_id) REFERENCES public.dept_mst(dept_id);


--
-- Name: cat_mst cat_mst_par_cat_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cat_mst
    ADD CONSTRAINT cat_mst_par_cat_id_fkey FOREIGN KEY (par_cat_id) REFERENCES public.cat_mst(cat_id);


--
-- Name: cr_note cr_note_inv_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cr_note
    ADD CONSTRAINT cr_note_inv_id_fkey FOREIGN KEY (inv_id) REFERENCES public.inv_hdr(inv_id);


--
-- Name: csat_rsp csat_rsp_tkt_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.csat_rsp
    ADD CONSTRAINT csat_rsp_tkt_id_fkey FOREIGN KEY (tkt_id) REFERENCES public.tkt_hdr(tkt_id);


--
-- Name: cust_addr cust_addr_cust_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_addr
    ADD CONSTRAINT cust_addr_cust_id_fkey FOREIGN KEY (cust_id) REFERENCES public.cust_mst(cust_id);


--
-- Name: cust_cntct cust_cntct_cust_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_cntct
    ADD CONSTRAINT cust_cntct_cust_id_fkey FOREIGN KEY (cust_id) REFERENCES public.cust_mst(cust_id);


--
-- Name: cust_mst cust_mst_acct_mgr_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_mst
    ADD CONSTRAINT cust_mst_acct_mgr_id_fkey FOREIGN KEY (acct_mgr_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: cust_mst cust_mst_cur_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_mst
    ADD CONSTRAINT cust_mst_cur_cd_fkey FOREIGN KEY (cur_cd) REFERENCES public.cur_mst(cur_cd);


--
-- Name: cust_mst cust_mst_rgn_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_mst
    ADD CONSTRAINT cust_mst_rgn_id_fkey FOREIGN KEY (rgn_id) REFERENCES public.rgn_mst(rgn_id);


--
-- Name: cust_mst cust_mst_seg_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_mst
    ADD CONSTRAINT cust_mst_seg_cd_fkey FOREIGN KEY (seg_cd) REFERENCES public.cust_seg_lkp(seg_cd);


--
-- Name: cust_tag cust_tag_cust_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_tag
    ADD CONSTRAINT cust_tag_cust_id_fkey FOREIGN KEY (cust_id) REFERENCES public.cust_mst(cust_id);


--
-- Name: cust_tag cust_tag_tag_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cust_tag
    ADD CONSTRAINT cust_tag_tag_id_fkey FOREIGN KEY (tag_id) REFERENCES public.tag_mst(tag_id);


--
-- Name: cyc_cnt cyc_cnt_prd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cyc_cnt
    ADD CONSTRAINT cyc_cnt_prd_id_fkey FOREIGN KEY (prd_id) REFERENCES public.prd_mst(prd_id);


--
-- Name: cyc_cnt cyc_cnt_whs_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cyc_cnt
    ADD CONSTRAINT cyc_cnt_whs_id_fkey FOREIGN KEY (whs_id) REFERENCES public.whs_mst(whs_id);


--
-- Name: dept_mst dept_mst_par_dept_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.dept_mst
    ADD CONSTRAINT dept_mst_par_dept_id_fkey FOREIGN KEY (par_dept_id) REFERENCES public.dept_mst(dept_id);


--
-- Name: emp_mst emp_mst_dept_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.emp_mst
    ADD CONSTRAINT emp_mst_dept_id_fkey FOREIGN KEY (dept_id) REFERENCES public.dept_mst(dept_id);


--
-- Name: emp_mst emp_mst_grd_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.emp_mst
    ADD CONSTRAINT emp_mst_grd_cd_fkey FOREIGN KEY (grd_cd) REFERENCES public.job_grd(grd_cd);


--
-- Name: emp_mst emp_mst_mgr_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.emp_mst
    ADD CONSTRAINT emp_mst_mgr_id_fkey FOREIGN KEY (mgr_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: emp_mst emp_mst_rgn_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.emp_mst
    ADD CONSTRAINT emp_mst_rgn_id_fkey FOREIGN KEY (rgn_id) REFERENCES public.rgn_mst(rgn_id);


--
-- Name: emp_sal_hist emp_sal_hist_emp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.emp_sal_hist
    ADD CONSTRAINT emp_sal_hist_emp_id_fkey FOREIGN KEY (emp_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: emp_skl emp_skl_emp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.emp_skl
    ADD CONSTRAINT emp_skl_emp_id_fkey FOREIGN KEY (emp_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: emp_skl emp_skl_skl_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.emp_skl
    ADD CONSTRAINT emp_skl_skl_id_fkey FOREIGN KEY (skl_id) REFERENCES public.skl_mst(skl_id);


--
-- Name: exp_clm exp_clm_cur_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.exp_clm
    ADD CONSTRAINT exp_clm_cur_cd_fkey FOREIGN KEY (cur_cd) REFERENCES public.cur_mst(cur_cd);


--
-- Name: exp_clm exp_clm_emp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.exp_clm
    ADD CONSTRAINT exp_clm_emp_id_fkey FOREIGN KEY (emp_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: fx_rt fx_rt_cur_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.fx_rt
    ADD CONSTRAINT fx_rt_cur_cd_fkey FOREIGN KEY (cur_cd) REFERENCES public.cur_mst(cur_cd);


--
-- Name: gl_acct gl_acct_par_acct_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gl_acct
    ADD CONSTRAINT gl_acct_par_acct_cd_fkey FOREIGN KEY (par_acct_cd) REFERENCES public.gl_acct(acct_cd);


--
-- Name: gl_jrnl_ln gl_jrnl_ln_acct_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gl_jrnl_ln
    ADD CONSTRAINT gl_jrnl_ln_acct_cd_fkey FOREIGN KEY (acct_cd) REFERENCES public.gl_acct(acct_cd);


--
-- Name: gl_jrnl_ln gl_jrnl_ln_dept_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gl_jrnl_ln
    ADD CONSTRAINT gl_jrnl_ln_dept_id_fkey FOREIGN KEY (dept_id) REFERENCES public.dept_mst(dept_id);


--
-- Name: gl_jrnl_ln gl_jrnl_ln_jrnl_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gl_jrnl_ln
    ADD CONSTRAINT gl_jrnl_ln_jrnl_id_fkey FOREIGN KEY (jrnl_id) REFERENCES public.gl_jrnl_hdr(jrnl_id);


--
-- Name: grn_hdr grn_hdr_po_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.grn_hdr
    ADD CONSTRAINT grn_hdr_po_id_fkey FOREIGN KEY (po_id) REFERENCES public.po_hdr(po_id);


--
-- Name: grn_ln grn_ln_grn_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.grn_ln
    ADD CONSTRAINT grn_ln_grn_id_fkey FOREIGN KEY (grn_id) REFERENCES public.grn_hdr(grn_id);


--
-- Name: grn_ln grn_ln_po_id_ln_no_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.grn_ln
    ADD CONSTRAINT grn_ln_po_id_ln_no_fkey FOREIGN KEY (po_id, ln_no) REFERENCES public.po_ln(po_id, ln_no);


--
-- Name: inv_hdr inv_hdr_cur_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.inv_hdr
    ADD CONSTRAINT inv_hdr_cur_cd_fkey FOREIGN KEY (cur_cd) REFERENCES public.cur_mst(cur_cd);


--
-- Name: inv_hdr inv_hdr_cust_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.inv_hdr
    ADD CONSTRAINT inv_hdr_cust_id_fkey FOREIGN KEY (cust_id) REFERENCES public.cust_mst(cust_id);


--
-- Name: inv_hdr inv_hdr_o_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.inv_hdr
    ADD CONSTRAINT inv_hdr_o_id_fkey FOREIGN KEY (o_id) REFERENCES public.ord_hdr(o_id);


--
-- Name: lv_req lv_req_emp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lv_req
    ADD CONSTRAINT lv_req_emp_id_fkey FOREIGN KEY (emp_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: ord_hdr ord_hdr_chnl_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_hdr
    ADD CONSTRAINT ord_hdr_chnl_cd_fkey FOREIGN KEY (chnl_cd) REFERENCES public.chnl_lkp(chnl_cd);


--
-- Name: ord_hdr ord_hdr_cur_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_hdr
    ADD CONSTRAINT ord_hdr_cur_cd_fkey FOREIGN KEY (cur_cd) REFERENCES public.cur_mst(cur_cd);


--
-- Name: ord_hdr ord_hdr_cust_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_hdr
    ADD CONSTRAINT ord_hdr_cust_id_fkey FOREIGN KEY (cust_id) REFERENCES public.cust_mst(cust_id);


--
-- Name: ord_hdr ord_hdr_sls_rep_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_hdr
    ADD CONSTRAINT ord_hdr_sls_rep_id_fkey FOREIGN KEY (sls_rep_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: ord_ln ord_ln_o_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_ln
    ADD CONSTRAINT ord_ln_o_id_fkey FOREIGN KEY (o_id) REFERENCES public.ord_hdr(o_id);


--
-- Name: ord_ln ord_ln_prd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_ln
    ADD CONSTRAINT ord_ln_prd_id_fkey FOREIGN KEY (prd_id) REFERENCES public.prd_mst(prd_id);


--
-- Name: ord_promo ord_promo_o_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_promo
    ADD CONSTRAINT ord_promo_o_id_fkey FOREIGN KEY (o_id) REFERENCES public.ord_hdr(o_id);


--
-- Name: ord_promo ord_promo_promo_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_promo
    ADD CONSTRAINT ord_promo_promo_id_fkey FOREIGN KEY (promo_id) REFERENCES public.promo_mst(promo_id);


--
-- Name: ord_sts_hist ord_sts_hist_o_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ord_sts_hist
    ADD CONSTRAINT ord_sts_hist_o_id_fkey FOREIGN KEY (o_id) REFERENCES public.ord_hdr(o_id);


--
-- Name: pay_alloc pay_alloc_inv_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pay_alloc
    ADD CONSTRAINT pay_alloc_inv_id_fkey FOREIGN KEY (inv_id) REFERENCES public.inv_hdr(inv_id);


--
-- Name: pay_alloc pay_alloc_rcpt_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pay_alloc
    ADD CONSTRAINT pay_alloc_rcpt_id_fkey FOREIGN KEY (rcpt_id) REFERENCES public.pay_rcpt(rcpt_id);


--
-- Name: pay_rcpt pay_rcpt_cur_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pay_rcpt
    ADD CONSTRAINT pay_rcpt_cur_cd_fkey FOREIGN KEY (cur_cd) REFERENCES public.cur_mst(cur_cd);


--
-- Name: pay_rcpt pay_rcpt_cust_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pay_rcpt
    ADD CONSTRAINT pay_rcpt_cust_id_fkey FOREIGN KEY (cust_id) REFERENCES public.cust_mst(cust_id);


--
-- Name: perf_rvw perf_rvw_emp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.perf_rvw
    ADD CONSTRAINT perf_rvw_emp_id_fkey FOREIGN KEY (emp_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: perf_rvw perf_rvw_rvwr_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.perf_rvw
    ADD CONSTRAINT perf_rvw_rvwr_id_fkey FOREIGN KEY (rvwr_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: po_hdr po_hdr_buyer_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.po_hdr
    ADD CONSTRAINT po_hdr_buyer_id_fkey FOREIGN KEY (buyer_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: po_hdr po_hdr_cur_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.po_hdr
    ADD CONSTRAINT po_hdr_cur_cd_fkey FOREIGN KEY (cur_cd) REFERENCES public.cur_mst(cur_cd);


--
-- Name: po_hdr po_hdr_supp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.po_hdr
    ADD CONSTRAINT po_hdr_supp_id_fkey FOREIGN KEY (supp_id) REFERENCES public.supp_mst(supp_id);


--
-- Name: po_hdr po_hdr_whs_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.po_hdr
    ADD CONSTRAINT po_hdr_whs_id_fkey FOREIGN KEY (whs_id) REFERENCES public.whs_mst(whs_id);


--
-- Name: po_ln po_ln_po_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.po_ln
    ADD CONSTRAINT po_ln_po_id_fkey FOREIGN KEY (po_id) REFERENCES public.po_hdr(po_id);


--
-- Name: po_ln po_ln_prd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.po_ln
    ADD CONSTRAINT po_ln_prd_id_fkey FOREIGN KEY (prd_id) REFERENCES public.prd_mst(prd_id);


--
-- Name: prd_mst prd_mst_brnd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prd_mst
    ADD CONSTRAINT prd_mst_brnd_id_fkey FOREIGN KEY (brnd_id) REFERENCES public.brnd_mst(brnd_id);


--
-- Name: prd_mst prd_mst_cat_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prd_mst
    ADD CONSTRAINT prd_mst_cat_id_fkey FOREIGN KEY (cat_id) REFERENCES public.cat_mst(cat_id);


--
-- Name: prd_prc_hist prd_prc_hist_prd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prd_prc_hist
    ADD CONSTRAINT prd_prc_hist_prd_id_fkey FOREIGN KEY (prd_id) REFERENCES public.prd_mst(prd_id);


--
-- Name: prd_supp prd_supp_prd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prd_supp
    ADD CONSTRAINT prd_supp_prd_id_fkey FOREIGN KEY (prd_id) REFERENCES public.prd_mst(prd_id);


--
-- Name: prd_supp prd_supp_supp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prd_supp
    ADD CONSTRAINT prd_supp_supp_id_fkey FOREIGN KEY (supp_id) REFERENCES public.supp_mst(supp_id);


--
-- Name: qte_hdr qte_hdr_cust_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.qte_hdr
    ADD CONSTRAINT qte_hdr_cust_id_fkey FOREIGN KEY (cust_id) REFERENCES public.cust_mst(cust_id);


--
-- Name: qte_hdr qte_hdr_o_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.qte_hdr
    ADD CONSTRAINT qte_hdr_o_id_fkey FOREIGN KEY (o_id) REFERENCES public.ord_hdr(o_id);


--
-- Name: qte_ln qte_ln_prd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.qte_ln
    ADD CONSTRAINT qte_ln_prd_id_fkey FOREIGN KEY (prd_id) REFERENCES public.prd_mst(prd_id);


--
-- Name: qte_ln qte_ln_qte_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.qte_ln
    ADD CONSTRAINT qte_ln_qte_id_fkey FOREIGN KEY (qte_id) REFERENCES public.qte_hdr(qte_id);


--
-- Name: rgn_mst rgn_mst_cntry_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.rgn_mst
    ADD CONSTRAINT rgn_mst_cntry_cd_fkey FOREIGN KEY (cntry_cd) REFERENCES public.cntry_mst(cntry_cd);


--
-- Name: rtn_hdr rtn_hdr_o_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.rtn_hdr
    ADD CONSTRAINT rtn_hdr_o_id_fkey FOREIGN KEY (o_id) REFERENCES public.ord_hdr(o_id);


--
-- Name: rtn_ln rtn_ln_rtn_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.rtn_ln
    ADD CONSTRAINT rtn_ln_rtn_id_fkey FOREIGN KEY (rtn_id) REFERENCES public.rtn_hdr(rtn_id);


--
-- Name: shp_hdr shp_hdr_carr_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.shp_hdr
    ADD CONSTRAINT shp_hdr_carr_id_fkey FOREIGN KEY (carr_id) REFERENCES public.carr_mst(carr_id);


--
-- Name: shp_hdr shp_hdr_o_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.shp_hdr
    ADD CONSTRAINT shp_hdr_o_id_fkey FOREIGN KEY (o_id) REFERENCES public.ord_hdr(o_id);


--
-- Name: shp_hdr shp_hdr_whs_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.shp_hdr
    ADD CONSTRAINT shp_hdr_whs_id_fkey FOREIGN KEY (whs_id) REFERENCES public.whs_mst(whs_id);


--
-- Name: shp_ln shp_ln_o_id_ln_no_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.shp_ln
    ADD CONSTRAINT shp_ln_o_id_ln_no_fkey FOREIGN KEY (o_id, ln_no) REFERENCES public.ord_ln(o_id, ln_no);


--
-- Name: shp_ln shp_ln_shp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.shp_ln
    ADD CONSTRAINT shp_ln_shp_id_fkey FOREIGN KEY (shp_id) REFERENCES public.shp_hdr(shp_id);


--
-- Name: stk_bal stk_bal_prd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_bal
    ADD CONSTRAINT stk_bal_prd_id_fkey FOREIGN KEY (prd_id) REFERENCES public.prd_mst(prd_id);


--
-- Name: stk_bal stk_bal_whs_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_bal
    ADD CONSTRAINT stk_bal_whs_id_fkey FOREIGN KEY (whs_id) REFERENCES public.whs_mst(whs_id);


--
-- Name: stk_mv stk_mv_prd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_mv
    ADD CONSTRAINT stk_mv_prd_id_fkey FOREIGN KEY (prd_id) REFERENCES public.prd_mst(prd_id);


--
-- Name: stk_mv stk_mv_whs_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_mv
    ADD CONSTRAINT stk_mv_whs_id_fkey FOREIGN KEY (whs_id) REFERENCES public.whs_mst(whs_id);


--
-- Name: stk_trf_hdr stk_trf_hdr_frm_whs_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_trf_hdr
    ADD CONSTRAINT stk_trf_hdr_frm_whs_fkey FOREIGN KEY (frm_whs) REFERENCES public.whs_mst(whs_id);


--
-- Name: stk_trf_hdr stk_trf_hdr_to_whs_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_trf_hdr
    ADD CONSTRAINT stk_trf_hdr_to_whs_fkey FOREIGN KEY (to_whs) REFERENCES public.whs_mst(whs_id);


--
-- Name: stk_trf_ln stk_trf_ln_prd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_trf_ln
    ADD CONSTRAINT stk_trf_ln_prd_id_fkey FOREIGN KEY (prd_id) REFERENCES public.prd_mst(prd_id);


--
-- Name: stk_trf_ln stk_trf_ln_trf_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.stk_trf_ln
    ADD CONSTRAINT stk_trf_ln_trf_id_fkey FOREIGN KEY (trf_id) REFERENCES public.stk_trf_hdr(trf_id);


--
-- Name: supp_inv supp_inv_po_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.supp_inv
    ADD CONSTRAINT supp_inv_po_id_fkey FOREIGN KEY (po_id) REFERENCES public.po_hdr(po_id);


--
-- Name: supp_inv supp_inv_supp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.supp_inv
    ADD CONSTRAINT supp_inv_supp_id_fkey FOREIGN KEY (supp_id) REFERENCES public.supp_mst(supp_id);


--
-- Name: supp_mst supp_mst_cntry_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.supp_mst
    ADD CONSTRAINT supp_mst_cntry_cd_fkey FOREIGN KEY (cntry_cd) REFERENCES public.cntry_mst(cntry_cd);


--
-- Name: supp_mst supp_mst_cur_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.supp_mst
    ADD CONSTRAINT supp_mst_cur_cd_fkey FOREIGN KEY (cur_cd) REFERENCES public.cur_mst(cur_cd);


--
-- Name: supp_pay supp_pay_sinv_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.supp_pay
    ADD CONSTRAINT supp_pay_sinv_id_fkey FOREIGN KEY (sinv_id) REFERENCES public.supp_inv(sinv_id);


--
-- Name: tkt_cmt tkt_cmt_emp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tkt_cmt
    ADD CONSTRAINT tkt_cmt_emp_id_fkey FOREIGN KEY (emp_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: tkt_cmt tkt_cmt_tkt_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tkt_cmt
    ADD CONSTRAINT tkt_cmt_tkt_id_fkey FOREIGN KEY (tkt_id) REFERENCES public.tkt_hdr(tkt_id);


--
-- Name: tkt_hdr tkt_hdr_asgn_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tkt_hdr
    ADD CONSTRAINT tkt_hdr_asgn_id_fkey FOREIGN KEY (asgn_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: tkt_hdr tkt_hdr_cust_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tkt_hdr
    ADD CONSTRAINT tkt_hdr_cust_id_fkey FOREIGN KEY (cust_id) REFERENCES public.cust_mst(cust_id);


--
-- Name: tkt_hdr tkt_hdr_prd_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tkt_hdr
    ADD CONSTRAINT tkt_hdr_prd_id_fkey FOREIGN KEY (prd_id) REFERENCES public.prd_mst(prd_id);


--
-- Name: tkt_hdr tkt_hdr_prty_cd_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tkt_hdr
    ADD CONSTRAINT tkt_hdr_prty_cd_fkey FOREIGN KEY (prty_cd) REFERENCES public.sla_pol(prty_cd);


--
-- Name: tkt_sts_hist tkt_sts_hist_tkt_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tkt_sts_hist
    ADD CONSTRAINT tkt_sts_hist_tkt_id_fkey FOREIGN KEY (tkt_id) REFERENCES public.tkt_hdr(tkt_id);


--
-- Name: trn_enr trn_enr_crs_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.trn_enr
    ADD CONSTRAINT trn_enr_crs_id_fkey FOREIGN KEY (crs_id) REFERENCES public.trn_crs(crs_id);


--
-- Name: trn_enr trn_enr_emp_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.trn_enr
    ADD CONSTRAINT trn_enr_emp_id_fkey FOREIGN KEY (emp_id) REFERENCES public.emp_mst(emp_id);


--
-- Name: whs_mst whs_mst_rgn_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.whs_mst
    ADD CONSTRAINT whs_mst_rgn_id_fkey FOREIGN KEY (rgn_id) REFERENCES public.rgn_mst(rgn_id);


--
-- PostgreSQL database dump complete
--

\unrestrict sample

