-- A unit is protected from its first report until removal or sale. Edits replace both recorded
-- attributes together, leaving every earlier description and severity in the movement history.
CREATE VIEW active_defects AS
SELECT defect_id AS id, environment_id, reference, note AS description, severity
FROM (
    SELECT DISTINCT ON (environment_id, reference, defect_id)
        environment_id, reference, defect_id, note, severity, operation
    FROM stock_movements
    WHERE defect_id IS NOT NULL
    ORDER BY environment_id, reference, defect_id, id DESC
) latest
WHERE operation IN ('defect_reported', 'defect_updated');

CREATE VIEW stock_variants AS
SELECT v.id, p.id AS product_id, v.price, v.sku, v.photo_file_id, names.product,
       concat_ws(' · ', names.product, names.variant) AS name, coalesce(names.variant, v.sku) AS label
FROM product_variants v
JOIN product_versions versions ON versions.id = v.product_version_id
JOIN products p ON p.id = versions.product_id
JOIN referential_entries category ON category.id = p.category_id
JOIN referential_entries collection ON collection.id = p.collection_id
CROSS JOIN LATERAL (
    SELECT concat_ws(' ', category.name, collection.name, p.name) AS product,
        nullif(concat_ws(' · ', CASE WHEN p.last_version_number > 1 THEN 'V' || versions.number END,
            (SELECT string_agg(entries.name, ' · ' ORDER BY options.option_id)
             FROM product_variant_values options JOIN referential_entries entries ON entries.id = options.entry_id
             WHERE options.variant_id = v.id)), '') AS variant
) names;

CREATE VIEW stock_defects AS
SELECT d.id, d.environment_id, v.id AS variant_id, v.product_id, v.name, d.description, d.severity,
       rate.discount, trim_scale(v.price * (100 - rate.discount) * 0.01)::text AS discounted_price
FROM active_defects d
JOIN stock_variants v ON v.id = (d.reference).id
LEFT JOIN settings s ON true
CROSS JOIN LATERAL (
    SELECT CASE d.severity
        WHEN 'minor' THEN coalesce(s.minor_defect_discount, 10)
        WHEN 'moderate' THEN coalesce(s.moderate_defect_discount, 20)
        WHEN 'major' THEN coalesce(s.major_defect_discount, 30)
    END::smallint AS discount
) rate;
