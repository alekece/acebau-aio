-- Filaments pieces are printed in, each one colour of a brand's range, such as Elegoo PLA Matte Café, unique by
-- brand, type and colour. The shade is the colour it shows, written #rrggbb.
CREATE TABLE filaments (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    brand text NOT NULL,
    type text NOT NULL,
    colour text NOT NULL,
    shade text NOT NULL CHECK (shade ~ '^#[0-9a-f]{6}$'),
    note text,
    UNIQUE (brand, type, colour)
);
