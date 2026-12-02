CREATE TABLE IF NOT EXISTS request_feedback
(
    request_id UUID,
    org_id UUID,
    project_id UUID,
    started_at DateTime64(3, 'UTC'),
    name LowCardinality(String),
    score Float64,
    kind LowCardinality(String),
    comment String CODEC(ZSTD(3)),
    end_user String,
    author_kind LowCardinality(String),
    author_id UUID,
    updated_at DateTime64(6, 'UTC'),
    deleted Bool DEFAULT false,
    expires_at DateTime('UTC')
)
ENGINE = ReplacingMergeTree(updated_at)
PARTITION BY toYYYYMM(started_at)
ORDER BY (org_id, project_id, request_id, name)
TTL expires_at;
