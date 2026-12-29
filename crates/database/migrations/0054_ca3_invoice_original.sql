-- An instalment can account for only part of the invoice. Preserve its context at filing.
CREATE TYPE ca3_invoice AS (
    reference text,
    customer text,
    net text,
    vat text,
    original_id bigint
);

-- Earlier returns have no recorded original. A later replacement cannot stand in for it.
ALTER TYPE ca3_sale_input ADD ATTRIBUTE invoice ca3_invoice;
