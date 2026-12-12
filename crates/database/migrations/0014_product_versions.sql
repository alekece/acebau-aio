-- The versions of a product, numbered from 1: a price excluding VAT, the divider giving the reseller price from it, at
-- least 1, and a description. A product's current version, the one on sale, is one of its own; it is empty until the
-- product has a version, and the check waits for the end of the transaction, so a product's first version and the
-- choice of it are made together. Deleting a product deletes its versions.
CREATE TABLE product_versions (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    product_id bigint NOT NULL REFERENCES products ON DELETE CASCADE,
    number integer NOT NULL CHECK (number > 0),
    price numeric NOT NULL CHECK (price >= 0),
    reseller_divider numeric NOT NULL CHECK (reseller_divider >= 1),
    description text,
    UNIQUE (product_id, number),
    UNIQUE (product_id, id)
);

ALTER TABLE products ADD COLUMN current_version_id bigint;

ALTER TABLE products
    ADD CONSTRAINT products_current_version_fkey FOREIGN KEY (id, current_version_id)
    REFERENCES product_versions (product_id, id) DEFERRABLE INITIALLY DEFERRED;
