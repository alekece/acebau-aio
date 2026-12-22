CREATE TABLE invoice_payments (
    invoice_id bigint NOT NULL REFERENCES issued_invoices,
    receipt_id bigint PRIMARY KEY REFERENCES receipt_entries(initial_id),
    payment_key text UNIQUE CHECK (payment_key ~ '[^[:space:]]')
);

CREATE INDEX invoice_payments_invoice ON invoice_payments (invoice_id);

CREATE VIEW invoices AS
SELECT i.*, payments.receipt_ids, credits.credit_notes, balance.gross::text AS outstanding,
       balance.gross > 0 AND i.due_date < current_date AS overdue,
       payments.matches AND balance.net >= 0 AND balance.vat >= 0 AS valid,
       ARRAY(SELECT file_id FROM financial_documents WHERE purpose = 'sales_invoice' AND record_id = i.id
        ORDER BY file_id DESC) AS original_ids
FROM issued_invoices i
CROSS JOIN LATERAL (
    SELECT coalesce(array_agg(ROW(reference, issue_date, net, vat, gross)::credit_note ORDER BY issue_date, reference), '{}') AS credit_notes,
           coalesce(sum(net), 0) AS net, coalesce(sum(vat), 0) AS vat, coalesce(sum(gross), 0) AS gross
    FROM credit_notes WHERE invoice_id = i.id
) credits
CROSS JOIN LATERAL (
    SELECT coalesce(array_agg(r.id ORDER BY r.collection_date, r.id), '{}') AS receipt_ids,
           coalesce(bool_and(r.customer = i.customer AND r.activity = i.activity
               AND (r.reference IS NULL OR r.reference = i.reference)
               AND (r.issue_date IS NULL OR r.issue_date = i.issue_date)), true) AS matches,
           coalesce(sum(net), 0) AS net, coalesce(sum(vat), 0) AS vat, coalesce(sum(gross), 0) AS gross
    FROM invoice_payments p JOIN receipts r ON r.id = p.receipt_id WHERE p.invoice_id = i.id
) payments
CROSS JOIN LATERAL (
    SELECT i.net - credits.net - payments.net AS net, i.vat - credits.vat - payments.vat AS vat,
           i.gross - credits.gross - payments.gross AS gross
) balance;
