-- Products, named by their category, their collection and an optional name of their own, such as « Lampe Ondra Mira ».
-- The category is an entry of the product categories and the collection an entry of the collections; deleting an entry
-- empties that field of its products. A product's name has a code for SKUs, unique among products. Products of one
-- category and collection are told apart by their name, of which only one may be missing; products whose category or
-- collection was emptied are not compared.
CREATE TABLE products (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    category_id bigint,
    category_referential builtin_referential NOT NULL DEFAULT 'product_category'
        CHECK (category_referential = 'product_category'),
    collection_id bigint,
    collection_referential builtin_referential NOT NULL DEFAULT 'collection'
        CHECK (collection_referential = 'collection'),
    name text,
    code text UNIQUE,
    FOREIGN KEY (category_id, category_referential) REFERENCES referential_entries (id, builtin)
        ON DELETE SET NULL (category_id),
    FOREIGN KEY (collection_id, collection_referential) REFERENCES referential_entries (id, builtin)
        ON DELETE SET NULL (collection_id),
    UNIQUE (category_id, collection_id, name)
);

CREATE UNIQUE INDEX products_unnamed ON products (category_id, collection_id) WHERE name IS NULL;

CREATE INDEX products_category_id ON products (category_id);
CREATE INDEX products_collection_id ON products (collection_id);
