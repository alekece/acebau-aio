CREATE TABLE bank_movements (
    file_id bigint NOT NULL,
    page int NOT NULL CHECK (page > 0),
    row_number int NOT NULL CHECK (row_number > 0),
    iban text NOT NULL,
    currency text NOT NULL,
    booked_on date NOT NULL,
    position int NOT NULL CHECK (position > 0),
    description text NOT NULL,
    amount numeric NOT NULL,
    fee numeric CHECK (fee >= 0),
    balance numeric NOT NULL,
    PRIMARY KEY (file_id, page, row_number),
    FOREIGN KEY (file_id, iban, currency) REFERENCES bank_statements,
    UNIQUE (iban, currency, booked_on, position)
);
