ALTER TYPE builtin_referential ADD VALUE 'sales_channel';
ALTER TYPE builtin_referential ADD VALUE 'payment_method';

ALTER TABLE business_settings ADD COLUMN trade_name text CHECK (trade_name ~ '[^[:space:]]');

CREATE TYPE activity_usage AS (activity text, invoices bigint, purchases bigint, receipts bigint);
