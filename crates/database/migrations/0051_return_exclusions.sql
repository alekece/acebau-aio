-- Excluding a purchase from one proposal leaves the purchase register intact.
ALTER TABLE monthly_returns ADD COLUMN excluded_purchases bigint[] NOT NULL DEFAULT '{}'
    CHECK (authority = 'tva' OR cardinality(excluded_purchases) = 0);

CREATE OR REPLACE VIEW declarations AS
SELECT b.*, r.urssaf_charges, r.excluded_purchases
FROM declaration_balances b JOIN monthly_returns r USING (id);
