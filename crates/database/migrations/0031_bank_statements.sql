CREATE SEQUENCE bank_statement_ids;

CREATE TABLE bank_statements (
    file_id bigint NOT NULL REFERENCES financial_documents,
    iban text NOT NULL CHECK (iban <> ''),
    currency text NOT NULL CHECK (length(currency) = 3),
    start_date date NOT NULL,
    end_date date NOT NULL CHECK (end_date >= start_date),
    opening numeric NOT NULL,
    closing numeric NOT NULL,
    PRIMARY KEY (file_id, iban, currency)
);

CREATE INDEX bank_statement_periods ON bank_statements (iban, currency, start_date, end_date);
