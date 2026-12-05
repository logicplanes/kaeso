ALTER TABLE org_oidc
    ADD COLUMN protocol text NOT NULL DEFAULT 'oidc' CHECK (protocol IN ('oidc', 'saml'));

CREATE TABLE org_saml (
    org_id uuid PRIMARY KEY REFERENCES org_oidc (org_id) ON DELETE CASCADE,
    sso_url text NOT NULL,
    certificates text[] NOT NULL CHECK (cardinality(certificates) BETWEEN 1 AND 4),
    metadata_url text,
    metadata_read_at timestamptz,
    metadata_checked_at timestamptz,
    name_id_format text NOT NULL,
    email_attribute text,
    name_attribute text,
    groups_attribute text,
    idp_initiated boolean NOT NULL DEFAULT false,
    CHECK ((metadata_url IS NULL) = (metadata_read_at IS NULL)),
    CHECK ((metadata_url IS NULL) = (metadata_checked_at IS NULL))
);

ALTER TABLE sign_in_tokens DROP CONSTRAINT sign_in_tokens_kind_check;

ALTER TABLE sign_in_tokens ADD CONSTRAINT sign_in_tokens_kind_check CHECK (kind IN (
    'setup', 'magic_link', 'password_reset', 'email_change', 'email_change_cancel',
    'totp_challenge', 'signup', 'oidc_state', 'provider_oauth', 'provider_device', 'mcp_oauth',
    'saml_request', 'saml_answer'
));
