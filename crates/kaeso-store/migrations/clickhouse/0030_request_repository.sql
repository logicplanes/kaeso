ALTER TABLE request_log ADD COLUMN IF NOT EXISTS repository LowCardinality(String) DEFAULT '';
ALTER TABLE request_log ADD COLUMN IF NOT EXISTS branch String DEFAULT '';
