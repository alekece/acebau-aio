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

-- The variants as uses of their values and of the attributes of these values, once per value, each named by its
-- product, its version's number and its SKU.
CREATE VIEW product_variant_uses AS
SELECT
    'product_variant' AS item,
    product_variants.id AS item_id,
    variant_values.entry_id,
    entries.referential_id,
    concat_ws(' ', category.name, collection.name, products.name, 'v' || product_versions.number)
        || ' · ' || product_variants.sku AS name
FROM product_variant_values AS variant_values
JOIN referential_entries AS entries ON entries.id = variant_values.entry_id
JOIN product_variants ON product_variants.id = variant_values.variant_id
JOIN product_versions ON product_versions.id = product_variants.product_version_id
JOIN products ON products.id = product_versions.product_id
JOIN referential_entries AS category ON category.id = products.category_id
JOIN referential_entries AS collection ON collection.id = products.collection_id;

-- The working time its variants take to make, unknown until set so that the versions already stored keep their data,
-- and the environment they are made in, whose labour rate the working time is paid at. Deleting the environment leaves
-- the versions made in it without one.
ALTER TABLE product_versions
    ADD COLUMN labour_time numeric CHECK (labour_time >= 0),
    ADD COLUMN environment_id bigint REFERENCES environments ON DELETE SET NULL;

CREATE INDEX product_versions_environment_id ON product_versions (environment_id);
