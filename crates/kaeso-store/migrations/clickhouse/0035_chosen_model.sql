ALTER TABLE request_log ADD COLUMN IF NOT EXISTS chosen_model String DEFAULT '';
