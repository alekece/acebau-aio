-- Products, named by their category, their collection and an optional name of their own, such as « Lampe Ondra Mira ».
-- A product's name has a code for SKUs, unique among products. Deleting a category or a collection empties that field
-- of its products.
CREATE TABLE products (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    category_id bigint REFERENCES product_categories ON DELETE SET NULL,
    collection_id bigint REFERENCES collections ON DELETE SET NULL,
    name text,
    code text UNIQUE
);

CREATE INDEX products_category_id ON products (category_id);
CREATE INDEX products_collection_id ON products (collection_id);
