import type { ClientGroupView, ErrorGroupView, LogEntryView, LogView, PlaygroundModel, RunningEvent, RunningView } from "~/api/generated/types";
import { USER } from "../fixtures";
import { apiError, on, page } from "../network";

export function logRow(overrides: Partial<LogView> = {}): LogView {
  return {
    id: "req_0001",
    client_ip: "203.0.113.7",
    route_labels: [],
    agent_tripped: [],
    groups: [],
    search_cap: null,
    chosen_model: null,
    feedback: [],
    cost: "0.000420",
    cost_known: true,
    cost_basis: "reported",
    duration_ms: 1250,
    egress_dialect: "openai_chat",
    endpoint: "/v1/chat/completions",
    error_kind: null,
    error_message: null,
    has_content: true,
    ingress_dialect: "openai_chat",
    key_id: "key_web",
    model: "gpt-5.4-mini",
    overhead_us: 3000,
    request_upload_us: 40_000,
    principal_id: USER,
    principal_kind: "user",
    provider: "openai",
    requested_model: "gpt-5.4-mini",
    source: "api",
    started_at: "2026-10-15T11:58:30Z",
    status: 200,
    stream: false,
    stream_progress: null,
    ttfb_ms: 420,
    upstream_request_id: "chatcmpl-abc123",
    usage: { input_tokens: 120, output_tokens: 48, cache_read_tokens: 0, cache_write_tokens: 0, reasoning_tokens: 0, estimated: false },
    user_agent: "openai-python/1.40.0",
    line: null,
    fallbacks: [],
    tags: [],
    guardrails: [],
    currency: "USD",
    route_choices: [],
    prompt: null,
    ...overrides,
    converted_cost: overrides.converted_cost !== undefined ? overrides.converted_cost : (overrides.cost ?? "0.000420"),
  };
}

export function logEntry(overrides: Partial<LogEntryView> = {}): LogEntryView {
  return { ...logRow(), content: null, ...overrides };
}

export const listPage = page;

export function playgroundModel(overrides: Partial<PlaygroundModel> = {}): PlaygroundModel {
  return {
    id: "cm_gpt",
    aliases: [],
    input_modalities: ["text"],
    model: "gpt-5.4-mini",
    provider: "openai",
    model_id: "gpt-5.4-mini",
    display_name: "GPT-5.4 mini",
    reasoning: false,
    efforts: [],
    takes_effort: false,
    temperature: true,
    input_price: "0.75",
    output_price: "4.5",
    cache_read_price: "0.075",
    cache_write_price: null,
    price_tiers: [],
    free: false,
    provider_key: true,
    needs_api_key: false,
    max_request_bytes: 33_554_432,
    mode: "text",
    voices: [],
    translations: false,
    durations: false,
    availability: "available",
    ...overrides,
  };
}

export function sse(events: { type: string; [field: string]: unknown }[]): string {
  return events.map((e) => `event: ${e.type}\ndata: ${JSON.stringify(e)}\n\n`).join("");
}

export function eventStream(body: string, headers: Record<string, string> = {}): Response {
  return new Response(body, { status: 200, headers: { "content-type": "text/event-stream", ...headers } });
}

export function logsData({
  rows = [],
  entries = [],
  errors = [],
  sessions = {},
}: {
  rows?: LogView[];
  entries?: LogEntryView[];
  errors?: ErrorGroupView[];
  /** The answer of `logs/sessions` by its `by`. */
  sessions?: Partial<Record<"session" | "prompt" | "agent", ClientGroupView[]>>;
} = {}): void {
  on("GET", "orgs/:org/projects/:project/logs", listPage(rows));
  on("GET", "orgs/:org/projects/:project/logs/:log", ({ params }: { params: Record<string, string> }) => {
    const entry = entries.find((e) => e.id === params.log);
    return entry ?? apiError(404, "not_found", "No such request.");
  });
  // Registered last, so they answer before `logs/:log`.
  on("GET", "orgs/:org/projects/:project/logs/errors", page(errors));
  on("GET", "orgs/:org/projects/:project/logs/sessions", ({ query }: { query: URLSearchParams }) =>
    page(sessions[(query.get("by") ?? "session") as "session" | "prompt" | "agent"] ?? []),
  );
  on("GET", "orgs/:org/projects/:project/sessions/held", page([]));
}

export const SESSION = "1f0c6a44-8c1e-4f43-b3f4-2a8f6bd0a0e1";

export function clientGroup(overrides: Partial<ClientGroupView> = {}): ClientGroupView {
  return {
    id: SESSION,
    session_id: SESSION,
    requests: 12,
    failed: 0,
    observed: 0,
    input_tokens: 1200,
    output_tokens: 3400,
    cache_read_tokens: 250_000,
    cache_write_tokens: 18_000,
    reasoning_tokens: 0,
    cost: "1.284",
    cost_unknown: 0,
    converted_cost: "1.284",
    currency: "USD",
    first_at: "2026-10-15T11:20:00Z",
    last_at: "2026-10-15T11:58:30Z",
    ended_at: "2026-10-15T11:58:42Z",
    agent_type: null,
    parent_agent_id: null,
    request_classes: ["auxiliary", "main", "subagent"],
    models: ["claude-opus-4-1"],
    clients: ["claude-code"],
    other_clients: [],
    repositories: [],
    branches: [],
    ...overrides,
  };
}

export function errorGroup(overrides: Partial<ErrorGroupView> = {}): ErrorGroupView {
  return {
    error_kind: "rate_limited",
    status: 429,
    provider: "openai",
    count: 12,
    first_at: "2026-10-15T09:00:00Z",
    last_at: "2026-10-15T11:58:00Z",
    example: "Rate limit reached for gpt-5.4-mini; retry after 12 s.",
    request_id: "req_0009",
    ...overrides,
  };
}

export function logContent(request: unknown, reply: unknown): NonNullable<LogEntryView["content"]> {
  return { request, reply } as NonNullable<LogEntryView["content"]>;
}

export function runningView(overrides: Partial<RunningView> = {}): RunningView {
  return {
    id: "req_live",
    started_at: "2026-10-15T11:59:58Z",
    elapsed_ms: 2000,
    phase: "streaming",
    tries: 1,
    key_id: "key_web",
    source: "api",
    principal_kind: "user",
    principal_id: "usr_ada",
    client: "claude-code",
    endpoint: "messages",
    ingress_dialect: "anthropic_messages",
    egress_dialect: "anthropic_messages",
    provider: "anthropic",
    requested_model: "claude-sonnet-4-5",
    model: "claude-sonnet-4-5",
    alias: null,
    stream: true,
    tags: [],
    first_output_ms: 400,
    input_tokens: 1200,
    output_tokens: 40,
    ...overrides,
  };
}

const event = (kind: RunningEvent["kind"], e: Partial<RunningEvent> = {}) =>
  `event: ${kind}\ndata: ${JSON.stringify({ kind, running: [], progress: [], ended: [], total: 0, ...e })}\n\n`;

/** An event stream of running requests that a test writes into while the console reads it. */
export function liveStream() {
  let push: ReadableStreamDefaultController<Uint8Array> | undefined;
  const body = new ReadableStream<Uint8Array>({ start: (c) => void (push = c) });
  const encoder = new TextEncoder();
  return {
    response: new Response(body, { headers: { "content-type": "text/event-stream" } }),
    send: (kind: RunningEvent["kind"], e: Partial<RunningEvent> = {}) => push?.enqueue(encoder.encode(event(kind, e))),
    end: () => push?.close(),
  };
}
