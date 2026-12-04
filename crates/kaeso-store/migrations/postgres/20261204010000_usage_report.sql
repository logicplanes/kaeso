-- The anonymous usage report: one row, written by the gateway at its first start. `install_id`
-- is random and tied to nothing else in the install; instance admins replace it. `started_at` is
-- when the install first ran a version with the report, which delays the first one so admins can
-- read the notice and turn it off first.
CREATE TABLE usage_report (
    id smallint PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    enabled boolean NOT NULL DEFAULT true,
    install_id text NOT NULL CHECK (install_id ~ '^[0-9a-f]{32}$'),
    started_at timestamptz NOT NULL DEFAULT now(),
    notice_closed_at timestamptz,
    next_at timestamptz,
    last_sent_at timestamptz,
    last_report jsonb,
    last_error text,
    updated_at timestamptz NOT NULL DEFAULT now()
);

-- Gateway processes seen lately, for the report's replica count; each writes its row every few
-- minutes, and rows an hour old are deleted.
CREATE TABLE gateway_replicas (
    replica uuid PRIMARY KEY,
    seen_at timestamptz NOT NULL
);
