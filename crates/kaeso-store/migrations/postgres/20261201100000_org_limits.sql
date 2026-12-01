-- An organization's limit counts across all of its projects or a chosen set, so it has no project.
ALTER TABLE limits
    ALTER COLUMN project_id DROP NOT NULL,
    DROP CONSTRAINT limits_level_check,
    ADD CONSTRAINT limits_level_check CHECK (level IN ('org', 'project', 'member', 'key')),
    DROP CONSTRAINT limits_check,
    ADD CONSTRAINT limits_subject CHECK (
        (level = 'org' AND project_id IS NULL AND num_nonnulls(user_id, service_account_id, api_key_id) = 0)
        OR (level = 'project' AND project_id IS NOT NULL AND num_nonnulls(user_id, service_account_id, api_key_id) = 0)
        OR (level = 'member' AND project_id IS NOT NULL AND num_nonnulls(user_id, service_account_id) = 1
            AND api_key_id IS NULL)
        OR (level = 'key' AND project_id IS NOT NULL AND api_key_id IS NOT NULL
            AND num_nonnulls(user_id, service_account_id) = 0)
    ),
    -- Whether an organization's limit names projects, so a set that lost its projects isn't read
    -- as every project.
    ADD COLUMN projects_named boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT limits_projects_named_org CHECK (NOT projects_named OR level = 'org'),
    ADD CONSTRAINT limits_id_org UNIQUE (id, org_id);

CREATE INDEX limits_org_level ON limits (org_id) WHERE level = 'org';

CREATE TABLE limit_projects (
    limit_id uuid NOT NULL,
    org_id uuid NOT NULL,
    project_id uuid NOT NULL,
    PRIMARY KEY (limit_id, project_id),
    FOREIGN KEY (limit_id, org_id) REFERENCES limits (id, org_id) ON DELETE CASCADE,
    FOREIGN KEY (project_id, org_id) REFERENCES projects (id, org_id) ON DELETE CASCADE
);

CREATE INDEX limit_projects_project ON limit_projects (project_id);

-- Catalogue models belong to one project, so an organization's limit names a provider's model by
-- the id every project's catalogue calls it.
ALTER TABLE limit_scopes
    ADD COLUMN model_id text CHECK (length(model_id) BETWEEN 1 AND 200),
    DROP CONSTRAINT limit_scopes_check,
    ADD CONSTRAINT limit_scopes_entry CHECK (
        (catalogue_model_id IS NOT NULL AND provider IS NULL AND model_id IS NULL)
        OR (catalogue_model_id IS NULL AND provider IS NOT NULL)
    ),
    DROP CONSTRAINT limit_scopes_limit_id_provider_key;

CREATE UNIQUE INDEX limit_scopes_provider_model ON limit_scopes (limit_id, provider, coalesce(model_id, ''))
    WHERE provider IS NOT NULL;

-- An organization's limit has no project: its emptied scope is checked under the organization's
-- limits lock, which its changes take.
CREATE OR REPLACE FUNCTION limits_drop_emptied_scope() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_advisory_xact_lock(hashtextextended(CASE WHEN l.project_id IS NULL
            THEN 'limits-org:' || l.org_id::text ELSE 'limits:' || l.project_id::text END, 0))
        FROM limits l WHERE l.id = OLD.limit_id;
    DELETE FROM limits l
        WHERE l.id = OLD.limit_id
          AND l.scoped
          AND NOT EXISTS (SELECT 1 FROM limit_scopes s WHERE s.limit_id = OLD.limit_id);
    RETURN NULL;
END
$$;
