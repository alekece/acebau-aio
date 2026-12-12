-- What the entries of a referential hold: a name (plain), a name and a code for SKUs (code), or a name, a code and an
-- optional shade (colour).
CREATE TYPE referential_shape AS ENUM ('plain', 'code', 'colour');

-- The referentials the application defines; there is no other built-in referential.
CREATE TYPE builtin_referential AS ENUM (
    'collection', 'product_category', 'material_category', 'filament_kind', 'file_type'
);

-- The lists fields pick from: each built-in referential once, without a name since the interface names it, and the
-- referentials the user creates, such as Couleur, each with a unique name and the shape code or colour. A
-- referential's shape is kept: its entries refer to it.
CREATE TABLE referentials (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    builtin builtin_referential UNIQUE,
    name text UNIQUE,
    shape referential_shape NOT NULL,
    UNIQUE (id, shape),
    UNIQUE (id, builtin),
    CHECK ((builtin IS NULL) = (name IS NOT NULL)),
    CHECK (builtin IS NOT NULL OR shape <> 'plain')
);

INSERT INTO referentials (builtin, shape)
VALUES ('collection', 'code'), ('product_category', 'code'), ('material_category', 'plain'), ('filament_kind', 'plain'),
    ('file_type', 'plain');

-- The entries of the referentials, each with its rank among its referential's entries from the first one created, a
-- name unique within its referential and, as its referential's shape requires, a code unique within its referential
-- and a shade. Each entry copies its referential's shape and built-in name, which items pointing to an entry of a
-- built-in referential check. Deleting a referential deletes its entries.
CREATE TABLE referential_entries (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    referential_id bigint NOT NULL,
    shape referential_shape NOT NULL,
    builtin builtin_referential,
    position bigint NOT NULL,
    name text NOT NULL,
    code text,
    shade text,
    UNIQUE (referential_id, name),
    UNIQUE (referential_id, code),
    UNIQUE (id, builtin),
    FOREIGN KEY (referential_id, shape) REFERENCES referentials (id, shape) ON DELETE CASCADE,
    FOREIGN KEY (referential_id, builtin) REFERENCES referentials (id, builtin) ON DELETE CASCADE,
    CHECK ((shape = 'plain') = (code IS NULL)),
    CHECK (shade IS NULL OR shape = 'colour')
);

-- Seeded with the common kinds of filament; more are added as they come.
INSERT INTO referential_entries (referential_id, shape, builtin, position, name)
SELECT referentials.id, referentials.shape, referentials.builtin, kinds.position, kinds.name
FROM referentials,
    unnest(ARRAY['PLA', 'PLA+', 'PLA Matte', 'PLA Silk', 'PLA-CF', 'PETG', 'ABS', 'ASA', 'TPU'])
        WITH ORDINALITY AS kinds (name, position)
WHERE referentials.builtin = 'filament_kind';
