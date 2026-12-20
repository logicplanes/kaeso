-- The latest spike of each organization, project, member and key, by what spiked (`usage` for
-- spend, tokens and requests, which rise together, or `errors`), so one long spike sends one
-- alert: a new one needs some quiet hours since `last_at`.
CREATE TABLE spike_incidents (
    org_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    scope text NOT NULL,
    metric text NOT NULL CHECK (metric IN ('usage', 'errors')),
    started_at timestamptz NOT NULL,
    last_at timestamptz NOT NULL,
    PRIMARY KEY (org_id, scope, metric)
);
