# Company data

We are a trading company selling goods from India to customers in India, the Gulf, the UK, the US and Germany.
The database covers sales, shipping, returns, receivables, purchasing, stock, HR, the ledger and support.

## Rules we use in reports
- Net sales of an order line = quantity x unit price, less the discount percent. It does not include tax.
- Orders that are draft or cancelled are not sales.
- Rows flagged as deleted (is_del = 'Y') are old mistakes and are ignored in every report.
- Order, invoice, receipt and purchase amounts are kept in the currency of the customer or supplier. Management
  reports are in rupees (INR). Use the exchange rate in force on the date of the document; a rate is entered for
  the 1st of each month and holds until the next one.
- Product list prices and standard costs are in rupees. A list price holds between its from and to dates; the
  current one has no to date.
- Returns are recorded separately and are not deducted from sales unless a report says so.
- Orders from before 2024 were moved to the archive tables. The live order tables start in 2024.

## Other notes
- Categories and departments are trees: each row can point to a parent.
- An employee with a leaving date has left the company.
- What a customer still owes on an invoice = invoice total with tax, less receipts allocated to it, less credit notes.
  Void invoices are not owed.
