-- Gateways of 0.7.4 and earlier read and write `limits.catalogue_model_id`, which 20261130100000 dropped, so
-- while a rolling update still ran one, it refused every request of a project with limits. The column is back
-- for them and follows the scope: empty for a limit without one, the model of a scope of exactly one catalogue
-- model, and the limit's own id for any other scope, which matches no model, so they leave such a limit
-- unchecked instead of counting every model against it.
ALTER TABLE limits ADD COLUMN catalogue_model_id uuid;

CREATE FUNCTION limits_model_for_earlier_gateways(l uuid, is_scoped boolean) RETURNS uuid
    LANGUAGE sql STABLE AS $$
    SELECT CASE
        WHEN NOT is_scoped THEN NULL
        WHEN count(*) = 1 AND count(s.catalogue_model_id) = 1 THEN (array_agg(s.catalogue_model_id))[1]
        ELSE l
    END
    FROM limit_scopes s WHERE s.limit_id = l
$$;

UPDATE limits SET catalogue_model_id = limits_model_for_earlier_gateways(id, scoped) WHERE scoped;

CREATE FUNCTION limit_scopes_for_earlier_gateways() RETURNS trigger
    LANGUAGE plpgsql AS $$
DECLARE
    changed uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.limit_id ELSE NEW.limit_id END;
BEGIN
    UPDATE limits l SET catalogue_model_id = limits_model_for_earlier_gateways(l.id, l.scoped)
        WHERE l.id = changed
          AND l.catalogue_model_id IS DISTINCT FROM limits_model_for_earlier_gateways(l.id, l.scoped);
    RETURN NULL;
END
$$;

CREATE TRIGGER limit_scopes_for_earlier_gateways
    AFTER INSERT OR UPDATE OR DELETE ON limit_scopes
    FOR EACH ROW EXECUTE FUNCTION limit_scopes_for_earlier_gateways();

-- Kaeso sets `scoped` before it adds a scope's entries and clears it before it removes the last one.
CREATE FUNCTION limits_scoped_for_earlier_gateways() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    NEW.catalogue_model_id := limits_model_for_earlier_gateways(NEW.id, NEW.scoped);
    RETURN NEW;
END
$$;

CREATE TRIGGER limits_scoped_for_earlier_gateways
    BEFORE UPDATE OF scoped ON limits
    FOR EACH ROW EXECUTE FUNCTION limits_scoped_for_earlier_gateways();

-- A limit an earlier gateway adds for one model arrives with the column set and `scoped` off.
CREATE FUNCTION limits_added_by_earlier_gateways() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    UPDATE limits SET scoped = true WHERE id = NEW.id;
    INSERT INTO limit_scopes (limit_id, catalogue_model_id) VALUES (NEW.id, NEW.catalogue_model_id)
        ON CONFLICT DO NOTHING;
    RETURN NULL;
END
$$;

CREATE TRIGGER limits_added_by_earlier_gateways
    AFTER INSERT ON limits
    FOR EACH ROW WHEN (NEW.catalogue_model_id IS NOT NULL AND NOT NEW.scoped)
    EXECUTE FUNCTION limits_added_by_earlier_gateways();
