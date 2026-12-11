-- Attributes products take their options from, such as Couleur, and their ordered values, each with a code for SKUs.
CREATE TYPE attribute_kind AS ENUM ('text', 'colour');

CREATE TABLE attributes (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL UNIQUE,
    kind attribute_kind NOT NULL
);

CREATE TABLE attribute_values (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    attribute_id bigint NOT NULL REFERENCES attributes ON DELETE CASCADE,
    -- The value's rank among its attribute's values, from the first one created.
    position bigint NOT NULL,
    name text NOT NULL,
    code text NOT NULL,
    shade text,
    UNIQUE (attribute_id, name),
    UNIQUE (attribute_id, code)
);
