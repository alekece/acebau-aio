CREATE FUNCTION matches_invoice(i issued_invoices, r receipts) RETURNS boolean
LANGUAGE sql IMMUTABLE AS $$
    SELECT r.customer = i.customer AND r.activity = i.activity
       AND (r.reference IS NULL OR r.reference = i.reference)
       AND (r.issue_date IS NULL OR r.issue_date = i.issue_date)
$$;

CREATE FUNCTION valid_invoice_balance(net numeric, vat numeric) RETURNS boolean
LANGUAGE sql IMMUTABLE AS $$
    SELECT net >= 0 AND vat >= 0
$$;

CREATE OR REPLACE VIEW invoices AS
SELECT i.*, payments.receipt_ids, credits.credit_notes, balance.gross::text AS outstanding,
       balance.gross > 0 AND i.due_date < current_date AS overdue,
       payments.matches AND valid_invoice_balance(balance.net, balance.vat) AS valid,
       ARRAY(SELECT file_id FROM financial_documents WHERE purpose = 'sales_invoice' AND record_id = i.id
        ORDER BY file_id DESC) AS original_ids,
       balance.net AS remaining_net, balance.vat AS remaining_vat
FROM issued_invoices i
CROSS JOIN LATERAL (
    SELECT coalesce(array_agg(ROW(reference, issue_date, net, vat, gross)::credit_note ORDER BY issue_date, reference), '{}') AS credit_notes,
           coalesce(sum(net), 0) AS net, coalesce(sum(vat), 0) AS vat, coalesce(sum(gross), 0) AS gross
    FROM credit_notes WHERE invoice_id = i.id
) credits
CROSS JOIN LATERAL (
    SELECT coalesce(array_agg(r.id ORDER BY r.collection_date, r.id), '{}') AS receipt_ids,
           coalesce(bool_and(matches_invoice(i, r)), true) AS matches,
           coalesce(sum(net), 0) AS net, coalesce(sum(vat), 0) AS vat, coalesce(sum(gross), 0) AS gross
    FROM invoice_payments p JOIN receipts r ON r.id = p.receipt_id WHERE p.invoice_id = i.id
) payments
CROSS JOIN LATERAL (
    SELECT i.net - credits.net - payments.net AS net, i.vat - credits.vat - payments.vat AS vat,
           i.gross - credits.gross - payments.gross AS gross
) balance;

CREATE VIEW eligible_invoice_receipts AS
SELECT i.id AS invoice_id, r.*
FROM invoices i JOIN issued_invoices issued ON issued.id = i.id
JOIN receipts r ON matches_invoice(issued, r)
WHERE i.valid AND valid_invoice_balance(i.remaining_net - r.net, i.remaining_vat - r.vat)
  AND NOT EXISTS (SELECT FROM invoice_payments WHERE receipt_id = r.id);
