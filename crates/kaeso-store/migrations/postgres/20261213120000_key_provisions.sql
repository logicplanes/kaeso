CREATE TABLE key_provisions (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    project_id uuid NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    issued_by uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name text NOT NULL CHECK (length(name) BETWEEN 1 AND 100),
    request jsonb NOT NULL,
    created_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    claimed_at timestamptz,
    key_id uuid REFERENCES api_keys (id) ON DELETE SET NULL,
    revoked_at timestamptz,
    CHECK (user_id <> issued_by),
    CHECK (claimed_at IS NULL OR revoked_at IS NULL),
    CONSTRAINT key_provisions_project_org
        FOREIGN KEY (project_id, org_id) REFERENCES projects (id, org_id) ON DELETE CASCADE
);

CREATE INDEX key_provisions_project ON key_provisions (project_id, id);
CREATE INDEX key_provisions_user ON key_provisions (user_id, id);
CREATE INDEX key_provisions_issuer ON key_provisions (issued_by);
