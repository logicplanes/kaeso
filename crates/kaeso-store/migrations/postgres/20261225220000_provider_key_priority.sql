-- Within a project's pool, keys with a lower priority are tried first; weights share callers only
-- among keys of the same priority, so every pool from before keeps its draw.
ALTER TABLE project_provider_keys
    ADD COLUMN priority smallint NOT NULL DEFAULT 1 CHECK (priority BETWEEN 1 AND 100);
