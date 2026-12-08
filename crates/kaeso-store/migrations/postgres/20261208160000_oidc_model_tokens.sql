ALTER TABLE api_keys
    ADD COLUMN oidc_issuer text,
    ADD COLUMN oidc_audience text,
    DROP CONSTRAINT api_keys_check,
    ADD CONSTRAINT api_keys_holder CHECK (
        (oidc_issuer IS NULL AND oidc_audience IS NULL AND
            ((user_id IS NULL) <> (service_account_id IS NULL))) OR
        (oidc_issuer IS NOT NULL AND oidc_audience IS NOT NULL AND
            length(oidc_audience) BETWEEN 1 AND 512 AND
            user_id IS NULL AND service_account_id IS NULL AND
            octet_length(secret_hash) = 16 AND secret_prefix = '' AND secret_last4 = '' AND
            inference AND NOT platform AND NOT tools AND expires_at IS NULL)
    );

CREATE UNIQUE INDEX api_keys_oidc_audience
    ON api_keys (project_id, oidc_audience)
    WHERE oidc_audience IS NOT NULL AND archived_at IS NULL;
