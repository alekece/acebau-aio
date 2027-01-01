CREATE TYPE stock_operation AS ENUM ('count');

CREATE TABLE stock_movements (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    occurred_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    environment_id bigint NOT NULL,
    environment_name text NOT NULL,
    reference stock_reference NOT NULL,
    operation stock_operation NOT NULL,
    name text NOT NULL,
    sku text,
    unit material_unit NOT NULL,
    previous numeric CHECK (previous >= 0),
    balance numeric NOT NULL CHECK (balance >= 0),
    note text,
    FOREIGN KEY (environment_id, reference) REFERENCES stock_balances
);

CREATE INDEX stock_movements_history ON stock_movements (environment_id, reference, id DESC);
