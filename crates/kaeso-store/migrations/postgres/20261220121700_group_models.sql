-- The models a group lets its members use in a project it gives a role in: null for every model
-- the project offers.
ALTER TABLE org_group_roles ADD COLUMN models uuid[];
ALTER TABLE org_group_roles ADD CONSTRAINT org_group_roles_models_check
    CHECK (models IS NULL OR project_id IS NOT NULL);

-- What a membership's groups let it use there, kept beside what they give: the union of their
-- lists, null when a group gives every model. It narrows only a membership with no role of its
-- own; the membership's own model list narrows it further.
ALTER TABLE project_memberships ADD COLUMN group_models uuid[];

