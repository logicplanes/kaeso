-- A token that names no project finds its entry by issuer and audience.
CREATE INDEX api_keys_oidc_issuer ON api_keys (oidc_issuer, oidc_audience) WHERE oidc_issuer IS NOT NULL;
