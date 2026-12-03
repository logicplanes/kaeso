ALTER TABLE request_content ADD COLUMN IF NOT EXISTS prompt_variables String DEFAULT '' CODEC(ZSTD(3));
