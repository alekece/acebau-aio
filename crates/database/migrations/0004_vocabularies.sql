-- The vocabularies fields pick from; there is no other kind of vocabulary.
CREATE TYPE vocabulary_kind AS ENUM ('collection', 'product_category', 'material_category', 'filament_kind', 'file_type');

-- Each vocabulary in its own table, its terms unique by name. Collections and product categories give each term a code
-- for SKUs, unique within the vocabulary. Items point to a term with ON DELETE SET NULL, so a rename is one update and
-- a deletion empties their field. The vocabularies share one sequence of identifiers, so a term's identifier names no
-- term of another vocabulary.
CREATE SEQUENCE term_ids AS bigint;

CREATE TABLE collections (
    id bigint PRIMARY KEY DEFAULT nextval('term_ids'),
    name text NOT NULL UNIQUE,
    code text NOT NULL UNIQUE
);

CREATE TABLE product_categories (
    id bigint PRIMARY KEY DEFAULT nextval('term_ids'),
    name text NOT NULL UNIQUE,
    code text NOT NULL UNIQUE
);

CREATE TABLE material_categories (
    id bigint PRIMARY KEY DEFAULT nextval('term_ids'),
    name text NOT NULL UNIQUE
);

-- Seeded with the common kinds; more are added as they come.
CREATE TABLE filament_kinds (
    id bigint PRIMARY KEY DEFAULT nextval('term_ids'),
    name text NOT NULL UNIQUE
);

INSERT INTO filament_kinds (name)
VALUES ('PLA'), ('PLA+'), ('PLA Matte'), ('PLA Silk'), ('PLA-CF'), ('PETG'), ('ABS'), ('ASA'), ('TPU');

CREATE TABLE file_types (
    id bigint PRIMARY KEY DEFAULT nextval('term_ids'),
    name text NOT NULL UNIQUE
);

-- Each vocabulary with how many terms it holds.
CREATE VIEW vocabularies AS
    SELECT 'collection'::vocabulary_kind AS kind, count(*) AS size FROM collections
    UNION ALL SELECT 'product_category', count(*) FROM product_categories
    UNION ALL SELECT 'material_category', count(*) FROM material_categories
    UNION ALL SELECT 'filament_kind', count(*) FROM filament_kinds
    UNION ALL SELECT 'file_type', count(*) FROM file_types;
