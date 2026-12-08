-- Printer models machines are bought as. Quantities are exact, each in its type's unit: power in watts, lifetime
-- in seconds of printing and maintenance in €/year excluding VAT.
CREATE TABLE models (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    brand text NOT NULL CHECK (btrim(brand) <> ''),
    name text NOT NULL CHECK (btrim(name) <> ''),
    power numeric NOT NULL CHECK (power > 0),
    lifetime numeric NOT NULL CHECK (lifetime > 0),
    maintenance numeric NOT NULL DEFAULT 0 CHECK (maintenance >= 0),
    UNIQUE (brand, name)
);
