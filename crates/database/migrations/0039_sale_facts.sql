CREATE TYPE sale_source AS (invoice_id bigint, receipt_id bigint);
CREATE TYPE sale_vat AS ENUM ('charged', 'zero', 'mixed');
CREATE TYPE supply AS ENUM ('goods', 'services');
CREATE TYPE service_vat_timing AS ENUM ('collection', 'debits');
CREATE TYPE zero_vat_reason AS ENUM ('intra_community_supply', 'service_outside_france', 'other');

CREATE TABLE sale_facts (
    revision bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    invoice_id bigint REFERENCES issued_invoices,
    receipt_id bigint REFERENCES receipt_entries(initial_id),
    CHECK (num_nonnulls(invoice_id, receipt_id) = 1),
    sale_date date,
    supply supply,
    service_timing service_vat_timing,
    CHECK (service_timing IS NULL OR supply IS NOT DISTINCT FROM 'services'),
    debit_date date CHECK (debit_date IS NULL OR service_timing IS NOT DISTINCT FROM 'debits'),
    zero_vat_reason zero_vat_reason,
    evidence text CHECK (evidence ~ '[^[:space:]]')
);

CREATE INDEX sale_facts_latest ON sale_facts ((ROW(invoice_id, receipt_id)::sale_source), revision DESC);

CREATE VIEW sales AS
SELECT source.id, (CASE WHEN source.vat = 0 THEN 'zero' WHEN source.mixed THEN 'mixed'
                        ELSE 'charged' END)::sale_vat AS vat, facts.sale_date, facts.supply, facts.service_timing,
       facts.debit_date, facts.zero_vat_reason, facts.evidence, coalesce(b.vat_exempt, false) AS vat_exempt, b.vat_start
FROM (
    SELECT ROW(i.id, NULL)::sale_source AS id, i.vat,
           EXISTS (SELECT FROM unnest(i.lines) WHERE net > 0 AND vat = 0) AS mixed
    FROM issued_invoices i
    UNION ALL
    SELECT ROW(NULL, r.id)::sale_source, r.vat, false
    FROM receipts r WHERE NOT EXISTS (SELECT FROM invoice_payments WHERE receipt_id = r.id)
) source
LEFT JOIN LATERAL (
    SELECT * FROM sale_facts WHERE ROW(invoice_id, receipt_id)::sale_source = source.id
    ORDER BY revision DESC LIMIT 1
) facts ON true
LEFT JOIN business_settings b ON true;
