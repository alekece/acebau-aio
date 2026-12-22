CREATE TYPE invoice_line AS (description text, net numeric, vat numeric);

CREATE TABLE issued_invoices (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    source text NOT NULL CHECK (source ~ '[^[:space:]]'),
    reference text NOT NULL CHECK (reference ~ '[^[:space:]]'),
    UNIQUE (source, reference),
    customer text NOT NULL CHECK (customer ~ '[^[:space:]]'),
    activity text NOT NULL CHECK (activity ~ '[^[:space:]]'),
    issue_date date NOT NULL,
    due_date date NOT NULL CHECK (due_date >= issue_date),
    lines invoice_line[] NOT NULL CHECK (cardinality(lines) > 0),
    net numeric NOT NULL CHECK (net >= 0),
    vat numeric NOT NULL CHECK (vat >= 0),
    gross numeric NOT NULL CHECK (gross > 0 AND gross < 'Infinity' AND gross = net + vat)
);
