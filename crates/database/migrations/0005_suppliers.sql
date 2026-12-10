-- Suppliers materials and filaments are bought from. The phone is in its international E.164 form.
CREATE TABLE suppliers (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL UNIQUE,
    website text,
    email text,
    phone text CHECK (
        phone ~ '^\+[1-9][0-9]{6,14}$'
        AND (phone !~ '^\+33' OR phone ~ '^\+33[1-9][0-9]{8}$')
    ),
    note text
);
