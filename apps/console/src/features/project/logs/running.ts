import { useEffect, useState } from "react";
import { api, data } from "~/api/client";
import { isApiError } from "~/api/errors";
import type { LogView, RunningEvent, RunningPhase, RunningView } from "~/api/generated/types";
import { logsParams, type LogFilters } from "~/api/queries/logs";
import { readSse } from "~/api/sse";

/** A request the gateway serves now, as its row in the request log shows it until its log entry lands. */
export interface RunningState {
  phase: RunningPhase;
  tries: number;
  /** `performance.now()` when the request arrived, from the gateway's own count of its time, so the browser's clock never skews it. */
  since: number;
  firstOutputMs: number | null;
  inputTokens: number | null;
  ended?: { status: number | null; durationMs: number | null } | undefined;
}

/** A row of the request log: a logged request, or one still running. */
export type LiveRow = LogView & { running?: RunningState | undefined };

/** A stream's output so far, outside React: it grows with every event, the row changes only when the request does. `at` is
 * when the last count came, or `-Infinity` once the request ended. */
export interface Output {
  from: number;
  to: number;
  at: number;
  firstAt: number | null;
}

// Filters on how a request ended keep none that is still running.
const ON_OUTCOME = [
  "status",
  "failed",
  "error",
  "error_message",
  "min_cost",
  "response_cache",
  "min_duration_ms",
  "fell_back",
  "feedback",
  "min_score",
  "max_score",
  "guardrail_action",
  "source_id",
  // A running request's groups are read once it is logged.
  "group",
] as const satisfies readonly (keyof LogFilters)[];

/** Whether requests that still run can match the filters: none ended yet, and the range reaches now. */
export function runningMatch(f: LogFilters, today: string): boolean {
  if (ON_OUTCOME.some((k) => f[k] !== undefined)) return false;
  if (f.source === "observed") return false;
  return !f.to || f.to >= today;
}

const RETRY_MS = [1000, 2000, 5000, 10_000, 30_000];
// Requests start and end several times a second on a busy project, and each change draws the whole table again: the rows
// change at most once a second, and at once after a quiet second.
const PUBLISH_EVERY_MS = 1000;
// The log writer inserts a finished request within about a second; a row that isn't there yet is asked for again.
const LAND_AFTER_MS = 1200;
const LAND_TRIES = 8;

export function view(r: RunningView): LogView {
  return {
    id: r.id,
    started_at: r.started_at,
    duration_ms: null,
    ttfb_ms: null,
    request_upload_us: null,
    overhead_us: null,
    key_id: r.key_id ?? null,
    source: r.source,
    route_labels: [],
    groups: [],
    search_cap: null,
    chosen_model: null,
    source_id: null,
    principal_kind: r.principal_kind,
    principal_id: r.principal_id,
    endpoint: r.endpoint,
    ingress_dialect: r.ingress_dialect,
    egress_dialect: r.egress_dialect,
    provider: r.provider,
    requested_model: r.requested_model,
    model: r.model,
    reasoning_effort: null,
    feedback: [],
    stream: r.stream,
    status: 0,
    error_kind: null,
    error_message: null,
    usage: {
      input_tokens: r.input_tokens ?? 0,
      output_tokens: r.output_tokens,
      cache_read_tokens: 0,
      cache_write_tokens: 0,
      reasoning_tokens: 0,
      estimated: true,
    },
    cost: "0",
    cost_known: false,
    converted_cost: null,
    currency: "USD",
    cost_basis: "none",
    user_agent: "",
    client_ip: "",
    upstream_request_id: "",
    has_content: false,
    stream_progress: null,
    cache_breakpoints: null,
    response_cache: null,
    alias: r.alias ?? null,
    line: null,
    fallbacks: [],
    route_choices: [],
    media: null,
    tags: r.tags,
    client: r.client ?? null,
    client_name: r.client_name ?? null,
    client_version: r.client_version ?? null,
    client_session: r.client_session_id
      ? { id: r.client_session_id, prompt_id: null, agent_id: null, parent_agent_id: null, agent_type: null, request_class: null }
      : null,
    guardrails: [],
    agent_tripped: [],
    billed_to: null,
  };
}

interface Entry {
  row: LiveRow;
  started: string;
}

interface Landing {
  started: string;
}

export interface RunningRows {
  /** The requests that run now, or ended and wait for their log entry, newest first. */
  rows: LiveRow[];
  /** Log entries of requests that ended while shown, to put in their running rows' place. */
  landed: LogView[];
  output: ReadonlyMap<string, Output>;
  total: number;
  /** Whether the gateway has said what runs, so a count of 0 means none. */
  ready: boolean;
}

const EMPTY: RunningRows = { rows: [], landed: [], output: new Map(), total: 0, ready: false };

/**
 * The project's running requests, from the gateway's stream while `enabled` and the tab is visible. A request that ends
 * keeps its row, with its status, until its log entry is fetched and takes the row's place.
 */
export function useRunningRows({ org, project, filters, enabled }: { org: string; project: string; filters: LogFilters; enabled: boolean }): RunningRows {
  const key = JSON.stringify([org, project, filters]);
  const [shown, setShown] = useState<RunningRows & { key: string }>({ ...EMPTY, key: "" });

  useEffect(() => {
    const entries = new Map<string, Entry>();
    const counts = new Map<string, Output>();
    const landing = new Map<string, Landing>();
    if (!enabled) return;
    const [, , f] = JSON.parse(key) as [string, string, LogFilters];
    // Every change goes in whole, keyed by what it watches, so a list for other filters never shows for these.
    const show = (change: (s: RunningRows) => Partial<RunningRows>) =>
      setShown((s) => {
        const was = s.key === key ? s : { ...EMPTY, output: counts, key };
        return { ...was, ...change(was) };
      });
    let stopped = false;
    let failures = 0;
    let controller: AbortController | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let landTimer: ReturnType<typeof setTimeout> | undefined;
    let publishTimer: ReturnType<typeof setTimeout> | undefined;
    let published = -Infinity;
    let total = 0;

    const sorted = () =>
      [...entries.values()].sort((a, b) => (a.started === b.started ? (a.row.id < b.row.id ? 1 : -1) : a.started < b.started ? 1 : -1)).map((e) => e.row);
    const flush = () => {
      clearTimeout(publishTimer);
      publishTimer = undefined;
      published = performance.now();
      const rows = sorted();
      show(() => ({ rows, total, ready: true }));
    };
    const publish = () => {
      const wait = published + PUBLISH_EVERY_MS - performance.now();
      if (wait <= 0) flush();
      else publishTimer ??= setTimeout(flush, wait);
    };
    const forget = (id: string) => {
      landing.delete(id);
      entries.delete(id);
      counts.delete(id);
    };
    const land = async (attempt: number) => {
      const starts = [...landing.values()].map((l) => l.started);
      const first = starts.reduce((a, b) => (b < a ? b : a));
      const last = starts.reduce((a, b) => (b > a ? b : a));
      const { from: _from, to: _to, ...rest } = logsParams(f);
      let found: LogView[] = [];
      try {
        const logged = data(
          await api.GET("/platform/v1/orgs/{org}/projects/{project}/logs", {
            params: { path: { org, project }, query: { ...rest, from: first, to: new Date(Date.parse(last) + 1).toISOString(), limit: 100 } },
          }),
        );
        found = logged.data.filter((r) => landing.has(r.id));
      } catch {
        found = [];
      }
      if (stopped) return;
      const before = entries.size;
      for (const r of found) forget(r.id);
      for (const [id] of landing) if (attempt >= LAND_TRIES) forget(id);
      // One update for the entries that landed and the rows they leave, so the page draws once.
      if (entries.size !== before) {
        clearTimeout(publishTimer);
        publishTimer = undefined;
        published = performance.now();
        const rows = sorted();
        show((s) => ({ rows, total, ready: true, landed: found.length ? [...found, ...s.landed].slice(0, 500) : s.landed }));
      }
      if (landing.size) landTimer = setTimeout(() => void land(attempt + 1), LAND_AFTER_MS);
    };
    // Whether a request shown ended; one that ran between two events was never shown.
    const end = (id: string, status: number | null, durationMs: number | null): boolean => {
      const entry = entries.get(id);
      if (!entry?.row.running || entry.row.running.ended) return false;
      entries.set(id, { ...entry, row: { ...entry.row, running: { ...entry.row.running, ended: { status, durationMs } } } });
      if (!landing.size) landTimer = setTimeout(() => void land(1), LAND_AFTER_MS);
      landing.set(id, { started: entry.started });
      return true;
    };
    const apply = (e: RunningEvent, now: number) => {
      let ended = false;
      if (e.kind === "snapshot") {
        // What the snapshot no longer names ended while nobody watched: its log entry may already be in.
        const named = new Set(e.running.map((r) => r.id));
        for (const id of entries.keys()) if (!named.has(id)) end(id, null, null);
      }
      for (const r of e.running) {
        const was = counts.get(r.id);
        const since = now - r.elapsed_ms;
        const firstOutputMs = r.first_output_ms ?? null;
        const firstAt = firstOutputMs === null ? null : since + firstOutputMs;
        counts.set(r.id, { from: was ? shownOutput(was, now) : r.output_tokens, to: r.output_tokens, at: now, firstAt });
        entries.set(r.id, {
          started: r.started_at,
          row: { ...view(r), running: { phase: r.phase, tries: r.tries, since, firstOutputMs, inputTokens: r.input_tokens ?? null } },
        });
      }
      for (const p of e.progress) {
        const was = counts.get(p.id);
        if (was) counts.set(p.id, { ...was, from: shownOutput(was, now), to: p.output_tokens, at: now });
      }
      for (const x of e.ended) ended = end(x.id, x.status ?? null, x.duration_ms ?? null) || ended;
      // Output alone is drawn by the rows' own clock; the page draws again only when a request it shows changes.
      const changed = e.kind === "snapshot" || e.running.length > 0 || ended || e.total !== total;
      total = e.total;
      if (changed) publish();
    };
    const later = (ms: number) => {
      clearTimeout(timer);
      timer = setTimeout(() => void connect(), ms);
    };
    const connect = async () => {
      if (stopped || document.hidden) return;
      controller?.abort();
      controller = new AbortController();
      const signal = controller.signal;
      try {
        const { data: body, response } = await api.GET("/platform/v1/orgs/{org}/projects/{project}/logs/running", {
          params: { path: { org, project }, query: logsParams(f) },
          parseAs: "stream",
          signal,
        });
        if (!body || !(response.headers.get("content-type") ?? "").includes("text/event-stream")) throw new Error("not an event stream");
        for await (const event of readSse(body, signal)) {
          if (event.event !== "snapshot" && event.event !== "update") continue;
          failures = 0;
          apply(JSON.parse(event.data) as RunningEvent, performance.now());
        }
        if (!signal.aborted) later(RETRY_MS[0] as number);
      } catch (e) {
        if (signal.aborted || stopped) return;
        // A request the gateway refuses for good, such as one without the right, isn't asked again.
        if (isApiError(e) && e.status >= 400 && e.status < 500 && e.status !== 429) return;
        later(RETRY_MS[Math.min(failures++, RETRY_MS.length - 1)] as number);
      }
    };
    const visibility = () => {
      if (!document.hidden) return later(0);
      clearTimeout(timer);
      controller?.abort();
    };
    document.addEventListener("visibilitychange", visibility);
    void connect();
    return () => {
      stopped = true;
      clearTimeout(timer);
      clearTimeout(landTimer);
      clearTimeout(publishTimer);
      controller?.abort();
      document.removeEventListener("visibilitychange", visibility);
    };
  }, [enabled, org, project, key]);

  // Entries that landed while live stay once it's turned off, as the rows live mode added do.
  if (shown.key !== key) return EMPTY;
  return enabled ? shown : shown.landed.length ? { ...EMPTY, landed: shown.landed } : EMPTY;
}

// A count that grew is drawn growing over this long, so it counts up instead of jumping.
export const COUNT_MS = 300;

export function shownOutput(o: Output, now: number, still = false): number {
  if (still) return o.to;
  const share = Math.min(1, Math.max(0, (now - o.at) / COUNT_MS));
  return Math.round(o.from + (o.to - o.from) * share);
}

/** Tokens a second since the first output, once there are enough to say. */
export function outputRate(o: Output, now: number): number | null {
  if (o.firstAt === null) return null;
  const seconds = (Math.min(now, o.at) - o.firstAt) / 1000;
  return seconds >= 1 && o.to >= 20 ? Math.round(o.to / seconds) : null;
}

/** Puts running rows and landed entries among the log's rows, newest first; a logged row wins over a running one. */
export function mergeRunning(rows: LiveRow[], running: LiveRow[], landed: LogView[], held: ReadonlySet<string>): LiveRow[] {
  if (!running.length && !landed.length) return rows;
  const have = new Set(rows.map((r) => r.id));
  const landedIds = new Set(landed.map((r) => r.id));
  const shown = (r: { id: string }) => !have.has(r.id) && !held.has(r.id);
  const extra = [...landed.filter(shown), ...running.filter((r) => shown(r) && !landedIds.has(r.id))];
  if (!extra.length) return rows;
  const later = (a: LiveRow, b: LiveRow) => (a.started_at === b.started_at ? a.id > b.id : a.started_at > b.started_at);
  extra.sort((a, b) => (later(a, b) ? -1 : 1));
  const out: LiveRow[] = [];
  let i = 0;
  for (const r of rows) {
    for (let x = extra[i]; x && later(x, r); x = extra[++i]) out.push(x);
    out.push(r);
  }
  return out.concat(extra.slice(i));
}
