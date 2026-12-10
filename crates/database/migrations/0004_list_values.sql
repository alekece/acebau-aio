-- The lists fields pick from; there is no other kind of list.
CREATE TYPE list_kind AS ENUM ('collection', 'product_category', 'material_category', 'file_type');

-- The values of each list, unique by name within it. Collections and product categories give each value a code
-- for SKUs, unique within the list and without whitespace; the other lists have none. Items point to a value with
-- ON DELETE SET NULL, so a rename is one update and a deletion empties their field.
CREATE TABLE list_values (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    kind list_kind NOT NULL,
    name text NOT NULL,
    code text CHECK (code <> '' AND code !~ U&'[\0009-\000D\0020\0085\00A0\1680\2000-\200A\2028\2029\202F\205F\3000]'),
    UNIQUE (kind, name),
    UNIQUE (kind, code),
    CHECK ((code IS NOT NULL) = (kind IN ('collection', 'product_category')))
);

-- The items using each list value: the kind of item, such as material, its identifier and its name. Each table
-- whose items point to a list value adds them here.
CREATE VIEW list_value_uses AS
SELECT NULL::bigint AS list_value_id, NULL::text AS item, NULL::bigint AS item_id, NULL::text AS name
WHERE false;
