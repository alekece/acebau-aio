-- Keep every former default for recovery, including those of versions without variants.
ALTER TABLE product_versions RENAME COLUMN price TO legacy_price;
ALTER TABLE product_versions ALTER COLUMN legacy_price DROP NOT NULL;

-- Only inherited prices need copying. An archived variant keeps its price too.
UPDATE product_variants AS variant
SET price = version.legacy_price
FROM product_versions AS version
WHERE variant.product_version_id = version.id AND variant.price IS NULL;
