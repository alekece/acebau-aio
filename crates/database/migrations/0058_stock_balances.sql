CREATE TYPE stock_kind AS ENUM ('filament', 'material', 'printed_piece', 'product_variant');
CREATE TYPE stock_reference AS (kind stock_kind, id bigint, filament_id bigint);

-- The workshop and catalogue identifiers are historical facts. The account remains with its movements
-- when the workshop or reference disappears from the catalogue.
CREATE TABLE stock_balances (
    environment_id bigint NOT NULL,
    reference stock_reference NOT NULL,
    unit material_unit NOT NULL,
    physical numeric CHECK (physical >= 0),
    bin text CHECK (bin ~ '[^[:space:]]'),
    PRIMARY KEY (environment_id, reference),
    CHECK ((reference).kind IS NOT NULL AND (reference).id IS NOT NULL),
    CHECK (((reference).kind = 'printed_piece') = ((reference).filament_id IS NOT NULL)),
    CHECK (CASE (reference).kind
        WHEN 'filament' THEN unit = 'gram'
        WHEN 'material' THEN true
        ELSE unit = 'piece' END),
    CHECK (unit <> 'piece' OR physical = trunc(physical))
);

CREATE INDEX stock_balances_reference ON stock_balances (reference);
