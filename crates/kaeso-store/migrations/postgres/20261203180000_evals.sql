-- Evals: a run sends each item of a dataset to each candidate, a model with an optional prompt
-- version, as the member who started it, and scores the replies. Every result row is its own
-- unit of work, so a restart picks up where the run stopped.
CREATE TABLE eval_runs (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    project_id uuid NOT NULL,
    dataset_id uuid NOT NULL REFERENCES datasets (id) ON DELETE CASCADE,
    name text NOT NULL CHECK (length(name) BETWEEN 1 AND 100),
    state text NOT NULL CHECK (
        state IN ('queued', 'running', 'completed', 'cancelled', 'budget_exhausted', 'failed')
    ),
    state_reason text NOT NULL DEFAULT '',
    scorers jsonb NOT NULL CHECK (jsonb_typeof(scorers) = 'array'),
    concurrency integer NOT NULL CHECK (concurrency BETWEEN 1 AND 16),
    item_count integer NOT NULL CHECK (item_count >= 0),
    estimate numeric(24, 9),
    estimate_complete boolean NOT NULL,
    started_by_kind text NOT NULL CHECK (started_by_kind IN ('user', 'service_account')),
    started_by uuid NOT NULL,
    created_at timestamptz NOT NULL,
    started_at timestamptz,
    finished_at timestamptz,
    cancel_requested_at timestamptz,
    CONSTRAINT eval_runs_project_org
        FOREIGN KEY (project_id, org_id) REFERENCES projects (id, org_id) ON DELETE CASCADE
);

CREATE INDEX eval_runs_project ON eval_runs (project_id, id);
CREATE INDEX eval_runs_dataset ON eval_runs (dataset_id) WHERE state IN ('queued', 'running');
CREATE INDEX eval_runs_open ON eval_runs (created_at) WHERE state IN ('queued', 'running');

CREATE TABLE eval_candidates (
    id uuid PRIMARY KEY,
    run_id uuid NOT NULL REFERENCES eval_runs (id) ON DELETE CASCADE,
    position integer NOT NULL CHECK (position >= 0),
    model text NOT NULL CHECK (length(model) BETWEEN 1 AND 200),
    prompt_id uuid REFERENCES prompts (id) ON DELETE SET NULL,
    prompt_name text,
    prompt_version integer,
    UNIQUE (run_id, position)
);

-- An item removed from its dataset later keeps its results, so `item_id` has no reference.
CREATE TABLE eval_results (
    run_id uuid NOT NULL REFERENCES eval_runs (id) ON DELETE CASCADE,
    candidate_id uuid NOT NULL REFERENCES eval_candidates (id) ON DELETE CASCADE,
    item_id uuid NOT NULL,
    state text NOT NULL CHECK (state IN ('pending', 'running', 'done', 'failed')),
    attempts integer NOT NULL DEFAULT 0,
    not_before timestamptz,
    lease_until timestamptz,
    request_id uuid,
    reply jsonb,
    scores jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(scores) = 'array'),
    cost numeric(24, 9),
    input_tokens bigint,
    output_tokens bigint,
    latency_ms integer,
    error text,
    finished_at timestamptz,
    PRIMARY KEY (run_id, item_id, candidate_id)
);

CREATE INDEX eval_results_open ON eval_results (run_id, item_id) WHERE state IN ('pending', 'running');
