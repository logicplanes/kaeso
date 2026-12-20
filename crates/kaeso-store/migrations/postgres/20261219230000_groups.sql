-- An organization's groups, one identity whichever way a group arrives: pushed by its identity
-- provider through SCIM (`scim`), named by the group claim of a sign-in through its single sign-on
-- (`sso`), or made by hand in Kaeso (`manual`). `external_id` is the identity provider's id for
-- the group: the value a sign-in's claim carries, or SCIM's `externalId`.
CREATE TABLE org_groups (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    display_name text NOT NULL CHECK (length(display_name) BETWEEN 1 AND 256),
    external_id text CHECK (length(external_id) BETWEEN 1 AND 256),
    source text NOT NULL CHECK (source IN ('manual', 'sso', 'scim')),
    synced_at timestamptz,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    UNIQUE (org_id, id),
    CHECK (source <> 'manual' OR external_id IS NULL)
);

CREATE UNIQUE INDEX org_groups_external ON org_groups (org_id, external_id) WHERE external_id IS NOT NULL;
-- Kaeso's SCIM schema declares `displayName` unique among the groups SCIM manages.
CREATE UNIQUE INDEX org_groups_scim_name ON org_groups (org_id, display_name) WHERE source = 'scim';

-- Who is in a group. SCIM keeps the members its provider pushes, members or not; a sign-in sets
-- the person's `sso` groups to its claim; an admin adds members by hand to `manual` groups.
CREATE TABLE org_group_members (
    org_id uuid NOT NULL,
    group_id uuid NOT NULL,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    added_at timestamptz NOT NULL,
    PRIMARY KEY (group_id, user_id),
    FOREIGN KEY (org_id, group_id) REFERENCES org_groups (org_id, id) ON DELETE CASCADE
);

CREATE INDEX org_group_members_user ON org_group_members (org_id, user_id);

-- The groups SCIM pushed so far keep their ids, which the identity provider stores. Earlier
-- releases didn't hold `externalId` unique; a repeated one stays on the oldest group only. They
-- kept any user id the provider sent; only the organization's members and the people its SCIM
-- provisioned come along.
INSERT INTO org_groups (id, org_id, display_name, external_id, source, synced_at, created_at, updated_at)
SELECT id, org_id, display_name,
       CASE WHEN external_id IS NULL OR length(external_id) NOT BETWEEN 1 AND 256
            OR row_number() OVER (PARTITION BY org_id, external_id ORDER BY created_at, id) > 1
            THEN NULL ELSE external_id END,
       'scim', updated_at, created_at, updated_at
FROM scim_groups;

INSERT INTO org_group_members (org_id, group_id, user_id, added_at)
SELECT g.org_id, g.id, m.user_id, g.updated_at
FROM scim_groups g CROSS JOIN LATERAL unnest(g.members) AS m (user_id)
WHERE EXISTS (SELECT 1 FROM org_memberships om WHERE om.org_id = g.org_id AND om.user_id = m.user_id)
   OR EXISTS (SELECT 1 FROM scim_users su WHERE su.org_id = g.org_id AND su.user_id = m.user_id)
ON CONFLICT DO NOTHING;
