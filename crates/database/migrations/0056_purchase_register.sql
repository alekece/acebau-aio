-- A date entered later can put a retained amount outside VAT liability.
-- Keep the recorded decision so correcting the date restores the original amount.
CREATE VIEW purchase_register AS
SELECT p.*,
       CASE WHEN vat_status = 'retained' AND outside_vat THEN 'pending'::vat_status
            ELSE vat_status END AS review_status,
       CASE WHEN outside_vat THEN 0 ELSE retained_vat END AS proposed_vat
FROM purchases p
CROSS JOIN LATERAL (SELECT purchase_outside_vat(p.payment_date, p.issue_date) AS outside_vat) liability;
