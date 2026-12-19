-- The items a deletion can touch or take along, by kind, each with what names it to a person and its parents: the kinds
-- and identifiers of the items it belongs to, outermost first. A filament is named by its brand, kind and colour, a
-- product by its category, its collection and its name, a version by its product and number, a variant by its SKU, an
-- offer by its item and supplier, a recipe line by its version, its variant's SKU and its piece or material, a printed
-- piece by its reference, a piece version by its piece and number, a print profile by its piece version, machine model
-- and nozzle diameter in millimetres, a version's option by its version and its own name or its attribute's, and other
-- items by their name.
WITH named_products AS NOT MATERIALIZED (
    SELECT products.id, concat_ws(' ', category.name, collection.name, products.name) AS label
    FROM products
    JOIN referential_entries AS category ON category.id = products.category_id
    JOIN referential_entries AS collection ON collection.id = products.collection_id
), versions AS NOT MATERIALIZED (
    SELECT product_versions.id, product_versions.product_id,
        named_products.label || ' v' || product_versions.number AS label
    FROM product_versions
    JOIN named_products ON named_products.id = product_versions.product_id
), piece_versions AS NOT MATERIALIZED (
    SELECT printed_piece_versions.id, printed_piece_versions.printed_piece_id,
        printed_pieces.reference || ' v' || printed_piece_versions.number AS label
    FROM printed_piece_versions
    JOIN printed_pieces ON printed_pieces.id = printed_piece_versions.printed_piece_id
), named_filaments AS NOT MATERIALIZED (
    SELECT filaments.id, concat_ws(' ', filaments.brand, kind.name, colour.name) AS label
    FROM filaments
    LEFT JOIN referential_entries AS kind ON kind.id = filaments.kind_id
    LEFT JOIN referential_entries AS colour ON colour.id = filaments.colour_id
)
SELECT 'machine' AS kind, id, nickname AS label, '{}'::text[] AS parent_kinds, '{}'::bigint[] AS parent_ids
FROM machines
UNION ALL
SELECT 'material', id, name, '{}', '{}'
FROM materials
UNION ALL
SELECT 'filament', id, label, '{}', '{}'
FROM named_filaments
UNION ALL
SELECT 'product', id, label, '{}', '{}'
FROM named_products
UNION ALL
SELECT 'product_version', id, label, ARRAY['product'], ARRAY[product_id]
FROM versions
UNION ALL
SELECT 'product_variant', variants.id, variants.sku, ARRAY['product', 'product_version'],
    ARRAY[versions.product_id, versions.id]
FROM product_variants AS variants
JOIN versions ON versions.id = variants.product_version_id
UNION ALL
SELECT 'product_version_file', version_files.id, files.name, ARRAY['product', 'product_version'],
    ARRAY[versions.product_id, versions.id]
FROM product_version_files AS version_files
JOIN files ON files.id = version_files.file_id
JOIN versions ON versions.id = version_files.product_version_id
UNION ALL
SELECT 'product_version_option', options.id, versions.label || ' · ' || coalesce(options.name, referentials.name),
    ARRAY['product', 'product_version'], ARRAY[versions.product_id, versions.id]
FROM product_version_options AS options
JOIN referentials ON referentials.id = options.referential_id
JOIN versions ON versions.id = options.product_version_id
UNION ALL
SELECT 'referential_entry', id, name, ARRAY['referential'], ARRAY[referential_id]
FROM referential_entries
UNION ALL
SELECT 'offer', offers.id, concat_ws(' · ', coalesce(materials.name, named_filaments.label), suppliers.name),
    ARRAY[CASE WHEN offers.material_id IS NULL THEN 'filament' ELSE 'material' END],
    ARRAY[coalesce(offers.material_id, offers.filament_id)]
FROM offers
JOIN suppliers ON suppliers.id = offers.supplier_id
LEFT JOIN materials ON materials.id = offers.material_id
LEFT JOIN named_filaments ON named_filaments.id = offers.filament_id
UNION ALL
SELECT 'recipe_line', lines.id, concat_ws(' · ', versions.label, variants.sku, coalesce(materials.name, pieces.reference)),
    ARRAY['product', 'product_version', 'product_variant'], ARRAY[versions.product_id, versions.id, variants.id]
FROM recipe_lines AS lines
JOIN product_variants AS variants ON variants.id = lines.product_variant_id
JOIN versions ON versions.id = variants.product_version_id
LEFT JOIN materials ON materials.id = lines.material_id
LEFT JOIN printed_pieces AS pieces ON pieces.id = lines.printed_piece_id
UNION ALL
SELECT 'printed_piece', id, reference, '{}', '{}'
FROM printed_pieces
UNION ALL
SELECT 'printed_piece_version', id, label, ARRAY['printed_piece'], ARRAY[printed_piece_id]
FROM piece_versions
UNION ALL
SELECT 'print_profile', profiles.id,
    concat_ws(' · ', piece_versions.label, models.brand || ' ' || models.name,
        trim_scale(profiles.nozzle_diameter / 1000) || ' mm'),
    ARRAY['printed_piece', 'printed_piece_version'], ARRAY[piece_versions.printed_piece_id, piece_versions.id]
FROM print_profiles AS profiles
JOIN piece_versions ON piece_versions.id = profiles.printed_piece_version_id
JOIN machine_models AS models ON models.id = profiles.machine_model_id
