-- Filaments pieces are printed in, each one colour of a brand's range, such as Elegoo PLA Matte Café, unique by
-- brand, kind and colour. The shade is the colour it shows, written #rrggbb. Deleting a filament kind empties the
-- kind of its filaments.
CREATE TABLE filaments (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    brand text NOT NULL,
    kind_id bigint REFERENCES filament_kinds ON DELETE SET NULL,
    colour text NOT NULL,
    shade text NOT NULL CHECK (shade ~ '^#[0-9a-f]{6}$'),
    note text,
    UNIQUE (brand, kind_id, colour)
);

CREATE INDEX filaments_kind_id ON filaments (kind_id);
