ALTER TABLE bank_movements
    ADD COLUMN payout_id text UNIQUE,
    ADD COLUMN payout_order text,
    ADD COLUMN payout_date date,
    ADD COLUMN payout_gross numeric,
    ADD COLUMN payout_fee numeric,
    ADD CHECK (num_nonnulls(payout_id, payout_order, payout_date, payout_gross, payout_fee) IN (0, 5)),
    ADD CHECK (payout_id IS NULL OR (
        currency = 'EUR' AND amount > 0 AND payout_date <= booked_on
        AND payout_fee >= 0 AND payout_gross = amount + payout_fee
        AND num_nonnulls(purchase_id, category, declaration_id) = 0
    ));
