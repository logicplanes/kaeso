import { createFileRoute } from "@tanstack/react-router";
import type { LogRange } from "~/api/queries/logs";
import { sessionQuery, useRequestLogs } from "~/auth/session";
import { LogsOff } from "~/features/project/logs/logs-off";
import { LogsPage, type LogsSearch } from "~/features/project/logs/logs-page";
import { CommonErrors, LogBody, LogInspector, SessionSummary, ToolCallsPage } from "~/features/project/logs/parts";
import { parseDay } from "~/format/period-search";
import { Late } from "~/shell/late";
import { Missing } from "~/shell/missing";

const RANGES = new Set(["1h", "7d", "30d"]);
const text = <K extends string>(name: K, v: unknown): Partial<Record<K, string>> => (typeof v === "string" && v ? ({ [name]: v } as Record<K, string>) : {});
const bool = (v: unknown) => (v === true || v === "true" ? true : v === false || v === "false" ? false : undefined);

const score = (v: unknown): number | undefined => {
  const n = typeof v === "number" ? v : typeof v === "string" && v ? Number(v) : NaN;
  return n >= 0 && n <= 1 ? n : undefined;
};

// The URL may read an amount as a number; at most the log's 12 decimal places count, and the
// gateway refuses anything else.
const minCost = (v: unknown): string | undefined => {
  const text = typeof v === "number" ? String(v) : v;
  return typeof text === "string" && /^\d+(\.\d{1,12})?$/.test(text) ? text : undefined;
};

function validateLogsSearch(s: Record<string, unknown>): LogsSearch {
  // Two days typed into the address the other way round still name one period.
  const [from, to] = [parseDay(s.from), parseDay(s.to)].sort();
  const status = Number(s.status);
  const stream = bool(s.stream);
  const failed = bool(s.failed);
  const slower = Number(s.min_duration_ms);
  const version = Number(s.prompt_version);
  const cost = minCost(s.min_cost);
  const minScore = score(s.min_score);
  const maxScore = score(s.max_score);
  const out: LogsSearch = {
    ...(typeof s.range === "string" && RANGES.has(s.range) ? { range: s.range as LogRange } : {}),
    ...(from && to ? { from, to, ...(bool(s.utc) ? { utc: true } : {}) } : {}),
    ...text("key", s.key),
    ...text("member", s.member),
    ...text("model", s.model),
    ...text("provider", s.provider),
    ...(Number.isInteger(status) && status >= 100 && status < 600 ? { status } : {}),
    ...(failed !== undefined ? { failed } : {}),
    ...text("error", s.error),
    ...(stream !== undefined ? { stream } : {}),
    ...(s.source === "api" || s.source === "playground" || s.source === "eval" || s.source === "observed" || s.source === "route" ? { source: s.source } : {}),
    ...text("source_id", s.source_id),
    ...text("ingress", s.ingress),
    ...text("egress", s.egress),
    ...text("alias", s.alias),
    ...(bool(s.fell_back) ? { fell_back: true } : {}),
    ...text("endpoint", s.endpoint),
    ...text("requested_model", s.requested_model),
    ...text("tag", s.tag),
    ...text("route_label", s.route_label),
    ...text("group", s.group),
    ...text("feedback", s.feedback),
    ...(minScore !== undefined ? { min_score: minScore } : {}),
    ...(maxScore !== undefined ? { max_score: maxScore } : {}),
    ...text("prompt", s.prompt),
    ...(Number.isInteger(version) && version > 0 ? { prompt_version: version } : {}),
    ...text("client_session", s.client_session),
    ...text("client_prompt", s.client_prompt),
    ...text("client_agent", s.client_agent),
    ...text("client_request_class", s.client_request_class),
    ...text("repository", s.repository),
    ...text("branch", s.branch),
    ...text("error_message", s.error_message),
    ...text("client", s.client),
    ...(s.guardrail_action === "allow" || s.guardrail_action === "block" || s.guardrail_action === "replace" ? { guardrail_action: s.guardrail_action } : {}),
    ...(s.response_cache === "hit" || s.response_cache === "miss" || s.response_cache === "bypass" ? { response_cache: s.response_cache } : {}),
    ...(Number.isInteger(slower) && slower > 0 ? { min_duration_ms: slower } : {}),
    ...(cost ? { min_cost: cost } : {}),
    ...text("log", s.log),
    ...(s.kind === "tools" ? { kind: "tools" as const } : {}),
    ...text("call", s.call),
    ...text("call_tool", s.call_tool),
    ...text("call_server", s.call_server),
    ...text("call_error", s.call_error),
    ...(s.call_status === "ok" || s.call_status === "error" || s.call_status === "refused" ? { call_status: s.call_status } : {}),
    ...(bool(s.live) ? { live: true } : {}),
  };
  return out;
}

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/logs")({
  validateSearch: validateLogsSearch,
  loaderDeps: ({ search }) => {
    const { log: _log, live: _live, call: _call, ...filters } = validateLogsSearch(search);
    return filters;
  },
  loader: async ({ context, params, deps, location, cause }) => {
    if (context.queryClient.getQueryData(sessionQuery.queryKey)?.request_logs === false) return;
    const prefetch = import("~/api/queries/route-prefetch");
    // The page asks for what this couldn't.
    void Promise.allSettled([
      prefetch.then((m) =>
        deps.kind === "tools"
          ? m.prefetchToolCalls(context.queryClient, params.org, params.project, deps)
          : m.prefetchLogs(context.queryClient, params.org, params.project, deps),
      ),
    ]);
    // A request opened by its address is in before the first frame: its sheet's header (status, model, endpoint) wraps
    // beside the actions on a phone, so drawn without it the header grows when it lands. One opened from the list draws
    // its header from the row, and `log` isn't a loader dependency, so a click doesn't wait for this; nor does a
    // filter changed beside an open request.
    const log = validateLogsSearch(location.search).log;
    if (log && deps.kind !== "tools") void LogBody.preload();
    if (log && deps.kind !== "tools" && cause !== "stay")
      await Promise.allSettled([prefetch.then((m) => m.prefetchLogEntry(context.queryClient, params.org, params.project, log)), LogInspector.preload()]);
    await Promise.allSettled([
      deps.kind === "tools" && ToolCallsPage.preload(),
      deps.kind !== "tools" && deps.failed === true && CommonErrors.preload(),
      deps.kind !== "tools" && deps.client_session && SessionSummary.preload(),
    ]);
  },
  component: Logs,
});

function Logs() {
  const { org, project } = Route.useParams();
  const search = Route.useSearch({ select: validateLogsSearch, structuralSharing: true });
  if (!useRequestLogs()) return <LogsOff org={org} project={project} />;
  if (search.kind === "tools")
    return (
      <Late fallback={null} failed={(again) => <Missing again={again} />}>
        <ToolCallsPage org={org} project={project} search={search} />
      </Late>
    );
  return <LogsPage org={org} project={project} search={search} />;
}
