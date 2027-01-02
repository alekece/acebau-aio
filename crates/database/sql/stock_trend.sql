WITH calendar AS (
    SELECT 'Europe/Paris' AS zone
), period AS (
    SELECT zone, (current_timestamp AT TIME ZONE zone)::date AS today
    FROM calendar
), movements AS (
    SELECT id, (occurred_at AT TIME ZONE zone)::date AS day, operation,
           CASE WHEN unit = $5 THEN quantity END AS quantity,
           operation IN ('withdraw', 'sale') AS withdrawal
    FROM stock_movements CROSS JOIN period
    WHERE environment_id = $1 AND reference = $2
), activity AS (
    SELECT coalesce(sum(quantity) FILTER (WHERE operation = 'receipt' AND day > today - $3::integer), 0) AS receipts,
           coalesce(sum(quantity) FILTER (WHERE withdrawal AND day > today - $3), 0) AS withdrawals,
           max(day) FILTER (WHERE withdrawal) AS last_withdrawal,
           max(day) FILTER (WHERE operation = 'sale') AS last_sale
    FROM movements CROSS JOIN period
    WHERE day <= today
), changes AS (
    -- Carry the opening balance into the first day, then keep the last movement on each day.
    SELECT greatest(day, today - ($3 - 1)) AS day, max(id) AS last_id
    FROM movements CROSS JOIN period
    WHERE day <= today
    GROUP BY 1
), days AS (
    SELECT today - i AS day FROM period CROSS JOIN generate_series(0, $3 - 1) i
), closing AS (
    SELECT day, max(last_id) OVER (ORDER BY day) AS id
    FROM days LEFT JOIN changes USING (day)
)
SELECT ARRAY(
           -- A material can change unit at zero without a new movement. Only today's balance is then known.
           SELECT ROW(day, CASE WHEN day = today THEN $6::text WHEN unit = $5 THEN balance::text END)
           FROM closing LEFT JOIN stock_movements USING (id) CROSS JOIN period
           ORDER BY day
       ) AS days,
       receipts::text, withdrawals::text, last_withdrawal, last_sale,
       trim_scale($4::text::numeric * $3 / nullif(withdrawals, 0))::text AS cover_days,
       $5::material_unit AS unit
FROM activity
