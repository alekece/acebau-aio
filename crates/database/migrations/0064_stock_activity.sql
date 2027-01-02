-- A movement's workshop calendar day and whether it counts as consumption.
CREATE VIEW stock_activity AS
SELECT id, environment_id, reference, unit, quantity, operation,
       (occurred_at AT TIME ZONE 'Europe/Paris')::date AS day,
       (current_timestamp AT TIME ZONE 'Europe/Paris')::date AS today,
       operation IN ('withdraw', 'sale') AS withdrawal
FROM stock_movements;
