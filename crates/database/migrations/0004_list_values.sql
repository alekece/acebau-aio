-- The lists fields pick from; there is no other kind of list.
CREATE TYPE list_kind AS ENUM ('collection', 'product_category', 'material_category', 'file_type');

-- The values of each list, unique by name within it. Collections and product categories give each value a code
-- for SKUs, unique within the list; the other lists have none. Items point to a value with ON DELETE SET NULL, so a
-- rename is one update and a deletion empties their field; a field keeps to its list with a foreign key on
-- (kind, id) and a kind column fixed to that list.
CREATE TABLE list_values (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    kind list_kind NOT NULL,
    name text NOT NULL,
    code text,
    UNIQUE (kind, name),
    UNIQUE (kind, id),
    UNIQUE (kind, code),
    CHECK ((code IS NOT NULL) = (kind IN ('collection', 'product_category')))
);
