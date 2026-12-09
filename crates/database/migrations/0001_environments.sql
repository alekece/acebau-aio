-- Places machines run in. Quantities are exact, each in its type's unit: electricity_price in €/kWh,
-- usage as a share of 1, fixed_costs in €/year and labour_rate in €/h, all excluding VAT.
CREATE TABLE environments (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL UNIQUE,
    electricity_price numeric NOT NULL CHECK (electricity_price >= 0),
    usage numeric NOT NULL CHECK (usage > 0 AND usage <= 1),
    fixed_costs numeric CHECK (fixed_costs >= 0),
    labour_rate numeric NOT NULL CHECK (labour_rate >= 0)
);
