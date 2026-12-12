-- How a product uses a material: by the piece, the metre or the gram.
CREATE TYPE material_unit AS ENUM ('piece', 'metre', 'gram');

-- What a material is used for: recipes count packaging materials as packaging.
CREATE TYPE material_kind AS ENUM ('component', 'packaging');

-- Supplies that go into products, such as an E14 socket or a shipping box. The category is an entry of the material
-- categories; deleting it empties the category of its materials.
CREATE TABLE materials (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL UNIQUE,
    category_id bigint,
    category_referential builtin_referential NOT NULL DEFAULT 'material_category'
        CHECK (category_referential = 'material_category'),
    unit material_unit NOT NULL,
    kind material_kind NOT NULL DEFAULT 'component',
    note text,
    FOREIGN KEY (category_id, category_referential) REFERENCES referential_entries (id, builtin)
        ON DELETE SET NULL (category_id)
);

CREATE INDEX materials_category_id ON materials (category_id);

