-- Whether a machine can print; a new machine is available.
CREATE TYPE machine_state AS ENUM ('available', 'maintenance', 'broken');

-- Physical printers, each of a machine model and running in an environment; deleting either deletes its
-- machines. Quantities are exact, each in its type's unit: purchase_price and additional_parts in € excluding VAT,
-- nozzle_diameter in µm and printed_time in seconds.
CREATE TABLE machines (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    nickname text NOT NULL UNIQUE,
    machine_model_id bigint NOT NULL REFERENCES machine_models ON DELETE CASCADE,
    environment_id bigint NOT NULL REFERENCES environments ON DELETE CASCADE,
    purchase_price numeric NOT NULL CHECK (purchase_price >= 0),
    additional_parts numeric CHECK (additional_parts >= 0),
    nozzle_diameter numeric NOT NULL CHECK (nozzle_diameter > 0),
    purchase_date date,
    printed_time numeric NOT NULL CHECK (printed_time >= 0),
    state machine_state NOT NULL DEFAULT 'available'
);

CREATE INDEX machines_machine_model_id ON machines (machine_model_id);
CREATE INDEX machines_environment_id ON machines (environment_id);
