-- Without an explicit rate a cent-rounded amount alone cannot confirm the rate.
CREATE FUNCTION ca3_standard_rate(net numeric, vat numeric) RETURNS boolean
LANGUAGE sql IMMUTABLE STRICT AS $$
    SELECT net > 0 AND vat = net * 0.20
$$;

-- CGI art. 269, 2 a, c and d. A receipt can advance a tax point, never postpone it.
CREATE VIEW sale_tax_points AS
WITH sources AS (
    SELECT s.*, coalesce(i.issue_date, r.issue_date) AS issued,
           coalesce(i.activity, r.activity) AS activity, coalesce(i.net, r.net) AS base,
           coalesce(i.vat, r.vat) AS tax,
           CASE WHEN s.zero_vat_reason = 'intra_community_supply' THEN
               (date_trunc('month', s.sale_date::timestamp) + interval '1 month 14 days')::date
           END AS invoice_deadline,
           ARRAY(SELECT issue_date FROM credit_notes WHERE invoice_id = i.id) AS credits,
           CASE WHEN i.id IS NULL THEN ca3_standard_rate(r.net, r.vat)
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

-- Keep dated evidence even when its treatment still needs review.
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
    ARRAY(SELECT entry_id FROM purchases WHERE r.authority = 'tva' AND deduction_month = r.period
          ORDER BY id) AS purchase_entries
FROM monthly_returns r;

CREATE TYPE ca3_line AS (
    source sale_source,
    receipt_id bigint,
    tax_date date,
    net text,
    vat text
);

CREATE TYPE ca3_activity AS (
    activity text,
    net text,
    vat text,
    lines ca3_line[]
);

-- Collections and advances, then only the outstanding part at delivery or debit.
CREATE VIEW ca3_events AS
WITH points AS (
    SELECT *, receipt_id IS NOT NULL AND (balance_date IS NULL OR tax_date < balance_date) AS separate
    FROM sale_tax_points
)
SELECT id, activity, zero_vat_reason, receipt_id, tax_date, net, collected_vat AS vat
FROM points WHERE separate AND tax_date IS NOT NULL
UNION ALL
SELECT id, activity, zero_vat_reason, NULL, balance_date,
       base - coalesce(sum(net) FILTER (WHERE separate), 0),
       tax - coalesce(sum(collected_vat) FILTER (WHERE separate), 0)
FROM points WHERE balance_date IS NOT NULL
GROUP BY id, activity, zero_vat_reason, balance_date, base, tax;
