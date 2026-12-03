-- A project's datasets: test cases kept for evals. An item is a request in OpenAI Chat Completions
-- form without its model, with what a good reply holds, made by hand, uploaded or copied from a
-- logged request.
CREATE TABLE datasets (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    project_id uuid NOT NULL,
    name text NOT NULL CHECK (length(name) BETWEEN 1 AND 100),
    description text NOT NULL DEFAULT '' CHECK (length(description) <= 300),
    item_count integer NOT NULL DEFAULT 0 CHECK (item_count >= 0),
    created_by uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    archived_at timestamptz,
    CONSTRAINT datasets_project_org
        FOREIGN KEY (project_id, org_id) REFERENCES projects (id, org_id) ON DELETE CASCADE
);

CREATE INDEX datasets_project ON datasets (project_id, id);

CREATE TABLE dataset_items (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    project_id uuid NOT NULL,
    dataset_id uuid NOT NULL REFERENCES datasets (id) ON DELETE CASCADE,
    input jsonb NOT NULL CHECK (jsonb_typeof(input) = 'object'),
    expected jsonb,
    variables jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(variables) = 'object'),
    metadata jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(metadata) = 'object'),
    source_request_id uuid,
    bytes integer NOT NULL CHECK (bytes >= 0),
    created_by uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);

CREATE INDEX dataset_items_dataset ON dataset_items (dataset_id, id);
