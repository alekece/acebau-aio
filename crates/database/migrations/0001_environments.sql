-- Places machines run in. Quantities are exact, each in its type's unit: electricity_price in €/kWh,
-- utilization as a share of 1, fixed_costs in €/year and labour_rate in €/h, all excluding VAT.
CREATE TABLE environments (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL UNIQUE CHECK (
        btrim(name, U&'\0009\000A\000B\000C\000D\0020\0085\00A0\1680\2000\2001\2002\2003\2004\2005\2006\2007\2008\2009\200A\2028\2029\202F\205F\3000') <> ''
    ),
    electricity_price numeric NOT NULL CHECK (electricity_price >= 0),
    utilization numeric NOT NULL CHECK (utilization > 0 AND utilization <= 1),
    fixed_costs numeric CHECK (fixed_costs >= 0),
    labour_rate numeric NOT NULL CHECK (labour_rate >= 0)
);
