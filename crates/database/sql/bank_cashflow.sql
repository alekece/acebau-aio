-- A period may span files or appear in more than one statement.
WITH periods AS (
    SELECT iban, currency, month::date AS period,
           least(max(end_date), (month + INTERVAL '1 month')::date - 1) AS through,
           range_agg(daterange(start_date, end_date, '[]')) AS coverage
    FROM bank_statements
    CROSS JOIN LATERAL generate_series(date_trunc('month', start_date::timestamp),
                                       end_date::timestamp, INTERVAL '1 month') AS month
    GROUP BY iban, currency, month
), by_account AS (
    SELECT periods.iban, periods.currency, period, through,
           coverage @> daterange(period, through, '[]') AS continuous,
           coalesce(last_balance.balance, statement.opening) AS balance,
           coalesce(sum(amount) FILTER (WHERE amount > 0), 0) AS incoming,
           coalesce(-sum(amount) FILTER (WHERE amount < 0), 0) AS outgoing,
           coalesce(sum(amount) FILTER (WHERE amount > 0 AND category = 'reserve_transfer'), 0) AS transfers_in,
           coalesce(-sum(amount) FILTER (WHERE amount < 0 AND category = 'reserve_transfer'), 0) AS transfers_out
    FROM periods
    JOIN LATERAL (
        SELECT start_date, opening
        FROM bank_statements s
        WHERE (s.iban, s.currency) = (periods.iban, periods.currency)
          AND through BETWEEN start_date AND end_date
        ORDER BY start_date DESC LIMIT 1
    ) statement ON true
    LEFT JOIN LATERAL (
        SELECT balance FROM bank_movements m
        WHERE (m.iban, m.currency) = (periods.iban, periods.currency)
          AND booked_on BETWEEN statement.start_date AND through
        ORDER BY booked_on DESC, position DESC LIMIT 1
    ) last_balance ON true
    LEFT JOIN bank_movements m ON (m.iban, m.currency) = (periods.iban, periods.currency)
         AND booked_on BETWEEN period AND through
    GROUP BY periods.iban, periods.currency, period, through, coverage, last_balance.balance, statement.opening
), timeline AS (
    SELECT *, lead(period) OVER (PARTITION BY iban, currency ORDER BY period) AS following
    FROM by_account
)
SELECT iban, currency, period, through, incoming, outgoing, balance,
       CASE WHEN continuous THEN incoming - outgoing END AS change
FROM by_account
UNION ALL
-- Carry forward the last known balance only. An older or incomplete statement is not proof of no change.
SELECT NULL, months.currency, months.period, min(through),
       coalesce(sum(incoming - transfers_in) FILTER (WHERE t.period = months.period), 0),
       coalesce(sum(outgoing - transfers_out) FILTER (WHERE t.period = months.period), 0),
       sum(balance),
       CASE WHEN bool_and(t.period = months.period AND continuous) THEN sum(incoming - outgoing) END
FROM (SELECT DISTINCT currency, period FROM by_account) months
JOIN timeline t ON t.currency = months.currency AND t.period <= months.period
    AND (t.following IS NULL OR t.following > months.period)
GROUP BY months.currency, months.period
ORDER BY currency, iban NULLS FIRST, period
