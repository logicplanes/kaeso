ALTER TABLE request_log ADD COLUMN IF NOT EXISTS groups Array(LowCardinality(String)) DEFAULT [];
