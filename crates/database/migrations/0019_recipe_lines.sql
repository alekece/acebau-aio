-- The recipe of a product variant, one line per element it is made of: a printed piece, used in one of its versions
-- and printed in a filament, with how many of it, or a material with its quantity in the material's unit. A variant
-- has one line per material and one per piece version and filament. A material's unit cannot change while recipe
-- lines use it. Deleting the variant, the piece version, the filament or the material
-- deletes the line.
CREATE TABLE recipe_lines (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    product_variant_id bigint NOT NULL REFERENCES product_variants ON DELETE CASCADE,
    printed_piece_id bigint,
    printed_piece_version_id bigint,
    filament_id bigint REFERENCES filaments ON DELETE CASCADE,
    count integer CHECK (count > 0),
    material_id bigint,
    material_unit material_unit,
    quantity numeric CHECK (quantity > 0),
    CONSTRAINT recipe_lines_printed_piece_version_fkey FOREIGN KEY (printed_piece_id, printed_piece_version_id)
        REFERENCES printed_piece_versions (printed_piece_id, id) ON DELETE CASCADE,
    CONSTRAINT recipe_lines_material_unit_fkey FOREIGN KEY (material_id, material_unit) REFERENCES materials (id, unit)
        ON DELETE CASCADE,
    CHECK (
        num_nonnulls(printed_piece_id, printed_piece_version_id, filament_id, count) IN (0, 4)
        AND num_nonnulls(material_id, material_unit, quantity) IN (0, 3)
        AND (printed_piece_id IS NULL) <> (material_id IS NULL)
    ),
    CONSTRAINT recipe_lines_material_key UNIQUE (product_variant_id, material_id),
    CONSTRAINT recipe_lines_printed_piece_version_filament_key UNIQUE (product_variant_id, printed_piece_version_id,
        filament_id)
);

CREATE INDEX recipe_lines_printed_piece_version_id ON recipe_lines (printed_piece_id, printed_piece_version_id);
CREATE INDEX recipe_lines_filament_id ON recipe_lines (filament_id);
CREATE INDEX recipe_lines_material_id ON recipe_lines (material_id, material_unit);
