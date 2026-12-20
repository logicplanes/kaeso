-- What a group gives its members: an organization role (`project_id` null) and a role in each of
-- some projects. Members hold the union of what their groups and their own memberships give.
CREATE TABLE org_group_roles (
    org_id uuid NOT NULL,
    group_id uuid NOT NULL,
    project_id uuid REFERENCES projects (id) ON DELETE CASCADE,
    preset text NOT NULL,
    role_id uuid REFERENCES org_roles (id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL,
    FOREIGN KEY (org_id, group_id) REFERENCES org_groups (org_id, id) ON DELETE CASCADE,
    CHECK ((preset = 'custom') = (role_id IS NOT NULL)),
    CHECK (CASE WHEN project_id IS NULL
                THEN preset IN ('admin', 'billing', 'developer', 'auditor', 'member', 'custom')
                ELSE preset IN ('admin', 'developer', 'viewer', 'custom') END)
);

CREATE UNIQUE INDEX org_group_roles_org_role ON org_group_roles (group_id) WHERE project_id IS NULL;
CREATE UNIQUE INDEX org_group_roles_project ON org_group_roles (group_id, project_id) WHERE project_id IS NOT NULL;
CREATE INDEX org_group_roles_by_project ON org_group_roles (project_id) WHERE project_id IS NOT NULL;
CREATE INDEX org_group_roles_by_role ON org_group_roles (role_id) WHERE role_id IS NOT NULL;

-- What a member's groups give them, kept on the membership so every check reads it as it reads
-- the membership's own role: the built-in roles, and the rights of the custom roles.
ALTER TABLE org_memberships
    ADD COLUMN group_presets text[] NOT NULL DEFAULT '{}',
    ADD COLUMN group_rights text[] NOT NULL DEFAULT '{}',
    ADD COLUMN group_project_rights text[] NOT NULL DEFAULT '{}';

ALTER TABLE project_memberships
    ADD COLUMN group_presets text[] NOT NULL DEFAULT '{}',
    ADD COLUMN group_rights text[] NOT NULL DEFAULT '{}';

-- A project membership only groups give has no role of its own: `custom` without a role, which
-- every release reads as holding no rights.
ALTER TABLE project_memberships DROP CONSTRAINT project_memberships_role_check;
ALTER TABLE project_memberships ADD CONSTRAINT project_memberships_role_check
    CHECK (preset = 'custom' OR role_id IS NULL);
