-- The items using the entries of the referentials, once per entry they use, with the entry's referential: materials by
-- category, filaments by kind, products by category and collection, the files of product versions by type, the options
-- of product versions by value, once without one when they use none, and variants by value. Options and variants are
-- named by their product, their version's number and their own name or SKU.
WITH versions AS (
    SELECT
        product_versions.id,
        concat_ws(' ', category.name, collection.name, products.name, 'v' || product_versions.number) AS name
    FROM product_versions
    JOIN products ON products.id = product_versions.product_id
    JOIN referential_entries AS category ON category.id = products.category_id
    JOIN referential_entries AS collection ON collection.id = products.collection_id
)
SELECT 'material' AS item, materials.id AS item_id, materials.name, entries.id AS entry_id, entries.referential_id
FROM materials
JOIN referential_entries AS entries ON entries.id = materials.category_id
UNION ALL
SELECT 'filament', filaments.id, filaments.brand || ' ' || filaments.colour, entries.id, entries.referential_id
FROM filaments
JOIN referential_entries AS entries ON entries.id = filaments.kind_id
UNION ALL
SELECT 'product', products.id, concat_ws(' ', category.name, collection.name, products.name), entries.id,
    entries.referential_id
FROM products
JOIN referential_entries AS category ON category.id = products.category_id
JOIN referential_entries AS collection ON collection.id = products.collection_id
JOIN referential_entries AS entries ON entries.id IN (products.category_id, products.collection_id)
UNION ALL
SELECT 'product_version_file', files.id, files.name, entries.id, entries.referential_id
FROM product_version_files
JOIN files ON files.id = product_version_files.file_id
JOIN referential_entries AS entries ON entries.id = product_version_files.file_type_id
UNION ALL
SELECT 'product_version_option', options.id, versions.name || ' · ' || coalesce(options.name, referentials.name),
    option_values.entry_id, options.referential_id
FROM product_version_options AS options
JOIN versions ON versions.id = options.product_version_id
JOIN referentials ON referentials.id = options.referential_id
LEFT JOIN product_version_option_values AS option_values ON option_values.option_id = options.id
UNION ALL
SELECT 'product_variant', product_variants.id, versions.name || ' · ' || product_variants.sku, entries.id,
    entries.referential_id
FROM product_variant_values AS variant_values
JOIN referential_entries AS entries ON entries.id = variant_values.entry_id
JOIN product_variants ON product_variants.id = variant_values.variant_id
JOIN versions ON versions.id = product_variants.product_version_id
