ALTER TABLE settings
    ADD COLUMN minor_defect_discount smallint NOT NULL DEFAULT 10 CHECK (minor_defect_discount BETWEEN 0 AND 100),
    ADD COLUMN moderate_defect_discount smallint NOT NULL DEFAULT 20 CHECK (moderate_defect_discount BETWEEN 0 AND 100),
    ADD COLUMN major_defect_discount smallint NOT NULL DEFAULT 30 CHECK (major_defect_discount BETWEEN 0 AND 100);

CREATE TYPE defect_severity AS ENUM ('minor', 'moderate', 'major');
ALTER TYPE stock_operation ADD VALUE 'defect_reported';
ALTER TYPE stock_operation ADD VALUE 'defect_updated';
ALTER TYPE stock_operation ADD VALUE 'defect_removed';
ALTER TYPE stock_operation ADD VALUE 'sale';

CREATE SEQUENCE stock_defect_ids;
ALTER TABLE stock_movements
    ADD COLUMN defect_id bigint,
    ADD COLUMN severity defect_severity,
    ADD CHECK ((defect_id IS NULL) = (severity IS NULL)),
    ADD CHECK (defect_id IS NULL OR ((reference).kind = 'product_variant' AND quantity = 1
        AND note IS NOT NULL AND char_length(note) <= 1024));

CREATE INDEX stock_defect_history ON stock_movements (environment_id, reference, defect_id, id DESC)
    WHERE defect_id IS NOT NULL;

CREATE OR REPLACE VIEW stock_movement_history AS
SELECT m.id, m.occurred_at, m.environment_id, m.environment_name, m.reference, m.operation, m.name, m.sku,
       m.unit, m.previous, m.balance, m.note, m.quantity, m.lot_cost, m.other_environment_name,
       previous::text AS prior, balance::text AS physical, coalesce(quantity, balance) AS amount,
       defect_id, severity
FROM stock_movements m;
