-- Printer machine models machines are bought as. Quantities are exact, each in its type's unit: power consumption in W, average lifetime in
-- seconds of printing and maintenance cost in €/year, excluding VAT.
CREATE TABLE machine_models (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    brand text NOT NULL,
    name text NOT NULL,
    power_consumption numeric NOT NULL CHECK (power_consumption > 0),
    average_lifetime numeric NOT NULL CHECK (average_lifetime > 0),
    maintenance_cost numeric CHECK (maintenance_cost >= 0),
    UNIQUE (brand, name)
);
