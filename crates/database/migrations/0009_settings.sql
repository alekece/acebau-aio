-- Which of a variant's manufacturing costs is shown: at best price or at best quality.
CREATE TYPE shown_cost AS ENUM ('best_price', 'best_quality');

-- The units fields open in.
CREATE TYPE preferred_length_unit AS ENUM ('mm', 'cm', 'm');
CREATE TYPE preferred_mass_unit AS ENUM ('g', 'kg');
CREATE TYPE preferred_power_unit AS ENUM ('W', 'kW');
CREATE TYPE preferred_duration_unit AS ENUM ('min', 'h');

-- The shared settings, in a single row stored once they are first set; until then, every setting keeps its default.
CREATE TABLE settings (
    id boolean PRIMARY KEY DEFAULT true CHECK (id),
    shown_cost shown_cost NOT NULL,
    loss_rate numeric NOT NULL CHECK (loss_rate >= 0),
    overhead_rate numeric NOT NULL CHECK (overhead_rate >= 0),
    direct_target_margin numeric NOT NULL CHECK (direct_target_margin >= 0 AND direct_target_margin <= 1),
    reseller_target_margin numeric NOT NULL CHECK (reseller_target_margin >= 0 AND reseller_target_margin <= 1),
    lifetime_warning numeric NOT NULL CHECK (lifetime_warning > 0 AND lifetime_warning <= 1),
    list_rows_per_page integer NOT NULL CHECK (list_rows_per_page > 0),
    table_rows_per_page integer NOT NULL CHECK (table_rows_per_page > 0),
    length_unit preferred_length_unit NOT NULL,
    mass_unit preferred_mass_unit NOT NULL,
    power_unit preferred_power_unit NOT NULL,
    duration_unit preferred_duration_unit NOT NULL,
    sku_pattern text NOT NULL
);
