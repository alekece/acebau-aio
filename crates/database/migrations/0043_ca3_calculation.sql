CREATE TYPE ca3_sales_field AS (
    field text,
    amount text,
    vat text,
    activities ca3_activity[]
);

CREATE TYPE ca3_sale_facts AS (
    sale_date date,
    supply supply,
    service_timing service_vat_timing,
    debit_date date,
    zero_vat_reason zero_vat_reason,
    evidence text
);

CREATE TYPE ca3_sale_issue AS (
    kind text,
    review text
);

CREATE TYPE ca3_sale_input AS (
    source sale_source,
    facts ca3_sale_facts,
    issue ca3_sale_issue,
    receipt_entries bigint[]
);

CREATE TYPE ca3_filing AS (
    id bigint,
    period date,
    filing_date date,
    amount numeric,
    used numeric,
    credit numeric,
    refund numeric,
    carried numeric,
    unallocated_refund_date date
);

CREATE TYPE ca3_estimate AS (
    vat_due text,
    deductible_vat text,
    available_credit numeric,
    balance text
);

CREATE TYPE ca3_calculation AS (
    vat_start date,
    vat_exempt boolean,
    sales ca3_sales_field[],
    purchases ca3_purchase_field[],
    sale_inputs ca3_sale_input[],
    unresolved_sales sale_source[],
    unresolved_purchases bigint[],
    previous ca3_filing,
    estimate ca3_estimate,
    warnings text[]
);

-- A missing calculation on a filed return predates CA3 preparation.
ALTER TABLE monthly_returns ADD COLUMN ca3 ca3_calculation
    CHECK (ca3 IS NOT DISTINCT FROM NULL OR (authority = 'tva' AND filing_date IS NOT NULL));
