-- The networks a key may be used from, per organization, project and key; an empty list allows
-- every address. 50 keeps a cached key small, since the three lists travel with it.
ALTER TABLE organizations
    ADD COLUMN allowed_networks cidr[] NOT NULL DEFAULT '{}'
        CONSTRAINT organizations_allowed_networks_count CHECK (cardinality(allowed_networks) <= 50);

ALTER TABLE projects
    ADD COLUMN allowed_networks cidr[] NOT NULL DEFAULT '{}'
        CONSTRAINT projects_allowed_networks_count CHECK (cardinality(allowed_networks) <= 50);

ALTER TABLE api_keys
    ADD COLUMN allowed_networks cidr[] NOT NULL DEFAULT '{}'
        CONSTRAINT api_keys_allowed_networks_count CHECK (cardinality(allowed_networks) <= 50);

ALTER TABLE org_platform_keys
    ADD COLUMN allowed_networks cidr[] NOT NULL DEFAULT '{}'
        CONSTRAINT org_platform_keys_allowed_networks_count CHECK (cardinality(allowed_networks) <= 50);
