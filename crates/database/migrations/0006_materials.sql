-- How a product uses a material: by the piece, the metre or the gram.
CREATE TYPE material_unit AS ENUM ('piece', 'metre', 'gram');

-- What a material is used for: recipes count packaging materials as packaging.
CREATE TYPE material_kind AS ENUM ('component', 'packaging');

-- Supplies that go into products, such as an E14 socket or a shipping box. The category is a value of the material
-- categories list; deleting it empties the category of its materials.
CREATE TABLE materials (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL UNIQUE,
    category_id bigint REFERENCES list_values ON DELETE SET NULL,
    unit material_unit NOT NULL,
    kind material_kind NOT NULL DEFAULT 'component',
    note text
);

CREATE INDEX materials_category_id ON materials (category_id);

-- The items using each list value; each table pointing to list values adds its items with CREATE OR REPLACE VIEW.
CREATE VIEW list_value_uses AS
SELECT category_id AS list_value_id, 'material' AS item, id AS item_id, name
FROM materials
WHERE category_id IS NOT NULL;
