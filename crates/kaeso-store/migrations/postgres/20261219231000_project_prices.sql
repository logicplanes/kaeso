CREATE TABLE project_prices (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    project_id uuid NOT NULL,
    provider text NOT NULL CHECK (provider ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),
    model_id text CHECK (model_id IS NULL OR length(model_id) BETWEEN 1 AND 200),
    starts_at timestamptz NOT NULL,
    prices jsonb CHECK (prices IS NULL OR jsonb_typeof(prices) = 'object'),
    percent numeric(8, 4) CHECK (percent IS NULL OR percent BETWEEN 0 AND 1000),
    removed boolean NOT NULL DEFAULT false,
    note text NOT NULL DEFAULT '' CHECK (length(note) <= 200),
    catalogue jsonb CHECK (catalogue IS NULL OR jsonb_typeof(catalogue) = 'object'),
    created_by_kind text NOT NULL CHECK (created_by_kind IN ('user', 'org_platform_key', 'api_key', 'system')),
    created_by_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT project_prices_project_org
        FOREIGN KEY (project_id, org_id) REFERENCES projects (id, org_id) ON DELETE CASCADE,
    CONSTRAINT project_prices_set CHECK (removed OR prices IS NOT NULL OR percent IS NOT NULL),
    CONSTRAINT project_prices_removed CHECK (NOT removed OR (prices IS NULL AND percent IS NULL)),
    CONSTRAINT project_prices_provider_percent CHECK (model_id IS NOT NULL OR prices IS NULL),
    UNIQUE NULLS NOT DISTINCT (project_id, provider, model_id, starts_at)
);

-- The prices a project set in its models' overrides move here, unchanged; the overrides keep
-- them too, so a gateway of an earlier release charges the same while an update rolls out.
INSERT INTO project_prices (id, org_id, project_id, provider, model_id, starts_at, prices, note, created_by_kind)
SELECT gen_random_uuid(), c.org_id, c.project_id, c.provider, c.model_id, c.updated_at, m.prices,
       'Moved from model overrides', 'system'
FROM catalogue_models c
CROSS JOIN LATERAL (
    SELECT jsonb_object_agg(e.key, e.value) AS prices
    FROM jsonb_each(c.overrides) AS e
    WHERE e.key IN ('input_price', 'output_price', 'cache_read_price', 'cache_write_price',
                    'cache_write_1h_price', 'price_tiers', 'input_image_price', 'output_image_price',
                    'cache_read_image_price', 'input_audio_price', 'output_audio_price',
                    'reasoning_price', 'unit_prices', 'currency')
      AND e.value <> 'null'::jsonb
) m
WHERE m.prices IS NOT NULL AND m.prices - 'currency' <> '{}'::jsonb;

-- Jobs billed when they end keep where the price they were started at came from.
ALTER TABLE videos ADD COLUMN price_origin jsonb;
ALTER TABLE image_generations ADD COLUMN price_origin jsonb;
ALTER TABLE batches ADD COLUMN price_origin jsonb;
