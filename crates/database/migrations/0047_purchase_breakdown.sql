-- A payment may be recorded before the supplier sends an invoice.
ALTER TABLE purchase_entries
    ALTER COLUMN reference DROP NOT NULL,
    ALTER COLUMN issue_date DROP NOT NULL,
    ALTER COLUMN category DROP NOT NULL,
    ALTER COLUMN net DROP NOT NULL,
    ALTER COLUMN vat DROP NOT NULL,
    ADD CONSTRAINT purchase_breakdown CHECK (
        (net IS NOT NULL AND vat IS NOT NULL)
        OR (net IS NULL AND vat IS NULL AND vat_status = 'pending'
            AND retained_vat = 0 AND other_taxes = 0)
    );

-- Only a reconciled filing confirms the period. Corrections keep the same purchase ID.
CREATE OR REPLACE VIEW purchases AS
SELECT p.*, ARRAY(SELECT file_id FROM financial_documents
                  WHERE purpose = 'purchase_evidence' AND record_id = p.id ORDER BY file_id DESC) AS evidence_ids,
       (SELECT min(period) FROM claimed_purchases WHERE id = p.id AND confirmed) AS claimed_month
FROM purchase_entries p WHERE NOT superseded;
