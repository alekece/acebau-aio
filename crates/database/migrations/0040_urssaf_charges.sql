CREATE TYPE urssaf_charges AS (
    activity text,
    social_contributions numeric,
    training numeric,
    versement_liberatoire numeric
);

CREATE FUNCTION valid_urssaf_charges(charges urssaf_charges[]) RETURNS boolean
LANGUAGE sql IMMUTABLE STRICT AS $$
    SELECT count(*) > 0 AND count(*) = count(DISTINCT ROW(activity))
       AND bool_and((activity IS NULL OR activity ~ '[^[:space:]]')
                    AND num_nonnulls(social_contributions, training, versement_liberatoire) > 0
                    AND least(social_contributions, training, versement_liberatoire) >= 0
                    AND greatest(social_contributions, training, versement_liberatoire) < 'Infinity')
    FROM unnest(charges)
$$;

ALTER TABLE monthly_returns ADD COLUMN urssaf_charges urssaf_charges[]
    CHECK (urssaf_charges IS NULL OR
           (authority = 'urssaf' AND filing_date IS NOT NULL AND valid_urssaf_charges(urssaf_charges)));

ALTER VIEW declarations RENAME TO declaration_balances;

CREATE VIEW declarations AS
SELECT b.*, r.urssaf_charges
FROM declaration_balances b JOIN monthly_returns r USING (id);
