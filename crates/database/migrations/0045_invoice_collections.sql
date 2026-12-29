-- Corrections keep the original collection entries reachable from filed returns.
ALTER TABLE issued_invoices
    ALTER COLUMN due_date DROP NOT NULL,
    DROP CONSTRAINT issued_invoices_lines_check,
    ADD COLUMN sales_channel text CHECK (sales_channel ~ '[^[:space:]]'),
    ADD COLUMN cancelled_on date,
    DROP CONSTRAINT issued_invoices_source_reference_key;

CREATE UNIQUE INDEX invoice_reference ON issued_invoices (source, reference) WHERE cancelled_on IS NULL;

ALTER TABLE invoice_payments ADD COLUMN cancelled_on date;

CREATE OR REPLACE VIEW receipts AS
SELECT DISTINCT ON (id) e.* FROM receipt_entries e
WHERE NOT EXISTS (SELECT FROM invoice_payments p WHERE p.receipt_id = e.id AND p.cancelled_on IS NOT NULL)
ORDER BY id, entry_id DESC;

CREATE OR REPLACE VIEW invoices AS
SELECT i.id, i.source, i.reference, i.customer, i.activity, i.issue_date, i.due_date, i.lines, i.net, i.vat, i.gross, payments.receipt_ids, credits.credit_notes, balance.gross::text AS outstanding,
       balance.gross > 0 AND i.due_date IS NOT NULL AND i.due_date < current_date AS overdue,
       payments.matches AND valid_invoice_balance(balance.net, balance.vat) AS valid,
       ARRAY(SELECT file_id FROM financial_documents WHERE purpose = 'sales_invoice' AND record_id = i.id
        ORDER BY file_id DESC) AS original_ids,
       balance.net AS remaining_net, balance.vat AS remaining_vat, payments.receipts,
       i.sales_channel, payments.gross::text AS collected
FROM issued_invoices i
CROSS JOIN LATERAL (
    SELECT coalesce(array_agg(ROW(reference, issue_date, net, vat, gross)::credit_note ORDER BY issue_date, reference), '{}') AS credit_notes,
           coalesce(sum(net), 0) AS net, coalesce(sum(vat), 0) AS vat, coalesce(sum(gross), 0) AS gross
    FROM credit_notes WHERE invoice_id = i.id
) credits
CROSS JOIN LATERAL (
    SELECT coalesce(array_agg(r.id ORDER BY r.collection_date, r.id), '{}') AS receipt_ids,
           coalesce(array_agg(ROW(r.id, r.collection_date)::invoice_receipt ORDER BY r.collection_date, r.id), '{}') AS receipts,
           coalesce(bool_and(matches_invoice(i, r)), true) AS matches,
           coalesce(sum(net), 0) AS net, coalesce(sum(vat), 0) AS vat, coalesce(sum(gross), 0) AS gross
    FROM invoice_payments p JOIN receipts r ON r.id = p.receipt_id WHERE p.invoice_id = i.id
) payments
CROSS JOIN LATERAL (
    SELECT i.net - credits.net - payments.net AS net, i.vat - credits.vat - payments.vat AS vat,
           i.gross - credits.gross - payments.gross AS gross
) balance
WHERE i.cancelled_on IS NULL;

CREATE OR REPLACE VIEW sales AS
SELECT source.id, (CASE WHEN source.vat = 0 THEN 'zero' WHEN source.mixed THEN 'mixed'
                        ELSE 'charged' END)::sale_vat AS vat, facts.sale_date, facts.supply, facts.service_timing,
       facts.debit_date, facts.zero_vat_reason, facts.evidence, coalesce(b.vat_exempt, false) AS vat_exempt, b.vat_start
FROM (
    SELECT ROW(i.id, NULL)::sale_source AS id, i.vat,
           EXISTS (SELECT FROM unnest(i.lines) WHERE net > 0 AND vat = 0) AS mixed
    FROM issued_invoices i WHERE i.cancelled_on IS NULL
    UNION ALL
    SELECT ROW(NULL, r.id)::sale_source, r.vat, false
    FROM receipts r WHERE NOT EXISTS (SELECT FROM invoice_payments WHERE receipt_id = r.id)
) source
LEFT JOIN LATERAL (
    SELECT * FROM sale_facts WHERE ROW(invoice_id, receipt_id)::sale_source = source.id
    ORDER BY revision DESC LIMIT 1
) facts ON true
LEFT JOIN business_settings b ON true;

CREATE OR REPLACE VIEW sale_tax_points AS
WITH sources AS (
    SELECT s.*, coalesce(i.issue_date, r.issue_date) AS issued,
           coalesce(i.activity, r.activity) AS activity, coalesce(i.net, r.net) AS base,
           coalesce(i.vat, r.vat) AS tax,
           CASE WHEN s.zero_vat_reason = 'intra_community_supply' THEN
               (date_trunc('month', s.sale_date::timestamp) + interval '1 month 14 days')::date
           END AS invoice_deadline,
           ARRAY(SELECT issue_date FROM credit_notes WHERE invoice_id = i.id) AS credits,
           CASE WHEN i.id IS NULL THEN ca3_standard_rate(r.net, r.vat)
                WHEN cardinality(i.lines) = 0 THEN ca3_standard_rate(i.net, i.vat)
                ELSE NOT EXISTS (SELECT FROM unnest(i.lines) WHERE NOT ca3_standard_rate(net, vat))
           END AS standard_rate
    FROM sales s
    LEFT JOIN issued_invoices i ON i.id = (s.id).invoice_id
    LEFT JOIN receipts r ON r.id = (s.id).receipt_id
), balances AS (
    SELECT s.*,
        CASE
            WHEN zero_vat_reason = 'intra_community_supply' THEN
                CASE WHEN issued >= sale_date THEN least(issued, invoice_deadline) END
            WHEN supply = 'goods' OR zero_vat_reason = 'service_outside_france' THEN sale_date
            WHEN service_timing = 'debits' THEN debit_date
        END AS balance_date
    FROM sources s
), collections AS (
    SELECT ROW(p.invoice_id, CASE WHEN p.invoice_id IS NULL THEN r.id END)::sale_source AS source,
           r.id AS receipt_id, r.entry_id, r.collection_date, r.vat_date, r.net, r.vat
    FROM receipts r LEFT JOIN invoice_payments p ON p.receipt_id = r.id
)
SELECT b.*, c.receipt_id, c.entry_id, c.collection_date, c.vat_date, c.net, c.vat AS collected_vat,
       CASE
           WHEN zero_vat_reason = 'intra_community_supply' THEN balance_date
           WHEN supply = 'services' AND service_timing = 'collection' AND zero_vat_reason IS NULL
               THEN collection_date
           WHEN supply = 'goods' AND collection_date < date '2023-01-01' THEN balance_date
           WHEN balance_date IS NOT NULL THEN least(balance_date, collection_date)
       END AS tax_date
FROM balances b LEFT JOIN collections c ON c.source = b.id;
