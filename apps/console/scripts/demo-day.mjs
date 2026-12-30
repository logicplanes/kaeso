import { clickhouse } from "./seed-history.mjs";
import { STACKS, psql, urls } from "./stack.mjs";

const stack = STACKS.dev;
const CLICKHOUSE_URL = `http://kaeso:kaeso@${new URL(urls(stack).clickhouse).host}/?database=kaeso`;

/** The providers connected before the recording adds Anthropic's key. Their keys are the mock provider's. */
export const CONNECTED = [
  { provider: "google", secret: "mock-key-000000000000000000google" },
  { provider: "mistral", secret: "mock-key-00000000000000000mistral" },
  { provider: "deepseek", secret: "mock-key-0000000000000000deepseek" },
];

// USD per million tokens: input, cached input, output.
const MODELS = {
  "gemini-helium": ["google", 1.5, 0.075, 7.5],
  "gemini-4-hydrogen": ["google", 1.5, 0.075, 7.5],
  "mistral-5-flash": ["mistral", 0.21, 0.025, 0.6],
  "deepseek-flash": ["deepseek", 0.3, 0.006, 1.2],
  "gpt-6.2-sol": ["openai", 2, 0.1, 10],
};

// Marks the copies `untilNow` adds, so the next recording can take them out again.
const COPY = "req_copied_for_the_recording";

const list = (values) => `[${values.map((v) => (typeof v === "string" ? `'${v}'` : v)).join(", ")}]`;
const mutate = (sql) => clickhouse(CLICKHOUSE_URL, `${sql} SETTINGS mutations_sync = 1`);

/**
 * The seed's requests to Anthropic went to several other makers instead, as in an organization that adds Anthropic only
 * now: in the request log each request for itself, in the usage by project and model. No totals change.
 */
export async function severalMakers() {
  await mutate(
    "ALTER TABLE request_log DELETE WHERE resolved_model LIKE 'gpt-transcribe%' OR resolved_model LIKE 'gpt-image%' OR (duration_ms < 60 AND status = 200 AND response_cache = '')",
  );
  // Which model a request goes to instead, out of twenty: those to a small model and those to a large one.
  const pool = (shares) => Object.keys(MODELS).flatMap((name, i) => Array(shares[i]).fill([...MODELS[name], name]));
  const [small, large] = [pool([6, 0, 6, 6, 2]), pool([0, 14, 0, 0, 6])];
  const of = (column) =>
    `if(resolved_model LIKE 'claude-haiku%', ${list(small.map((m) => m[column]))}, ${list(large.map((m) => m[column]))})[1 + cityHash64(request_id) % 20]`;
  await mutate(
    `ALTER TABLE request_log UPDATE cost = toDecimal128((input_tokens + cache_write_tokens) * ${of(1)} / 1e6 + cache_read_tokens * ${of(2)} / 1e6 + output_tokens * ${of(3)} / 1e6, 12), ` +
      `provider = ${of(0)}, resolved_model = ${of(4)} WHERE provider = 'anthropic'`,
  );
  psql(
    stack,
    `UPDATE usage_daily u SET provider = c.provider, model_id = v.model, credential_id = CASE WHEN u.credential_id IS NOT NULL THEN c.id END
  FROM (VALUES ('claude-haiku-5-5', true, 'mistral', 'mistral-5-flash'), ('claude-haiku-5-5', false, 'deepseek', 'deepseek-flash'),
    ('claude-haiku-4-5', true, 'mistral', 'mistral-5-nano'), ('claude-haiku-4-5', false, 'deepseek', 'deepseek-v4-flash'),
    ('claude-sonnet-5-6', true, 'google', 'gemini-4-hydrogen'), ('claude-sonnet-5-6', false, 'google', 'gemini-4-hydrogen'),
    ('claude-opus-5-6', true, 'google', 'gemini-4-neon'), ('claude-opus-5-6', false, 'google', 'gemini-4-neon')) AS v(was, support, provider, model),
    provider_credentials c, projects p
  WHERE u.provider = 'anthropic' AND u.model_id = v.was AND c.provider = v.provider AND p.id = u.project_id AND v.support = (p.name = 'Support triage');
UPDATE provider_credentials SET last_used_at = now() - interval '2 minutes', refused_at = NULL;`,
  );
}

/** Nothing of an earlier recording stays in the log. */
export const forgetClaude = () => mutate("ALTER TABLE request_log DELETE WHERE provider = 'anthropic'");

/** The seed's day ends some minutes before the recording: the project gets some more requests like its last ones, until just now. */
export async function untilNow() {
  await mutate(`ALTER TABLE request_log DELETE WHERE upstream_request_id = '${COPY}'`);
  const [, id, now] = psql(
    stack,
    "\\pset tuples_only on\nSELECT id, (extract(epoch FROM now()) * 1000)::bigint FROM projects WHERE name = 'Checkout assistant';",
  ).match(/([0-9a-f-]{36})\s*\|\s*(\d+)/);
  const project = `project_id = '${id}'`;
  // One of each model in turn, some 40 seconds apart.
  const start = `fromUnixTimestamp64Milli(${now} - 9000 - nth * 41000 + cityHash64(id) % 23000, 'UTC')`;
  await clickhouse(
    CLICKHOUSE_URL,
    `INSERT INTO request_log SELECT * EXCEPT (id, turn, nth) REPLACE (generateUUIDv7() AS request_id, '${COPY}' AS upstream_request_id, ${start} AS started_at, ${start} + toIntervalMillisecond(duration_ms) AS finished_at)
      FROM (SELECT *, row_number() OVER (ORDER BY turn, id) - 1 AS nth FROM
        (SELECT *, request_id AS id, row_number() OVER (PARTITION BY resolved_model ORDER BY request_id DESC) AS turn FROM request_log
          WHERE ${project} AND status = 200 AND output_tokens > 0 AND response_cache = '' AND duration_ms BETWEEN 600 AND 6000 AND started_at > now64() - INTERVAL 2 DAY)
        ORDER BY turn, id LIMIT 14)`,
  );
}
