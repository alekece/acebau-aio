ALTER TABLE settings ADD COLUMN vat_rate numeric NOT NULL DEFAULT 0.2 CHECK (vat_rate BETWEEN 0 AND 1);

-- A null rate means the entered price excludes VAT, as all existing prices do.
ALTER TABLE product_variants ADD COLUMN included_vat_rate numeric
    CHECK (included_vat_rate IS NULL OR (price IS NOT NULL AND included_vat_rate BETWEEN 0 AND 1));
