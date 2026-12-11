-- Filaments pieces are printed in, each one colour of a brand's range, such as Elegoo PLA Matte Café, unique by
-- brand, kind and colour. The kind is an entry of the filament kinds; deleting it empties the kind of its filaments.
-- The shade is the colour it shows, written #rrggbb.
CREATE TABLE filaments (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    brand text NOT NULL,
    kind_id bigint,
    kind_referential builtin_referential NOT NULL DEFAULT 'filament_kind' CHECK (kind_referential = 'filament_kind'),
    colour text NOT NULL,
    shade text NOT NULL CHECK (shade ~ '^#[0-9a-f]{6}$'),
    note text,
    UNIQUE (brand, kind_id, colour),
    FOREIGN KEY (kind_id, kind_referential) REFERENCES referential_entries (id, builtin) ON DELETE SET NULL (kind_id)
);

CREATE INDEX filaments_kind_id ON filaments (kind_id);
