ALTER TABLE files ADD COLUMN protected boolean NOT NULL DEFAULT false;

CREATE TYPE document_purpose AS ENUM (
    'sales_invoice', 'purchase_evidence', 'bank_statement', 'filing_receipt', 'payment_proof'
);

-- Each replacement has its own library file. Its purpose identifies the kind of record.
CREATE TABLE financial_documents (
    file_id bigint PRIMARY KEY REFERENCES files ON DELETE RESTRICT,
    purpose document_purpose NOT NULL,
    record_id bigint NOT NULL CHECK (record_id > 0)
);

CREATE INDEX financial_documents_history ON financial_documents (purpose, record_id, file_id DESC);
