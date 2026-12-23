CREATE TYPE activity_turnover AS (
    activity text,
    net text,
    receipt_ids bigint[]
);

-- Returns filed before categories were recorded have no known breakdown.
ALTER TABLE monthly_returns ADD COLUMN activity_categories activity_categories[]
    CHECK (activity_categories IS NULL OR (authority = 'urssaf' AND filing_date IS NOT NULL));

ALTER VIEW declaration_sources RENAME TO declaration_entries;

CREATE VIEW declaration_sources AS
SELECT e.*,
    CASE WHEN r.authority = 'urssaf' THEN ARRAY(
        SELECT a FROM activity_categories a
        WHERE a.activity IN (SELECT activity FROM receipt_entries WHERE entry_id = ANY(e.receipt_entries))
        ORDER BY a.activity
    ) END AS activity_categories
FROM declaration_entries e JOIN monthly_returns r USING (id);
