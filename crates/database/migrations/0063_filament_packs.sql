-- Filament prices stay per 1 kg spool. Existing offers can be ordered one spool at a time.
ALTER TABLE offers ADD COLUMN spools_per_pack integer;
UPDATE offers SET spools_per_pack = 1 WHERE filament_id IS NOT NULL;
ALTER TABLE offers ADD CHECK (
    (filament_id IS NULL) = (spools_per_pack IS NULL) AND spools_per_pack > 0
);
