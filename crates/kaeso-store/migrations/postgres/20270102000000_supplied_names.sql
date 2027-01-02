-- The organization whose identity provider or directory supplied the account's name. Null for a
-- name the person chose.
ALTER TABLE users ADD COLUMN name_org_id uuid;

-- Whether the directory sends this person's name, which then goes before the one single sign-on
-- brings: two sources that differ would change it back and forth.
ALTER TABLE scim_users ADD COLUMN supplies_name boolean NOT NULL DEFAULT false;
