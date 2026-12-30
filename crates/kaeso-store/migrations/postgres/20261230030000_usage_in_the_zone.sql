-- Usage by day of the install's time zone, beside `usage_daily`, whose days stay UTC. An install
-- that never had another zone than UTC keeps these tables empty.

-- The zones usage was counted in by day, each a run of its own. `active` is the one shown;
-- another is being counted day by day, from the latest day back to `seam`, and takes its place
-- once it is whole. Days before `seam` are of an earlier run, and days before `since` UTC days.
CREATE TABLE usage_zone_runs (
    run integer PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    zone text NOT NULL CHECK (length(zone) BETWEEN 1 AND 64),
    -- The zone of the days before `seam`: that of the run before, or UTC.
    zone_before text NOT NULL,
    active boolean NOT NULL,
    since date NOT NULL,
    seam date NOT NULL CHECK (seam >= since),
    -- Where the day before `seam` ends, by the days as they were counted before.
    seam_start timestamptz NOT NULL,
    -- The first whole day of this zone, or null when there is no usage from before.
    whole_since date,
    -- The earliest day counted so far.
    counted_from date NOT NULL
);
CREATE UNIQUE INDEX usage_zone_runs_one_of_each ON usage_zone_runs (active);

-- Days that differ from their quarter hours even when they are counted again, and by how much
-- these hold more: they are left alone until the difference is another one.
CREATE TABLE usage_zone_gaps (
    run integer NOT NULL REFERENCES usage_zone_runs (run) ON DELETE CASCADE,
    day date NOT NULL,
    requests bigint NOT NULL,
    cost numeric(30, 9) NOT NULL,
    PRIMARY KEY (run, day)
);

CREATE TABLE usage_zone_days (
    LIKE usage_daily INCLUDING DEFAULTS INCLUDING CONSTRAINTS,
    run integer NOT NULL,
    FOREIGN KEY (org_id) REFERENCES organizations (id) ON DELETE CASCADE,
    FOREIGN KEY (project_id, org_id) REFERENCES projects (id, org_id) ON DELETE CASCADE
);
CREATE UNIQUE INDEX usage_zone_days_row ON usage_zone_days
    (project_id, day, api_key_id, user_id, service_account_id, provider, model_id, ingress_dialect,
        egress_dialect, credential_id, source_id, run)
    NULLS NOT DISTINCT;
CREATE INDEX usage_zone_days_org_day ON usage_zone_days (org_id, day);

CREATE TABLE tool_usage_zone_days (
    LIKE tool_usage_daily INCLUDING DEFAULTS INCLUDING CONSTRAINTS,
    PRIMARY KEY (project_id, day, server_id),
    FOREIGN KEY (org_id) REFERENCES organizations (id) ON DELETE CASCADE,
    FOREIGN KEY (project_id, org_id) REFERENCES projects (id, org_id) ON DELETE CASCADE
);
CREATE INDEX tool_usage_zone_days_org_day ON tool_usage_zone_days (org_id, day);

-- Usage by the install's days, or by UTC days where no others are counted.
CREATE VIEW usage_local_days AS
    SELECT day, org_id, project_id, user_id, service_account_id, api_key_id, catalogue_model_id, model_id, provider,
        ingress_dialect, egress_dialect, credential_id, source_id, requests, errors, input_tokens, output_tokens,
        cache_read_tokens, cache_write_tokens, reasoning_tokens, cost, unpriced, images, characters, audio_ms, videos,
        video_ms
    FROM usage_daily WHERE day < coalesce((SELECT since FROM usage_zone_runs WHERE active), 'infinity')
    UNION ALL
    SELECT day, org_id, project_id, user_id, service_account_id, api_key_id, catalogue_model_id, model_id, provider,
        ingress_dialect, egress_dialect, credential_id, source_id, requests, errors, input_tokens, output_tokens,
        cache_read_tokens, cache_write_tokens, reasoning_tokens, cost, unpriced, images, characters, audio_ms, videos,
        video_ms
    FROM usage_zone_days
    WHERE run = (SELECT run FROM usage_zone_runs WHERE active) OR day < (SELECT seam FROM usage_zone_runs WHERE active);

CREATE VIEW tool_usage_local_days AS
    SELECT day, org_id, project_id, server_id, calls, errors FROM tool_usage_daily
    WHERE day < coalesce((SELECT since FROM usage_zone_runs WHERE active), 'infinity')
    UNION ALL
    SELECT day, org_id, project_id, server_id, calls, errors FROM tool_usage_zone_days;
