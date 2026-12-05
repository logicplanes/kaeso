ALTER TABLE request_log ADD COLUMN IF NOT EXISTS client_session_id String DEFAULT '';
ALTER TABLE request_log ADD COLUMN IF NOT EXISTS client_prompt_id String DEFAULT '';
ALTER TABLE request_log ADD COLUMN IF NOT EXISTS client_agent_id String DEFAULT '';
ALTER TABLE request_log ADD COLUMN IF NOT EXISTS client_parent_agent_id String DEFAULT '';
ALTER TABLE request_log ADD COLUMN IF NOT EXISTS client_agent_type LowCardinality(String) DEFAULT '';
ALTER TABLE request_log ADD COLUMN IF NOT EXISTS client_request_class LowCardinality(String) DEFAULT '';
ALTER TABLE request_log ADD INDEX IF NOT EXISTS request_log_client_session_id client_session_id TYPE bloom_filter GRANULARITY 4;
