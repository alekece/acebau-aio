-- The variants of a product version, each a combination of the version's options: a SKU, unique within the version,
-- set at creation and kept, a photo, a price excluding VAT when it differs from the version's and, once packed, a
-- length, a width, a height and a weight, and whether it is archived. Deleting a version deletes its variants.
CREATE TABLE product_variants (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    product_version_id bigint NOT NULL REFERENCES product_versions ON DELETE CASCADE,
    sku text NOT NULL,
    photo_file_id bigint REFERENCES files,
    price numeric CHECK (price >= 0),
    length numeric CHECK (length > 0),
    width numeric CHECK (width > 0),
    height numeric CHECK (height > 0),
    weight numeric CHECK (weight > 0),
    archived boolean NOT NULL DEFAULT false,
    CONSTRAINT product_variants_sku_key UNIQUE (product_version_id, sku)
);

CREATE INDEX product_variants_photo_file_id ON product_variants (photo_file_id);

-- The value a variant takes for an option of its version, one the option uses. A value the option stops using, or an
-- option removed, leaves the variant without it. Deleting a variant deletes its values.
CREATE TABLE product_variant_values (
    variant_id bigint NOT NULL REFERENCES product_variants ON DELETE CASCADE,
    option_id bigint NOT NULL,
    entry_id bigint NOT NULL,
    PRIMARY KEY (variant_id, option_id),
    FOREIGN KEY (option_id, entry_id) REFERENCES product_version_option_values ON DELETE CASCADE
);

CREATE INDEX product_variant_values_option_id_entry_id ON product_variant_values (option_id, entry_id);

-- The items using the entries of the referentials, once per entry they use, with the entry's referential: materials by
-- category, filaments by kind, products by category and collection, the files of product versions by type, the options
-- of product versions by value, once without one when they use none, and variants by value. Options and variants are
-- named by their product, their version's number and their own name or SKU.
CREATE VIEW referential_entry_uses AS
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
JOIN versions ON versions.id = product_variants.product_version_id;

-- The working time its variants take to make, unknown until set so that the versions already stored keep their data,
-- and the environment they are made in, whose labour rate the working time is paid at. Deleting the environment leaves
-- the versions made in it without one.
ALTER TABLE product_versions
    ADD COLUMN labour_time numeric CHECK (labour_time >= 0),
    ADD COLUMN environment_id bigint REFERENCES environments ON DELETE SET NULL;

CREATE INDEX product_versions_environment_id ON product_versions (environment_id);
