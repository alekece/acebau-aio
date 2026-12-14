-- How a version of a printed piece prints on a machine model with a nozzle diameter: the printing time and filament
-- mass of one piece, the most pieces a plate holds and a quality rating from 1 to 5. A version has one profile per
-- machine model and nozzle diameter. Deleting the version or the machine model deletes its profiles.
CREATE TABLE print_profiles (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    printed_piece_version_id bigint NOT NULL REFERENCES printed_piece_versions ON DELETE CASCADE,
    machine_model_id bigint NOT NULL REFERENCES machine_models ON DELETE CASCADE,
    nozzle_diameter numeric NOT NULL CHECK (nozzle_diameter > 0),
    printing_time numeric NOT NULL CHECK (printing_time > 0),
    filament_mass numeric NOT NULL CHECK (filament_mass > 0),
    pieces_per_plate integer NOT NULL CHECK (pieces_per_plate > 0),
    quality smallint NOT NULL CHECK (quality BETWEEN 1 AND 5),
    CONSTRAINT print_profiles_machine_model_nozzle_key
        UNIQUE (printed_piece_version_id, machine_model_id, nozzle_diameter)
);

CREATE INDEX print_profiles_machine_model_id ON print_profiles (machine_model_id);
