-- The options of a product version, each an attribute, a referential the user created such as Couleur, under its
-- name or a name of its own, such as « Couleur du socle », with the values it uses, entries of that attribute.
-- Deleting the attribute keeps the option under the attribute's name, without an attribute until another is chosen;
-- deleting a value removes it from the options. Deleting a version deletes its options.
CREATE TABLE product_version_options (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    product_version_id bigint NOT NULL REFERENCES product_versions ON DELETE CASCADE,
    referential_id bigint REFERENCES referentials ON DELETE SET NULL,
    name text,
    CHECK (referential_id IS NOT NULL OR name IS NOT NULL)
);

CREATE INDEX product_version_options_product_version_id ON product_version_options (product_version_id);
CREATE INDEX product_version_options_referential_id ON product_version_options (referential_id);

CREATE TABLE product_version_option_values (
    option_id bigint NOT NULL REFERENCES product_version_options ON DELETE CASCADE,
    entry_id bigint NOT NULL REFERENCES referential_entries ON DELETE CASCADE,
    PRIMARY KEY (option_id, entry_id)
);

CREATE INDEX product_version_option_values_entry_id ON product_version_option_values (entry_id);

-- The options as uses of their attribute and values, each named by its product, its version's number and its own name.
CREATE VIEW product_version_option_uses AS
SELECT
    'product_version_option' AS item,
    options.id AS item_id,
    options.referential_id,
    concat_ws(' ', category.name, collection.name, products.name, 'v' || product_versions.number)
        || ' · ' || coalesce(options.name, referentials.name) AS name
FROM product_version_options AS options
JOIN product_versions ON product_versions.id = options.product_version_id
JOIN products ON products.id = product_versions.product_id
LEFT JOIN referential_entries AS category ON category.id = products.category_id
LEFT JOIN referential_entries AS collection ON collection.id = products.collection_id
LEFT JOIN referentials ON referentials.id = options.referential_id;
