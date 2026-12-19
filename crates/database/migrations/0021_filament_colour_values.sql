-- A filament's colour is a value of a colour attribute, whose name and shade it shows. Each filament takes the value
-- of its colour's name in the first colour attribute, added with the filament's shade when missing, or given it when
-- the value has no shade; without a colour attribute, one named Couleur is created first. Deleting the value clears
-- the filament's colour. Filaments are unique by brand, kind and colour value.
ALTER TABLE referential_entries ADD UNIQUE (id, shape);

ALTER TABLE filaments
    ADD COLUMN colour_id bigint,
    ADD COLUMN colour_shape referential_shape NOT NULL DEFAULT 'colour' CHECK (colour_shape = 'colour');

DO $$
DECLARE
    attribute_id bigint;
    colour record;
    abbreviation text;
    new_code text;
    suffix integer;
BEGIN
    IF NOT EXISTS (SELECT FROM filaments) THEN
        RETURN;
    END IF;

    SELECT id INTO attribute_id FROM referentials WHERE shape = 'colour' ORDER BY id LIMIT 1;

    IF attribute_id IS NULL THEN
        INSERT INTO referentials (name, shape)
        SELECT CASE WHEN EXISTS (SELECT FROM referentials WHERE name = 'Couleur') THEN 'Couleur des filaments'
            ELSE 'Couleur' END, 'colour'
        RETURNING id INTO attribute_id;
    END IF;

    FOR colour IN SELECT DISTINCT ON (filaments.colour) filaments.colour AS name, filaments.shade
        FROM filaments ORDER BY filaments.colour, filaments.id
    LOOP
        UPDATE referential_entries SET shade = colour.shade
        WHERE referential_id = attribute_id AND name = colour.name AND shade IS NULL;

        CONTINUE WHEN EXISTS (
            SELECT FROM referential_entries WHERE referential_id = attribute_id AND name = colour.name
        );

        -- Coded as the application codes a value: the first two letters of each word, numbered from 2 when taken.
        SELECT coalesce(nullif(string_agg(upper(left(regexp_replace(word, '[^[:alpha:]]', '', 'g'), 2)), ''), ''), 'C')
        INTO abbreviation
        FROM regexp_split_to_table(colour.name, '\s+') AS word;

        new_code := abbreviation;
        suffix := 1;

        WHILE EXISTS (SELECT FROM referential_entries WHERE referential_id = attribute_id AND code = new_code) LOOP
            suffix := suffix + 1;
            new_code := abbreviation || suffix;
        END LOOP;

        INSERT INTO referential_entries (referential_id, shape, position, name, code, shade)
        SELECT attribute_id, 'colour', coalesce(max(position), 0) + 1, colour.name, new_code, colour.shade
        FROM referential_entries WHERE referential_id = attribute_id;
    END LOOP;

    UPDATE filaments SET colour_id = entries.id
    FROM referential_entries AS entries
    WHERE entries.referential_id = attribute_id AND entries.name = filaments.colour;
END $$;

ALTER TABLE filaments
    DROP COLUMN colour,
    DROP COLUMN shade,
    ADD FOREIGN KEY (colour_id, colour_shape) REFERENCES referential_entries (id, shape) ON DELETE SET NULL (colour_id),
    ADD UNIQUE (brand, kind_id, colour_id);

CREATE INDEX filaments_colour_id ON filaments (colour_id);
