CREATE TYPE credit_note AS (reference text, issue_date date, net numeric, vat numeric, gross numeric);

CREATE TABLE credit_notes (
    invoice_id bigint NOT NULL REFERENCES issued_invoices,
    reference text NOT NULL CHECK (reference ~ '[^[:space:]]'),
    PRIMARY KEY (invoice_id, reference),
    issue_date date NOT NULL,
    net numeric NOT NULL CHECK (net >= 0),
    vat numeric NOT NULL CHECK (vat >= 0),
    gross numeric NOT NULL CHECK (gross > 0 AND gross < 'Infinity' AND gross = net + vat)
);
