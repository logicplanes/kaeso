-- When the provider began to refuse the key as wrong or revoked; null while it works.
ALTER TABLE provider_credentials ADD COLUMN refused_at timestamptz;
