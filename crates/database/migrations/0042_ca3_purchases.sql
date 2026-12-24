-- An unknown allocation (including legacy returns) differs from no deduction.
ALTER TABLE monthly_returns ADD COLUMN deduction_entries bigint[]
    CHECK (deduction_entries IS NULL OR
           (authority = 'tva' AND filing_date IS NOT NULL AND deduction_entries <@ purchase_entries));

-- A correction changes the entry, never the identity of the purchase already claimed.
CREATE VIEW claimed_purchases AS
SELECT p.id, r.period, r.deduction_entries IS NOT NULL AS confirmed
FROM monthly_returns r
CROSS JOIN LATERAL unnest(coalesce(r.deduction_entries, r.purchase_entries)) entry
JOIN purchase_entries p ON p.entry_id = entry
WHERE r.authority = 'tva';

CREATE VIEW ca3_purchases AS
SELECT p.*, p.evidence_ids[1] AS evidence_id,
       CASE WHEN p.original_month < p.deduction_month THEN original.filing_date END AS original_filing_date,
       prior.period AS claimed_in, prior.confirmed
FROM purchases p
LEFT JOIN monthly_returns original ON original.period = p.original_month AND original.authority = 'tva'
LEFT JOIN LATERAL (
    SELECT period, confirmed FROM claimed_purchases
    WHERE id = p.id AND period <> p.deduction_month
    UNION ALL
    -- A manual deduction can include a purchase absent from the filed register,
    -- in its original box or as an omission on a later return.
    SELECT r.period, false FROM monthly_returns r
    CROSS JOIN LATERAL unnest(r.figures) f
    WHERE r.authority = 'tva' AND r.deduction_entries IS NULL
      AND r.period >= p.original_month AND r.period <> p.deduction_month
      AND f.amount > 0 AND f.field = CASE WHEN r.period = p.original_month THEN p.vat_box::text ELSE '21' END
    ORDER BY confirmed DESC, period LIMIT 1
) prior ON true
WHERE p.vat_status <> 'excluded';

CREATE OR REPLACE VIEW declaration_entries AS
SELECT r.id,
    CASE WHEN r.authority = 'urssaf' THEN
        ARRAY(SELECT entry_id FROM receipts WHERE date_trunc('month', collection_date::timestamp) = r.period ORDER BY id)
    ELSE
        ARRAY(SELECT entry_id FROM sale_tax_points
              WHERE entry_id IS NOT NULL AND NOT vat_exempt AND (sale_date < vat_start) IS NOT TRUE
                AND r.period IN (date_trunc('month', tax_date::timestamp), date_trunc('month', vat_date::timestamp))
              ORDER BY receipt_id)
    END AS receipt_entries,
    ARRAY(SELECT entry_id FROM ca3_purchases
          WHERE r.authority = 'tva' AND deduction_month = r.period AND claimed_in IS NULL
          ORDER BY id) AS purchase_entries
FROM monthly_returns r;

CREATE TYPE ca3_purchase_line AS (
    purchase_id bigint,
    entry_id bigint,
    evidence_id bigint,
    payment_date date,
    original_month date,
    original_filing_date date,
    vat_box vat_box,
    catch_up_reason text,
    vat text,
    professional_share text,
    retained_vat text
);

CREATE TYPE ca3_purchase_activity AS (
    activity text,
    vat text,
    lines ca3_purchase_line[]
);

CREATE TYPE ca3_purchase_field AS (
    field text,
    amount text,
    activities ca3_purchase_activity[]
);

-- Submitted figures can differ from the proposal. Only matching fields identify
-- which of the supporting purchases were actually deducted.
CREATE FUNCTION ca3_deducted_entries(proposed ca3_purchase_field[], filed declared_figure[])
RETURNS bigint[] LANGUAGE sql IMMUTABLE STRICT AS $$
    SELECT CASE WHEN NOT EXISTS (
        SELECT FROM unnest(proposed) p
        FULL JOIN unnest(filed) f USING (field)
        WHERE field IN ('19', '20', '21') AND coalesce(p.amount::numeric, 0) <> coalesce(f.amount, 0)
    ) THEN ARRAY(
        SELECT line.entry_id FROM unnest(proposed) p
        CROSS JOIN LATERAL unnest(p.activities) activity
        CROSS JOIN LATERAL unnest(activity.lines) line
    ) END
$$;
