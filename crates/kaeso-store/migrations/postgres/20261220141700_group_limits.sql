-- An organization's limit can count one of its groups: its members together, or with
-- `each_member` each of them on their own. Gateways of earlier releases read an organization's
-- limits with `level = 'org'` only, so they leave a group's limit unchecked rather than misread it.
ALTER TABLE limits
    ADD COLUMN group_id uuid,
    ADD COLUMN each_member boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT limits_group FOREIGN KEY (org_id, group_id) REFERENCES org_groups (org_id, id) ON DELETE CASCADE,
    DROP CONSTRAINT limits_level_check,
    ADD CONSTRAINT limits_level_check CHECK (level IN ('org', 'project', 'member', 'key', 'group')),
    DROP CONSTRAINT limits_subject,
    ADD CONSTRAINT limits_subject CHECK (
        (level = 'org' AND project_id IS NULL AND num_nonnulls(user_id, service_account_id, api_key_id) = 0)
        OR (level = 'project' AND project_id IS NOT NULL AND num_nonnulls(user_id, service_account_id, api_key_id) = 0)
        OR (level = 'member' AND project_id IS NOT NULL AND num_nonnulls(user_id, service_account_id) = 1
            AND api_key_id IS NULL)
        OR (level = 'key' AND project_id IS NOT NULL AND api_key_id IS NOT NULL
            AND num_nonnulls(user_id, service_account_id) = 0)
        OR (level = 'group' AND project_id IS NULL AND num_nonnulls(user_id, service_account_id, api_key_id) = 0)
    ),
    ADD CONSTRAINT limits_group_subject CHECK ((level = 'group') = (group_id IS NOT NULL)),
    ADD CONSTRAINT limits_each_member_group CHECK (NOT each_member OR level = 'group'),
    DROP CONSTRAINT limits_projects_named_org,
    ADD CONSTRAINT limits_projects_named_org CHECK (NOT projects_named OR level IN ('org', 'group'));

CREATE INDEX limits_org_groups ON limits (org_id) WHERE level = 'group';
CREATE INDEX limits_by_group ON limits (group_id) WHERE group_id IS NOT NULL;
