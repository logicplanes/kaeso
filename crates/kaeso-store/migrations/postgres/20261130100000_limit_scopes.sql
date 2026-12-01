-- A limit counts every request, or only those served by one of the models or providers its
-- scope names. `scoped` says which, so a scope emptied by its last model leaving the catalogue
-- isn't read as every request.
CREATE TABLE limit_scopes (
    limit_id uuid NOT NULL REFERENCES limits (id) ON DELETE CASCADE,
    catalogue_model_id uuid REFERENCES catalogue_models (id) ON DELETE CASCADE,
    provider text CHECK (provider ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(provider) <= 40),
    CHECK (num_nonnulls(catalogue_model_id, provider) = 1),
    UNIQUE (limit_id, catalogue_model_id),
    UNIQUE (limit_id, provider)
);

CREATE INDEX limit_scopes_model ON limit_scopes (catalogue_model_id) WHERE catalogue_model_id IS NOT NULL;
CREATE INDEX limit_scopes_provider ON limit_scopes (provider) WHERE provider IS NOT NULL;

ALTER TABLE limits ADD COLUMN scoped boolean NOT NULL DEFAULT false;

INSERT INTO limit_scopes (limit_id, catalogue_model_id)
    SELECT id, catalogue_model_id FROM limits WHERE catalogue_model_id IS NOT NULL;
UPDATE limits SET scoped = true WHERE catalogue_model_id IS NOT NULL;

-- Several limits of one kind and period may now differ only by scope; Kaeso refuses a second
-- limit with the same scope while it holds the project's limits lock.
ALTER TABLE limits
    DROP CONSTRAINT limits_project_id_level_user_id_service_account_id_api_key__key,
    DROP CONSTRAINT limits_tool_calls_for_every_tool,
    DROP COLUMN catalogue_model_id;

-- As a model scope's limit went with its model before, a limit goes once the catalogue loses
-- the last model it names. Kaeso changes a scope by adding entries before removing others, and
-- clears `scoped` before removing the last one, so its own changes never trip this.
-- Two transactions that each remove one of a limit's last two entries would each still see the
-- other's; the project's limits lock, which Kaeso's own changes take too, makes the second wait,
-- and the check after it is a new statement, so it sees the first one's removal.
CREATE FUNCTION limits_drop_emptied_scope() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_advisory_xact_lock(hashtextextended('limits:' || l.project_id::text, 0))
        FROM limits l WHERE l.id = OLD.limit_id;
    DELETE FROM limits l
        WHERE l.id = OLD.limit_id
          AND l.scoped
          AND NOT EXISTS (SELECT 1 FROM limit_scopes s WHERE s.limit_id = OLD.limit_id);
    RETURN NULL;
END
$$;

CREATE TRIGGER limit_scopes_emptied
    AFTER DELETE ON limit_scopes
    FOR EACH ROW EXECUTE FUNCTION limits_drop_emptied_scope();
