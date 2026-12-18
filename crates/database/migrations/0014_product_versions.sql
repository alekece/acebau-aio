-- The versions of a product, numbered from 1: a price excluding VAT, the divider giving the reseller price from it, at
-- least 1, a description and, when it has one, its assembled 3D model. A product's current version is one of its own;
-- it is empty until the product has a version, and the check waits for the end of the transaction, so a product's
-- first version and the choice of it are made together. A product keeps the last number it gave a version, empty
-- until it has one, so a deleted version's number is never given again. Deleting a product deletes its versions.
CREATE TABLE product_versions (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    product_id bigint NOT NULL REFERENCES products ON DELETE CASCADE,
    number integer NOT NULL CHECK (number > 0),
    price numeric NOT NULL CHECK (price >= 0),
    reseller_divider numeric NOT NULL CHECK (reseller_divider >= 1),
    description text,
    model_file_id bigint REFERENCES files,
    UNIQUE (product_id, number),
    UNIQUE (product_id, id)
);

ALTER TABLE products
    ADD COLUMN current_version_id bigint,
    ADD COLUMN last_version_number integer CHECK (last_version_number > 0);

ALTER TABLE products
    ADD CONSTRAINT products_current_version_fkey FOREIGN KEY (id, current_version_id)
    REFERENCES product_versions (product_id, id) DEFERRABLE INITIALLY DEFERRED;
