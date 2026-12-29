-- Count a sales channel once per invoice, even if there are several collections.
CREATE VIEW finance_term_uses AS
SELECT e.id AS entry_id, r.kind, r.id, r.label, e.builtin::text AS field
FROM referential_entries e
JOIN (
    SELECT 'sales_channel'::builtin_referential AS builtin, sales_channel AS name,
           'invoice' AS kind, id, concat_ws(' · ', reference, customer) AS label
    FROM issued_invoices WHERE cancelled_on IS NULL
    UNION ALL
    SELECT 'sales_channel', origin, 'receipt', id, concat_ws(' · ', reference, customer)
    FROM receipts r WHERE NOT EXISTS (SELECT FROM invoice_payments WHERE receipt_id = r.id)
    UNION ALL
    SELECT 'payment_method', payment_method, 'receipt', id, concat_ws(' · ', reference, customer) FROM receipts
    UNION ALL
    SELECT 'payment_method', payment_method, 'purchase', id, concat_ws(' · ', reference, supplier) FROM purchases
) r ON r.builtin = e.builtin AND r.name = e.name;

-- A classification change never rewrites an entry already retained by a filing.
CREATE FUNCTION relabel_finance(kind builtin_referential, previous text, replacement text) RETURNS void
LANGUAGE plpgsql AS $$
BEGIN
    IF previous = replacement OR kind IS NULL OR kind NOT IN ('sales_channel', 'payment_method') THEN
        RETURN;
    END IF;

    INSERT INTO receipt_entries (original_id, reason, collection_date, issue_date, vat_date, customer,
                                 reference, origin, nature, activity, payment_method, net, vat, gross)
    SELECT r.id, 'Vocabulary correction', r.collection_date, r.issue_date, r.vat_date, r.customer,
           r.reference, CASE WHEN kind = 'sales_channel' THEN replacement ELSE r.origin END, r.nature,
           r.activity, CASE WHEN kind = 'payment_method' THEN replacement ELSE r.payment_method END,
           r.net, r.vat, r.gross
    FROM receipts r
    LEFT JOIN invoice_payments p ON p.receipt_id = r.id
    LEFT JOIN issued_invoices i ON i.id = p.invoice_id
    WHERE (kind = 'payment_method' AND r.payment_method = previous)
       OR (kind = 'sales_channel' AND r.origin = previous
           AND (p.invoice_id IS NULL OR i.sales_channel = previous));

    IF kind = 'sales_channel' THEN
        UPDATE issued_invoices SET sales_channel = replacement WHERE cancelled_on IS NULL AND sales_channel = previous;
    ELSE
        WITH changed AS (
            UPDATE purchase_entries e SET superseded = true, previous_evidence_id = p.evidence_ids[1]
            FROM purchases p WHERE e.entry_id = p.entry_id AND p.payment_method = previous
            RETURNING e.*
        )
        INSERT INTO purchase_entries (original_id, reason, supplier, reference, issue_date, payment_date,
            activity, category, payment_method, net, vat, other_taxes, gross, professional_share,
            supporting_note, vat_status, retained_vat, vat_box, original_month, deduction_month, catch_up_reason)
        SELECT id, 'Vocabulary correction', supplier, reference, issue_date, payment_date, activity, category,
               replacement, net, vat, other_taxes, gross, professional_share, supporting_note, vat_status,
               retained_vat, vat_box, original_month, deduction_month, catch_up_reason
        FROM changed;
    END IF;
END $$;
