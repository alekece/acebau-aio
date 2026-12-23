CREATE TYPE bank_category AS ENUM ('ignored', 'reserve_transfer', 'owner_withdrawal', 'owner_contribution');

ALTER TABLE bank_movements
    ADD COLUMN id bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    ADD COLUMN receipt_id bigint UNIQUE REFERENCES receipt_entries(initial_id) ON DELETE SET NULL,
    ADD COLUMN purchase_id bigint UNIQUE REFERENCES purchase_entries(initial_id) ON DELETE SET NULL,
    ADD COLUMN declaration_id bigint UNIQUE REFERENCES monthly_returns ON DELETE SET NULL,
    ADD COLUMN category bank_category,
    ADD CHECK (num_nonnulls(receipt_id, purchase_id, declaration_id, category) <= 1),
    ADD CHECK (receipt_id IS NULL OR (currency = 'EUR' AND amount > 0)),
    ADD CHECK (purchase_id IS NULL OR (currency = 'EUR' AND amount < 0)),
    ADD CHECK (declaration_id IS NULL OR (currency = 'EUR' AND amount <> 0)),
    ADD CHECK (category <> 'owner_withdrawal' OR amount < 0),
    ADD CHECK (category <> 'owner_contribution' OR amount > 0);
