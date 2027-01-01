-- $1 is the workshop. $2 selects a list, $3 one catalogue reference, including a new piece and filament pairing.
-- $4 groups all versions and filaments of each printed piece.
WITH colours AS (
    SELECT f.id, f.kind_id, f.brand, f.colour, f.shade, concat_ws(' · ', f.brand, k.name) AS range
    FROM filaments f
    LEFT JOIN referential_entries k ON k.id = f.kind_id
), pairings AS (
    SELECT printed_piece_version_id AS version_id, filament_id FROM recipe_lines
    WHERE printed_piece_version_id IS NOT NULL
    UNION
    SELECT (reference).id, (reference).filament_id FROM stock_balances
    WHERE (reference).kind = 'printed_piece' AND physical IS NOT NULL
    UNION
    SELECT ($3::stock_reference).id, ($3::stock_reference).filament_id
    WHERE ($3::stock_reference).kind = 'printed_piece'
), catalogue AS (
    SELECT ROW('filament', id, NULL)::stock_reference AS reference,
        concat('filament:', kind_id, ':', brand) AS group_key, range AS group_name,
        concat_ws(' · ', range, colour) AS name, colour AS label, 'gram'::material_unit AS unit,
        NULL::text AS sku, shade, NULL::bigint AS photo_file_id
    FROM colours
    UNION ALL
    SELECT ROW('material', id, NULL)::stock_reference, 'material:' || id, name, name, name, unit, NULL, NULL, NULL
    FROM materials
    UNION ALL
    SELECT ROW('printed_piece', v.id, f.id)::stock_reference,
        CASE WHEN $4 THEN concat('piece:', p.id) ELSE concat('piece:', v.id, ':', f.id) END,
        p.reference, concat_ws(' · ', p.reference, 'V' || v.number, f.range, f.colour),
        p.reference, 'piece', NULL, f.shade, NULL
    FROM pairings
    JOIN printed_piece_versions v ON v.id = pairings.version_id
    JOIN printed_pieces p ON p.id = v.printed_piece_id
    JOIN colours f ON f.id = pairings.filament_id
    UNION ALL
    SELECT ROW('product_variant', v.id, NULL)::stock_reference, 'product:' || p.id,
        names.product, concat_ws(' · ', names.product, names.variant), coalesce(names.variant, v.sku),
        'piece', v.sku, NULL, v.photo_file_id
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
    ) names
)
SELECT c.*, b.physical::text, b.reserved::text, b.bin,
    (SELECT id FROM stock_movements WHERE environment_id = $1 AND reference = c.reference
     ORDER BY id DESC LIMIT 1) AS last_movement_id
FROM catalogue c
LEFT JOIN stock_balances b ON b.environment_id = $1 AND b.reference = c.reference
WHERE ($2::stock_kind IS NULL OR (c.reference).kind = $2)
    AND ($3::stock_reference IS NOT DISTINCT FROM NULL OR c.reference = $3)
ORDER BY c.group_name, c.group_key, c.name, c.reference
