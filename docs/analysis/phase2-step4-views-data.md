# Step 4: sample views data

## Files read
- `samples/bigshop/`: `description.md`, `dictionary.csv`, `er.mmd`, `postgres.sql`
- `samples/shop/`: `description.md`, `dictionary.csv`, `er.mmd`, `postgres.sql`
- `docs/PLAN.md`: the "Views data" block and the V5 and V6 rows only
- `crates/dbsc-knowledge/src/prompts.rs`
- `.env`: the `DEMO_RO_PASSWORD` line only, by the try script (value never printed)

No question files, scoring files or other analysis documents were opened.

## Views and tries

Each view was run once as `dbsc_ro` inside `SELECT * FROM (...) v LIMIT 1` with a 30 s timeout.
All passed with the listed columns in the listed order.

| View | Serves | Tables | Try |
|---|---|---|---|
| `v_sales_lines` | sales; net sales, draft/cancelled, deleted, rupee rules | ord_hdr, ord_ln, cust_mst, cust_seg_lkp, rgn_mst, cntry_mst, chnl_lkp, prd_mst, cat_mst, brnd_mst, emp_mst, fx_rt | 22 columns |
| `v_archived_sales_lines` | archive rule | ord_hdr_arch, ord_ln_arch, cust_mst, cust_seg_lkp, rgn_mst, cntry_mst, prd_mst, cat_mst, brnd_mst, emp_mst, fx_rt | 17 columns |
| `v_shipments` | shipping | shp_hdr, ord_hdr, cust_mst, rgn_mst, whs_mst, carr_mst | 14 columns |
| `v_return_lines` | returns; kept apart from sales | rtn_ln, rtn_hdr, ord_hdr, ord_ln, cust_mst, prd_mst, cat_mst, lkp_cd, fx_rt | 14 columns |
| `v_invoice_balances` | receivables; what a customer owes | inv_hdr, ord_hdr, cust_mst, cust_seg_lkp, rgn_mst, pay_alloc, cr_note, fx_rt | 15 columns |
| `v_purchase_lines` | purchasing; rupee rule | po_hdr, po_ln, supp_mst, cntry_mst, whs_mst, prd_mst, grn_ln, fx_rt | 16 columns (tried again after removing a computed date column) |
| `v_stock_levels` | stock | stk_bal, whs_mst, prd_mst, cat_mst | 12 columns |
| `v_employees` | HR; leaving date, department tree | emp_mst, dept_mst, job_grd, rgn_mst, emp_sal_hist | 11 columns |
| `v_ledger_lines` | ledger | gl_jrnl_ln, gl_jrnl_hdr, gl_acct, dept_mst | 11 columns |
| `v_support_tickets` | support | tkt_hdr, cust_mst, sla_pol, prd_mst, emp_mst, csat_rsp | 14 columns |
| `v_product_prices` | list price periods and standard cost | prd_mst, prd_prc_hist, cat_mst, brnd_mst | 12 columns |
| `shop` `v_sales_lines` | retail orders; sales value, cancelled/returned | ord_hdr, ord_ln, cust_mst, prd_mst | 15 columns |

## Not expressed, or assumed
- Live and archived orders are two views, not one: joining them needs `UNION ALL`, which is a second `SELECT`.
- `v_invoice_balances` and `v_purchase_lines` sum receipts, credit notes and goods received in a sub-select
  inside `FROM`, so that rows are not counted twice. It is one statement, but whether the app's guard accepts it
  is UNVERIFIED.
- Category tree: only the category and its direct parent are shown. A full tree walk needs `WITH`.
- `shop`: "last month" can mean order date or ship date. This is a question to ask, not something SQL can apply.
  Both dates are kept and the note says so.
- Assumed, and written in the notes: ledger amounts are rupees; account types I, E, A are income, expense,
  asset; a return refund is in the order currency; stock is low when available is under the reorder level.

## Still to check
The app check (`./model-test.command --check-references`: guard and one-row run) is a separate task. It was not run.
