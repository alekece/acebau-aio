ALTER TYPE stock_operation ADD VALUE 'receipt';
ALTER TYPE stock_operation ADD VALUE 'withdraw';
ALTER TYPE stock_operation ADD VALUE 'reserve';
ALTER TYPE stock_operation ADD VALUE 'release';
ALTER TYPE stock_operation ADD VALUE 'transfer';
ALTER TYPE stock_operation ADD VALUE 'reset';

ALTER TABLE stock_balances
    ADD COLUMN reserved numeric NOT NULL DEFAULT 0,
    ADD CHECK (reserved >= 0 AND reserved <= coalesce(physical, 0)),
    ADD CHECK (unit <> 'piece' OR reserved = trunc(reserved));

ALTER TABLE stock_movements
    ADD COLUMN quantity numeric CHECK (quantity >= 0),
    ADD COLUMN lot_cost numeric CHECK (lot_cost >= 0),
    ADD COLUMN other_environment_name text;

-- A count's quantity is its resulting balance, including counts made before other operations existed.
CREATE VIEW stock_movement_history AS
SELECT m.*, previous::text AS prior, balance::text AS physical, coalesce(quantity, balance) AS amount
FROM stock_movements m;
