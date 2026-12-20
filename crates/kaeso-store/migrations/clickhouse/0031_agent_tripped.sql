ALTER TABLE request_log ADD COLUMN IF NOT EXISTS agent_rules Array(LowCardinality(String)) DEFAULT [];
ALTER TABLE request_log ADD COLUMN IF NOT EXISTS agent_tripped String DEFAULT '';
