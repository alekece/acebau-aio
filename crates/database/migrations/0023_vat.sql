ALTER TABLE settings ADD COLUMN vat_rate numeric NOT NULL DEFAULT 0.2 CHECK (vat_rate BETWEEN 0 AND 1);
