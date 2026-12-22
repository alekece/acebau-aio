-- An original collection and its successive corrections share the original's identifier.
CREATE TABLE receipt_entries (
    entry_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    original_id bigint,
    initial_id bigint GENERATED ALWAYS AS (CASE WHEN original_id IS NULL THEN entry_id END) STORED UNIQUE,
    FOREIGN KEY (original_id) REFERENCES receipt_entries(initial_id),
    id bigint GENERATED ALWAYS AS (coalesce(original_id, entry_id)) STORED,
    recorded_on date NOT NULL DEFAULT current_date,
    reason text CHECK (reason ~ '[^[:space:]]'),
    CHECK ((original_id IS NULL) = (reason IS NULL)),
    collection_date date NOT NULL,
    issue_date date,
    vat_date date,
    customer text NOT NULL CHECK (customer ~ '[^[:space:]]'),
    reference text CHECK (reference ~ '[^[:space:]]'),
    origin text NOT NULL CHECK (origin ~ '[^[:space:]]'),
    nature text NOT NULL CHECK (nature ~ '[^[:space:]]'),
    activity text NOT NULL CHECK (activity ~ '[^[:space:]]'),
    payment_method text NOT NULL CHECK (payment_method ~ '[^[:space:]]'),
    net numeric NOT NULL CHECK (net >= 0),
    vat numeric NOT NULL CHECK (vat >= 0),
    gross numeric NOT NULL CHECK (gross > 0 AND gross < 'Infinity' AND gross = net + vat)
);

CREATE INDEX receipt_entries_latest ON receipt_entries (id, entry_id DESC);

CREATE VIEW receipts AS
SELECT DISTINCT ON (id) * FROM receipt_entries ORDER BY id, entry_id DESC;
