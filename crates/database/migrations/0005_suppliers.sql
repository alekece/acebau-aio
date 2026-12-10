-- Suppliers materials and filaments are bought from.
CREATE TABLE suppliers (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL UNIQUE,
    website text,
    email text,
    phone text,
    note text
);
