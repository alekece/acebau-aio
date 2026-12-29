-- $1 and $2 are the first and last selected months. $3 is the optional activity. $4 is the business start date.
WITH months AS (
    SELECT generate_series($1::date::timestamp, $2::date::timestamp, interval '1 month')::date AS period
), activity_collections AS (
    SELECT date_trunc('month', collection_date::timestamp)::date AS period,
           activity, sum(net) AS turnover, sum(vat) AS vat, count(*) AS receipts
    FROM receipts WHERE ($3::text IS NULL OR activity = $3)
      AND collection_date >= $1 AND collection_date < $2::date + interval '1 month'
    GROUP BY 1, activity
), collections AS (
    SELECT period, sum(turnover) AS turnover, sum(vat) AS vat, sum(receipts) AS receipts
    FROM activity_collections GROUP BY period
), expenses AS (
    SELECT date_trunc('month', payment_date::timestamp)::date AS period,
           activity, gross * professional_share -
               CASE WHEN purchase_outside_vat(payment_date, issue_date) THEN 0 ELSE retained_vat END AS cost
    FROM purchases
    WHERE payment_date >= $1 AND payment_date < $2::date + interval '1 month'
), spending AS (
    SELECT period, sum(cost) FILTER (WHERE $3 IS NULL OR activity = $3) AS costs,
           sum(cost) FILTER (WHERE $3 IS NOT NULL AND activity IS NULL) AS shared
    FROM expenses GROUP BY period
), unpaid AS (
    SELECT date_trunc('month', issue_date::timestamp)::date AS period, activity, outstanding::numeric
    FROM invoices WHERE outstanding::numeric > 0 AND ($3 IS NULL OR activity = $3)
      AND issue_date >= $1 AND issue_date < $2::date + interval '1 month'
), balances AS (
    SELECT period, count(*) AS invoices, sum(outstanding) AS outstanding
    FROM unpaid GROUP BY period
), other_activities AS (
    SELECT period, activity FROM expenses WHERE activity IS NOT NULL
    UNION SELECT period, activity FROM unpaid
), debits AS (
    SELECT date_trunc('month', payment_date::timestamp)::date AS period,
           sum(amount) FILTER (WHERE authority = 'tva') AS vat_paid,
           sum(amount) FILTER (WHERE authority = 'urssaf') AS urssaf_paid,
           count(*) FILTER (WHERE authority = 'tva') AS vat_payments,
           count(*) FILTER (WHERE authority = 'urssaf') AS urssaf_payments
    FROM monthly_returns WHERE payment_date IS NOT NULL AND $3 IS NULL GROUP BY 1
), filed AS (
    SELECT * FROM monthly_returns WHERE authority = 'urssaf' AND filing_date IS NOT NULL
      AND period BETWEEN $1 AND $2
), supporting AS (
    SELECT r.period, e.activity, sum(e.net) AS net, a.category, f.amount
    FROM filed r JOIN receipt_entries e ON e.entry_id = ANY(r.receipt_entries)
    LEFT JOIN unnest(r.activity_categories) a ON a.activity = e.activity
    LEFT JOIN unnest(r.figures) f ON f.field = a.category::text
    GROUP BY r.period, e.activity, a.category, f.amount
), attribution AS (
    SELECT period, activity,
           CASE WHEN sum(net) OVER (PARTITION BY period, category) = amount THEN net END AS declared
    FROM supporting
), charges AS (
    SELECT r.period, c.* FROM filed r CROSS JOIN unnest(r.urssaf_charges) c
), activities AS (
    SELECT period, activity, turnover, declared, social_contributions, training, versement_liberatoire
    FROM activity_collections FULL JOIN attribution USING (period, activity)
    FULL JOIN (SELECT * FROM charges WHERE activity IS NOT NULL) c USING (period, activity)
    FULL JOIN other_activities USING (period, activity)
    WHERE $3 IS NULL OR activity = $3
), filings AS (
    SELECT r.period, r.id, c.social_contributions, c.training, c.versement_liberatoire,
           CASE WHEN $3 IS NULL THEN (
               SELECT sum(amount) FROM unnest(r.figures)
               WHERE field IN (SELECT unnest(enum_range(NULL::fiscal_category))::text)
           ) ELSE a.declared END AS declared
    FROM filed r LEFT JOIN charges c ON c.period = r.period AND c.activity IS NOT DISTINCT FROM $3
    LEFT JOIN attribution a ON a.period = r.period AND a.activity = $3
), monthly AS (
    SELECT *, date_trunc('year', period::timestamp)::date AS first_day,
           social_contributions + training + versement_liberatoire AS charges
    FROM months LEFT JOIN collections USING (period) LEFT JOIN spending USING (period)
    LEFT JOIN balances USING (period) LEFT JOIN debits USING (period) LEFT JOIN filings USING (period)
), totals AS (
    SELECT coalesce(period, first_day) AS period, first_day IS NOT NULL AS yearly,
           count(*) FILTER (WHERE id IS NOT NULL OR $4::date IS NULL
                            OR period >= date_trunc('month', $4::timestamp)) AS months,
           count(id) AS filed,
           coalesce(sum(turnover), 0) AS turnover, coalesce(sum(receipts), 0)::bigint AS receipts,
           coalesce(sum(costs), 0) AS costs, coalesce(sum(shared), 0) AS shared,
           coalesce(sum(outstanding), 0) AS outstanding,
           coalesce(sum(invoices), 0)::bigint AS invoices,
           coalesce(sum(vat_paid), 0) AS vat_paid, coalesce(sum(urssaf_paid), 0) AS urssaf_paid,
           coalesce(sum(vat_payments), 0)::bigint AS vat_payments,
           coalesce(sum(urssaf_payments), 0)::bigint AS urssaf_payments,
           coalesce(sum(vat), 0) AS vat,
           CASE WHEN count(declared) = count(id) THEN sum(declared) END AS declared,
           CASE WHEN count(social_contributions) = count(id) THEN sum(social_contributions) END AS social,
           CASE WHEN count(training) = count(id) THEN sum(training) END AS training,
           CASE WHEN count(versement_liberatoire) = count(id) THEN sum(versement_liberatoire) END AS tax,
           sum(charges) AS charges,
           count(charges) AS complete_months,
           sum(coalesce(turnover, 0) - coalesce(costs, 0) - charges) AS complete_income
    FROM monthly GROUP BY GROUPING SETS ((period), (first_day), ())
), income AS (
    SELECT *, CASE WHEN months = 0 THEN turnover - costs
                   WHEN complete_months = months THEN turnover - costs - charges END AS net_income
    FROM totals
), series AS (
    SELECT false AS yearly, * FROM activities
    UNION ALL
    SELECT true, date_trunc('year', period::timestamp)::date, activity, sum(turnover),
           sum(declared), sum(social_contributions), sum(training), sum(versement_liberatoire)
    FROM activities GROUP BY 2, activity
)
SELECT i.period, i.yearly, months, months - filed AS unfiled, i.turnover::text, receipts, outstanding::text, invoices,
       costs::text, shared::text, social::text AS social_contributions, i.training::text,
       tax::text AS versement_liberatoire, i.declared::text,
       (social / nullif(i.declared, 0))::text AS contribution_ratio,
       complete_months, complete_income::text,
       net_income::text,
       (net_income / nullif(months, 0))::text AS monthly_average,
       CASE WHEN $3 IS NULL THEN vat_paid ELSE vat END::text AS vat,
       CASE WHEN $3 IS NULL THEN urssaf_paid WHEN complete_months = months THEN charges END::text AS urssaf,
       CASE WHEN $3 IS NULL THEN vat_payments END AS vat_payments,
       CASE WHEN $3 IS NULL THEN urssaf_payments END AS urssaf_payments,
       a.activity, coalesce(a.turnover, 0)::text AS activity_turnover, a.declared::text AS activity_declared,
       a.social_contributions::text AS activity_social, a.training::text AS activity_training,
       a.versement_liberatoire::text AS activity_tax
FROM income i LEFT JOIN series a USING (period, yearly) ORDER BY i.period NULLS FIRST, i.yearly, a.activity
