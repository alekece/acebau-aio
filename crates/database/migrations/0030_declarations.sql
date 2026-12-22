CREATE TYPE authority AS ENUM ('tva', 'urssaf');
CREATE TYPE declared_figure AS (field text, amount numeric);
CREATE TYPE declaration_status AS ENUM (
    'preparing', 'payment_due', 'paid', 'zero_due', 'credit_pending', 'credit_received'
);

CREATE TABLE monthly_returns (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    period date NOT NULL CHECK (period >= date '0001-01-01' AND extract(day FROM period) = 1),
    authority authority NOT NULL,
    UNIQUE (period, authority),
    filing_date date CHECK (filing_date >= period),
    amount numeric CHECK (amount > '-Infinity' AND amount < 'Infinity' AND (amount >= 0 OR authority = 'tva')),
    figures declared_figure[],
    receipt_entries bigint[],
    purchase_entries bigint[],
    CHECK ((filing_date IS NULL) = (amount IS NULL)),
    CHECK ((filing_date IS NULL) = (figures IS NULL)),
    CHECK ((filing_date IS NULL) = (receipt_entries IS NULL)),
    CHECK ((filing_date IS NULL) = (purchase_entries IS NULL)),
    payment_date date CHECK (payment_date IS NULL OR (amount IS NOT NULL AND amount > 0 AND payment_date >= filing_date)),
    credit_date date CHECK (credit_date IS NULL OR (amount IS NOT NULL AND amount < 0 AND credit_date >= filing_date))
);

CREATE VIEW declarations AS
SELECT r.*,
    (CASE WHEN filing_date IS NULL THEN 'preparing'
          WHEN payment_date IS NOT NULL THEN 'paid'
          WHEN credit_date IS NOT NULL THEN 'credit_received'
          WHEN amount = 0 THEN 'zero_due'
          WHEN amount < 0 THEN 'credit_pending'
          ELSE 'payment_due' END)::declaration_status AS status,
    ARRAY(SELECT file_id FROM financial_documents WHERE record_id = r.id AND purpose = 'filing_receipt'
          ORDER BY file_id DESC) AS filing_receipt_ids,
    ARRAY(SELECT file_id FROM financial_documents WHERE record_id = r.id AND purpose = 'payment_proof'
          ORDER BY file_id DESC) AS payment_proof_ids
FROM monthly_returns r;

CREATE VIEW declaration_sources AS
SELECT r.id,
    ARRAY(SELECT entry_id FROM receipts
          WHERE date_trunc('month', CASE r.authority WHEN 'tva' THEN coalesce(vat_date, collection_date)
                                         ELSE collection_date END::timestamp) = r.period
          ORDER BY id) AS receipt_entries,
    ARRAY(SELECT entry_id FROM purchases WHERE r.authority = 'tva' AND deduction_month = r.period
          ORDER BY id) AS purchase_entries
FROM monthly_returns r;
