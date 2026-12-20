-- An organization's groups, one identity whichever way a group arrives: pushed by its identity
-- provider through SCIM (`scim`), named by the group claim of a sign-in through its single sign-on
-- (`sso`), or made by hand in Kaeso (`manual`). `external_id` is the identity provider's id for
-- the group, which a sign-in's claim carries; SCIM matches it to `externalId` or, when the
-- provider sends none, to `displayName`.
CREATE TABLE org_groups (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    display_name text NOT NULL CHECK (length(display_name) BETWEEN 1 AND 256),
    external_id text CHECK (length(external_id) BETWEEN 1 AND 256),
    source text NOT NULL CHECK (source IN ('manual', 'sso', 'scim')),
    -- The last SCIM write to the group, or the last sign-in whose claim named it.
    synced_at timestamptz,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    UNIQUE (org_id, id),
    CHECK (source <> 'manual' OR external_id IS NULL)
);

CREATE UNIQUE INDEX org_groups_external ON org_groups (org_id, external_id) WHERE external_id IS NOT NULL;
-- SCIM requires `displayName` to be unique among the groups it manages (RFC 7643 §4.2).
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
-- releases didn't hold `externalId` unique; a repeated one stays on the oldest group only.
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
WHERE EXISTS (SELECT 1 FROM users u WHERE u.id = m.user_id)
ON CONFLICT DO NOTHING;
