ALTER TABLE filaments DROP CONSTRAINT filaments_shade_check;
ALTER TABLE filaments ADD CONSTRAINT filaments_shade_check CHECK (
    shade ~ '^#[0-9a-f]{6}$'
    OR shade ~ '^linear-gradient\(to (right|bottom right)(, #[0-9a-f]{6}){2,4}\)$'
);
