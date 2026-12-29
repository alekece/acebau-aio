-- A retry of one draft is distinct from two identical supplier payments.
ALTER TABLE purchase_entries ADD COLUMN creation_key text UNIQUE
    CHECK (creation_key IS NULL OR (original_id IS NULL AND creation_key ~ '[^[:space:]]'));

-- A known exemption or earlier purchase rules out an automatic deduction.
CREATE FUNCTION purchase_outside_vat(paid date, issued date) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT FROM business_settings WHERE vat_exempt OR least(paid, issued) < vat_start
    )
$$;
