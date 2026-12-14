ALTER TABLE api_keys
    ADD COLUMN oidc_clients text[] NOT NULL DEFAULT '{}',
    ADD CONSTRAINT api_keys_oidc_clients CHECK (
        cardinality(oidc_clients) <= 20 AND
        (oidc_audience IS NOT NULL OR oidc_clients = '{}')
    );
