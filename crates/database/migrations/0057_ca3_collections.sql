-- A balance without a receipt on an older return covered the whole remaining invoice.
-- Compare the filed amount with the proposal before treating that allocation as certain.
CREATE VIEW ca3_filed_sales AS
SELECT r.period, line.source, line.receipt_id, line.tax_date,
       box.field, (i.facts).supply, i.receipt_entries,
       line.receipt_id IS NULL AND submitted.amount IS NOT DISTINCT FROM box.amount::numeric
         AND NOT EXISTS (SELECT FROM unnest(r.figures) a WHERE box.field = '08' AND a.field = 'A1'
                         AND a.amount <> box.amount::numeric) AS settled_balance
FROM monthly_returns r
CROSS JOIN LATERAL unnest((r.ca3).sales) box
CROSS JOIN LATERAL unnest(box.activities) activity
CROSS JOIN LATERAL unnest(activity.lines) line
LEFT JOIN LATERAL unnest((r.ca3).sale_inputs) i ON i.source = line.source
LEFT JOIN LATERAL unnest(r.figures) submitted ON submitted.field = box.field
WHERE box.field IN ('08', 'E2', 'F2')
UNION ALL
-- Manual figures can cover an unresolved input absent from the proposed boxes.
SELECT r.period, i.source, e.id, NULL, NULL, NULL, i.receipt_entries, false
FROM monthly_returns r
CROSS JOIN LATERAL unnest((r.ca3).sale_inputs) i
LEFT JOIN receipt_entries e ON e.entry_id = ANY(i.receipt_entries)
WHERE i.issue IS DISTINCT FROM NULL AND EXISTS (
    SELECT FROM unnest(r.figures) f
    LEFT JOIN LATERAL unnest((r.ca3).sales) b ON b.field = f.field
    WHERE f.field IN ('A1','08','E2','F2') AND f.amount > coalesce(b.amount::numeric, 0)
);

-- The cash estimate uses the customer's payment, before settlement fees. A moved
-- receipt or an uncertain allocation needs review instead of a second charge.
CREATE VIEW ca3_collections AS
SELECT s.*, prior.settled_balance IS FALSE OR EXISTS (
    SELECT FROM monthly_returns old
    WHERE old.authority = 'tva' AND old.filing_date IS NOT NULL AND old.ca3 IS NULL
      AND date_trunc('month', s.collection_date::timestamp) <> old.period
      AND (EXISTS (SELECT FROM receipt_entries e WHERE e.entry_id = ANY(old.receipt_entries) AND e.id = s.receipt_id)
           OR (old.period IN (date_trunc('month', s.tax_date::timestamp), date_trunc('month', s.issued::timestamp),
                              date_trunc('month', s.sale_date::timestamp))
               AND EXISTS (SELECT FROM unnest(old.figures) WHERE field IN ('08','A1','E2','F2') AND amount > 0)))
) AS prior_filing
FROM sale_tax_points s
LEFT JOIN LATERAL (
    SELECT bool_or(f.settled_balance AND s.collection_date >= f.tax_date) AS settled_balance
    FROM ca3_filed_sales f
    WHERE f.period <> date_trunc('month', s.collection_date::timestamp)
      AND (f.receipt_id = s.receipt_id OR (f.source).receipt_id = s.receipt_id
           OR (f.source = s.id AND (f.receipt_id IS NULL OR EXISTS (
               SELECT FROM invoice_payments p
               WHERE p.receipt_id = f.receipt_id AND p.cancelled_on IS NOT NULL
           ))))
      -- Only recorded advances that reduced the filed balance may be counted separately.
      -- F2 and pre-2023 goods included the full sale regardless of earlier receipts.
      AND NOT EXISTS (
          SELECT FROM receipt_entries e
          WHERE f.receipt_id IS NULL AND f.field IN ('08','E2')
            AND (f.supply = 'services' OR e.collection_date >= date '2023-01-01')
            AND e.entry_id = ANY(f.receipt_entries)
            AND e.id = s.receipt_id AND e.collection_date < f.tax_date
            AND e.collection_date = s.collection_date AND e.net = s.net AND e.vat = s.collected_vat
      )
) prior ON true
WHERE s.receipt_id IS NOT NULL AND prior.settled_balance IS NOT TRUE
  AND NOT s.vat_exempt AND (s.sale_date < s.vat_start) IS NOT TRUE;

CREATE OR REPLACE VIEW ca3_events AS
SELECT id, activity, zero_vat_reason, receipt_id, collection_date AS tax_date, net, collected_vat AS vat
FROM ca3_collections;

CREATE OR REPLACE VIEW declaration_entries AS
SELECT r.id,
    CASE WHEN r.authority = 'urssaf' THEN
        ARRAY(SELECT entry_id FROM receipts WHERE date_trunc('month', collection_date::timestamp) = r.period ORDER BY id)
    ELSE
        ARRAY(SELECT entry_id FROM ca3_collections
              WHERE date_trunc('month', collection_date::timestamp) = r.period ORDER BY receipt_id)
    END AS receipt_entries,
    ARRAY(SELECT entry_id FROM ca3_purchases
          WHERE r.authority = 'tva' AND deduction_month = r.period AND claimed_in IS NULL
          ORDER BY id) AS purchase_entries
FROM monthly_returns r;
