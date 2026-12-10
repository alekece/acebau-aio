-- Printer machine models machines are bought as.
CREATE TABLE machine_models (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    brand text NOT NULL,
    name text NOT NULL,
    power_consumption numeric NOT NULL CHECK (power_consumption > 0),
    average_lifetime numeric NOT NULL CHECK (average_lifetime > 0),
    maintenance_cost numeric CHECK (maintenance_cost >= 0),
    UNIQUE (brand, name)
);
