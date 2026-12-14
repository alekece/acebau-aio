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
