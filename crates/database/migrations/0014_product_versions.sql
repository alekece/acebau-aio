-- The versions of a product, numbered from 1: a price excluding VAT, the divider giving the reseller price from it, at
-- least 1, and a description. Exactly one version of a product with versions is on sale. Deleting a product deletes
-- its versions.
CREATE TABLE product_versions (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    product_id bigint NOT NULL REFERENCES products ON DELETE CASCADE,
    number integer NOT NULL CHECK (number > 0),
    price numeric NOT NULL CHECK (price >= 0),
    reseller_divider numeric NOT NULL CHECK (reseller_divider >= 1),
    description text,
    on_sale boolean NOT NULL,
    UNIQUE (product_id, number)
);

CREATE UNIQUE INDEX product_versions_on_sale ON product_versions (product_id) WHERE on_sale;
