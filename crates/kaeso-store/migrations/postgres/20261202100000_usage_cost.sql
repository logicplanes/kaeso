-- Whether a reply's usage object says what the request cost (`usage.cost`). On for every project;
-- a project whose apps refuse members their provider's API does not define turns it off.
ALTER TABLE projects ADD COLUMN usage_cost boolean NOT NULL DEFAULT true;
