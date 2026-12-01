-- Windows in the organization's time zone with chosen starts, rolling windows, token measures and
-- request budgets.
ALTER TABLE organizations
    ADD COLUMN limits_time_zone text CHECK (length(limits_time_zone) BETWEEN 1 AND 64),
    ADD COLUMN limits_time_zone_changed_at timestamptz;
ALTER TABLE instance_settings ADD COLUMN timezone_changed_at timestamptz;

-- A limit's calendar counters are keyed by when its zone last changed, so a zone that comes back
-- within a window counts afresh instead of resuming a counter that missed the time in between.
CREATE FUNCTION organizations_limits_zone_changed() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.limits_time_zone IS DISTINCT FROM OLD.limits_time_zone THEN
        NEW.limits_time_zone_changed_at := now();
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER organizations_limits_zone_changed BEFORE UPDATE OF limits_time_zone ON organizations
    FOR EACH ROW EXECUTE FUNCTION organizations_limits_zone_changed();

CREATE FUNCTION instance_settings_timezone_changed() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.timezone IS DISTINCT FROM OLD.timezone THEN
        NEW.timezone_changed_at := now();
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER instance_settings_timezone_changed BEFORE UPDATE OF timezone ON instance_settings
    FOR EACH ROW EXECUTE FUNCTION instance_settings_timezone_changed();

ALTER TABLE limits
    ADD COLUMN rolling smallint CHECK (rolling BETWEEN 1 AND 720),
    ADD COLUMN reset_hour smallint NOT NULL DEFAULT 0 CHECK (reset_hour BETWEEN 0 AND 23),
    ADD COLUMN week_starts_on text NOT NULL DEFAULT 'monday' CHECK (week_starts_on IN
        ('monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday')),
    ADD COLUMN reset_day smallint NOT NULL DEFAULT 1 CHECK (reset_day BETWEEN 1 AND 28),
    ADD COLUMN measure text NOT NULL DEFAULT 'all' CHECK (measure IN ('all', 'input', 'output', 'cached')),
    DROP CONSTRAINT limits_kind_check,
    ADD CONSTRAINT limits_kind_check CHECK (kind IN
        ('request_rate', 'token_rate', 'token_budget', 'spend_budget', 'tool_call_rate', 'request_budget')),
    DROP CONSTRAINT limits_period_check,
    ADD CONSTRAINT limits_period_check CHECK (period IN ('minute', 'hour', 'day', 'week', 'month', 'total')),
    DROP CONSTRAINT limits_alerts_only_for_budgets,
    ADD CONSTRAINT limits_alerts_only_for_budgets CHECK
        (kind IN ('token_budget', 'spend_budget', 'request_budget') OR cardinality(alert_thresholds) = 0),
    ADD CONSTRAINT limits_rolling_hours_or_days CHECK (rolling IS NULL OR period = 'hour' OR
        (period = 'day' AND rolling <= 90));

-- Usage by UTC quarter hour, as every zone's offset is a multiple of 15 minutes, for windows that
-- don't start at UTC midnight. Kept for 95 days, the longest rolling window and a little more.
CREATE TABLE usage_quarter_hours (
    quarter timestamptz NOT NULL,
    org_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    project_id uuid NOT NULL,
    user_id uuid,
    service_account_id uuid,
    api_key_id uuid,
    catalogue_model_id uuid,
    model_id text NOT NULL,
    provider text NOT NULL,
    source_id uuid,
    requests bigint NOT NULL DEFAULT 0,
    errors bigint NOT NULL DEFAULT 0,
    input_tokens bigint NOT NULL DEFAULT 0,
    output_tokens bigint NOT NULL DEFAULT 0,
    cache_read_tokens bigint NOT NULL DEFAULT 0,
    cache_write_tokens bigint NOT NULL DEFAULT 0,
    cost numeric(30, 9) NOT NULL DEFAULT 0,
    CONSTRAINT usage_quarter_hours_project_org
        FOREIGN KEY (project_id, org_id) REFERENCES projects (id, org_id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX usage_quarter_hours_row ON usage_quarter_hours
    (project_id, quarter, api_key_id, user_id, service_account_id, provider, model_id, source_id) NULLS NOT DISTINCT;
CREATE INDEX usage_quarter_hours_org_quarter ON usage_quarter_hours (org_id, quarter);
CREATE INDEX usage_quarter_hours_quarter ON usage_quarter_hours (quarter);

-- The hour `usage_quarter_hours` began in; a window that reaches back before it reads the whole
-- days before it instead.
CREATE TABLE usage_quarter_hours_since (
    one boolean PRIMARY KEY DEFAULT true CHECK (one),
    since timestamptz NOT NULL
);
INSERT INTO usage_quarter_hours_since (since) VALUES (date_trunc('hour', now()));

-- Which alerts a window has sent, by when the window started; hours and weeks need more than a date.
CREATE TABLE limit_alerts_sent (
    limit_id uuid NOT NULL REFERENCES limits (id) ON DELETE CASCADE,
    window_start timestamptz NOT NULL,
    threshold smallint NOT NULL,
    sent_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (limit_id, window_start, threshold)
);
