-- A project's prompt library: named prompts, numbered versions that never change, and labels
-- that point at one version each. Model requests name a prompt with the `kaeso-prompt` header or
-- OpenAI Responses' `prompt` field, and Kaeso fills its version in before anything else.
CREATE TABLE prompts (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    project_id uuid NOT NULL,
    name text NOT NULL CHECK (length(name) <= 64 AND name ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),
    description text NOT NULL DEFAULT '' CHECK (length(description) <= 300),
    created_by uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    archived_at timestamptz,
    CONSTRAINT prompts_project_org
        FOREIGN KEY (project_id, org_id) REFERENCES projects (id, org_id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX prompts_name ON prompts (project_id, name) WHERE archived_at IS NULL;
CREATE INDEX prompts_project ON prompts (project_id, id);

-- `created_by` has no foreign key: deleting a user would set it to NULL, which is an update.
CREATE TABLE prompt_versions (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    project_id uuid NOT NULL,
    prompt_id uuid NOT NULL REFERENCES prompts (id) ON DELETE CASCADE,
    version integer NOT NULL CHECK (version >= 1),
    messages jsonb NOT NULL CHECK (jsonb_typeof(messages) = 'array'),
    variables jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(variables) = 'array'),
    settings jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(settings) = 'object'),
    note text NOT NULL DEFAULT '' CHECK (length(note) <= 300),
    created_by uuid,
    created_at timestamptz NOT NULL,
    UNIQUE (prompt_id, version)
);

CREATE FUNCTION prompt_versions_never_change() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'prompt versions never change; add a new version instead';
END;
$$;

CREATE TRIGGER prompt_versions_never_change
    BEFORE UPDATE ON prompt_versions
    FOR EACH ROW EXECUTE FUNCTION prompt_versions_never_change();

-- `latest` is no row: it always means the highest version.
CREATE TABLE prompt_labels (
    prompt_id uuid NOT NULL REFERENCES prompts (id) ON DELETE CASCADE,
    label text NOT NULL
        CHECK (length(label) <= 36 AND label ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND label <> 'latest'),
    version_id uuid NOT NULL REFERENCES prompt_versions (id) ON DELETE CASCADE,
    updated_by uuid REFERENCES users (id) ON DELETE SET NULL,
    updated_at timestamptz NOT NULL,
    PRIMARY KEY (prompt_id, label)
);
