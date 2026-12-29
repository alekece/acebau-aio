INSERT INTO referentials (builtin, shape) VALUES ('sales_channel', 'plain'), ('payment_method', 'plain');

-- Keep the spelling used on existing records and put the common choices first.
WITH terms(builtin, name, rank) AS (
    SELECT 'sales_channel'::builtin_referential, name, n
    FROM unnest(ARRAY['Vente directe', 'Shopify', 'Ankorstore']) WITH ORDINALITY AS channels(name, n)
    UNION ALL
    SELECT 'payment_method', name, n
    FROM unnest(ARRAY['Virement', 'Carte bancaire', 'Espèces', 'Chèque', 'Prélèvement'])
        WITH ORDINALITY AS methods(name, n)
    UNION ALL SELECT 'payment_method', payment_method, NULL FROM receipts
    UNION ALL SELECT 'payment_method', payment_method, NULL FROM purchases
    UNION ALL SELECT 'sales_channel', origin, NULL FROM receipts
)
INSERT INTO referential_entries (referential_id, shape, builtin, position, name)
SELECT r.id, r.shape, r.builtin, row_number() OVER (PARTITION BY r.id ORDER BY min(t.rank), t.name), t.name
FROM terms t JOIN referentials r USING (builtin)
GROUP BY r.id, t.name;
