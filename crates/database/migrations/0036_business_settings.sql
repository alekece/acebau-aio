CREATE TABLE business_settings (
    id boolean PRIMARY KEY DEFAULT true CHECK (id),
    business_start date,
    vat_exempt boolean NOT NULL,
    vat_start date,
    CHECK (NOT vat_exempt OR vat_start IS NULL)
);
