CREATE TYPE fiscal_category AS ENUM ('bic_goods', 'bic_services', 'bnc_services');

CREATE TABLE activity_categories (
    activity text PRIMARY KEY CHECK (activity ~ '[^[:space:]]'),
    category fiscal_category NOT NULL
);
