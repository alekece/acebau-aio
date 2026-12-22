CREATE TYPE vat_status AS ENUM ('pending', 'excluded', 'retained');
CREATE TYPE vat_box AS ENUM ('19', '20');

CREATE TABLE purchase_entries (
    entry_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    original_id bigint,
    initial_id bigint GENERATED ALWAYS AS (CASE WHEN original_id IS NULL THEN entry_id END) STORED UNIQUE,
    FOREIGN KEY (original_id) REFERENCES purchase_entries(initial_id),
    id bigint GENERATED ALWAYS AS (coalesce(original_id, entry_id)) STORED,
    recorded_on date NOT NULL DEFAULT current_date,
    reason text CHECK (reason ~ '[^[:space:]]'),
    CHECK ((original_id IS NULL) = (reason IS NULL)),
    superseded boolean NOT NULL DEFAULT false,
    previous_evidence_id bigint REFERENCES financial_documents(file_id),
    supplier text NOT NULL CHECK (supplier ~ '[^[:space:]]'),
    reference text NOT NULL CHECK (reference ~ '[^[:space:]]'),
    issue_date date NOT NULL,
    payment_date date NOT NULL,
    activity text CHECK (activity ~ '[^[:space:]]'),
    category text NOT NULL CHECK (category ~ '[^[:space:]]'),
    payment_method text NOT NULL CHECK (payment_method ~ '[^[:space:]]'),
    net numeric NOT NULL CHECK (net >= 0),
    vat numeric NOT NULL CHECK (vat >= 0),
    other_taxes numeric NOT NULL CHECK (other_taxes >= 0),
    gross numeric NOT NULL CHECK (gross > 0 AND gross < 'Infinity' AND gross = net + vat + other_taxes),
    professional_share numeric NOT NULL CHECK (professional_share BETWEEN 0 AND 1),
    supporting_note text CHECK (supporting_note ~ '[^[:space:]]'),
    vat_status vat_status NOT NULL,
    retained_vat numeric NOT NULL CHECK (retained_vat BETWEEN 0 AND vat * professional_share),
    vat_box vat_box,
    original_month date CHECK (extract(day FROM original_month) = 1),
    deduction_month date CHECK (extract(day FROM deduction_month) = 1),
    catch_up_reason text CHECK (catch_up_reason ~ '[^[:space:]]'),
    CHECK ((vat_status = 'retained') = (retained_vat > 0)),
    CHECK ((vat_status = 'retained') = (vat_box IS NOT NULL)),
    CHECK ((vat_status = 'retained') = (deduction_month IS NOT NULL)),
    CHECK (deduction_month IS NULL OR (original_month IS NOT NULL AND deduction_month >= original_month)),
    CHECK ((catch_up_reason IS NOT NULL) = coalesce(deduction_month > original_month, false))
);

CREATE UNIQUE INDEX purchase_current ON purchase_entries (id) WHERE NOT superseded;
CREATE UNIQUE INDEX purchase_invoice ON purchase_entries (lower(trim(supplier)), lower(trim(reference)))
    WHERE NOT superseded;

CREATE VIEW purchases AS
SELECT p.*, ARRAY(SELECT file_id FROM financial_documents WHERE purpose = 'purchase_evidence' AND record_id = p.id
                  ORDER BY file_id DESC) AS evidence_ids
FROM purchase_entries p WHERE NOT superseded;
