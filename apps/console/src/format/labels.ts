import { t } from "~/i18n";
import { listOf } from "./list";
import { formatNumber } from "@logicplanes/kaeso-ui/format";

const titled = (s: string) => s.charAt(0).toUpperCase() + s.slice(1).replace(/_/g, " ");

export const joinList = (items: readonly string[]) => items.join(t("format.listSeparator", ", "));
/** Parts of a sentence, or a name and what is said of it, where `joinList` is for things of one kind. */
export const joinClauses = (...parts: readonly (string | false | undefined)[]) => parts.filter(Boolean).join(t("format.clauseSeparator", ", "));

const ERROR_KINDS: Record<string, () => string> = {
  invalid_request: () => t("format.errorKind.invalidRequest", "Invalid request"),
  authentication: () => t("format.errorKind.authentication", "Authentication"),
  permission_denied: () => t("format.errorKind.permissionDenied", "Permission denied"),
  not_found: () => t("format.errorKind.notFound", "Not found"),
  request_too_large: () => t("format.errorKind.requestTooLarge", "Request too large"),
  rate_limited: () => t("format.errorKind.rateLimited", "Rate limited"),
  overloaded: () => t("format.errorKind.overloaded", "Provider overloaded"),
  context_too_long: () => t("format.errorKind.contextTooLong", "Context too long"),
  content_filtered: () => t("format.errorKind.contentFiltered", "Content filtered"),
  unsupported: () => t("format.errorKind.unsupported", "Unsupported by the target format"),
  timeout: () => t("format.errorKind.timeout", "Timeout"),
  billing: () => t("format.errorKind.billing", "Billing"),
  provider_error: () => t("format.errorKind.providerError", "Provider error"),
  stream_interrupted: () => t("format.errorKind.streamInterrupted", "Stream interrupted"),
  client_disconnected: () => t("format.errorKind.clientDisconnected", "Client disconnected"),
  client_stalled: () => t("format.errorKind.clientStalled", "Client stalled"),
  shutdown: () => t("format.errorKind.shutdown", "Gateway shutdown"),
  session_stopped: () => t("format.errorKind.sessionStopped", "Session stopped"),
};
export const ERROR_KIND_IDS = Object.keys(ERROR_KINDS);
export const errorKindLabel = (kind: string) => ERROR_KINDS[kind]?.() ?? titled(kind);

export const DIALECTS: Record<string, string> = {
  anthropic_messages: "Anthropic Messages",
  openai_chat: "OpenAI Chat Completions",
  openai_responses: "OpenAI Responses",
  openai_embeddings: "OpenAI Embeddings",
  gemini: "Gemini API",
  gemini_embeddings: "Gemini Embeddings",
  openai_images: "OpenAI Images",
  minimax_images: "MiniMax Images",
  openai_speech: "OpenAI Speech",
  openai_transcriptions: "OpenAI Transcriptions",
  minimax_speech: "MiniMax Speech",
  elevenlabs: "ElevenLabs",
  openai_videos: "OpenAI Videos",
  xai_videos: "SpaceX Videos",
  minimax_videos: "MiniMax Videos",
  zai_videos: "Z.ai Videos",
  openrouter_videos: "OpenRouter Videos",
  veo: "Veo",
  gemini_interactions: "Gemini Interactions",
  dashscope: "DashScope",
  deepgram: "Deepgram",
  openai_decisions: "OpenAI Decisions",
  system_one: "System One",
  gemini_decisions: "Gemini Decisions",
  cohere_rerank: "Cohere Rerank",
  voyage_rerank: "Voyage Rerank",
  jina_rerank: "Jina Rerank",
  bedrock_converse: "Amazon Bedrock Converse",
  fal: "fal",
  replicate: "Replicate",
  cartesia: "Cartesia",
  assemblyai: "AssemblyAI",
};
export const dialectLabel = (d: string) => DIALECTS[d] ?? d;

/** What a key can call, in the words of the form that creates one. */
export function accessLabel(access: string, tools = false): string {
  const known = ["inference", "platform", "both"].includes(access);
  return listOf([
    ...(known ? [] : [titled(access)]),
    ...(access === "inference" || access === "both" ? [t("kaeso.createKey.inference", "Models")] : []),
    ...(tools ? [t("kaeso.createKey.tools", "Tools")] : []),
    ...(access === "platform" || access === "both" ? [t("kaeso.createKey.platform", "Platform API")] : []),
  ]);
}

const API = "API";
const SOURCES: Record<string, () => string> = {
  api: () => API,
  playground: () => t("logs.source.playground", "Playground"),
  eval: () => t("logs.source.eval", "Eval"),
  observed: () => t("logs.source.observed", "Observed"),
  route: () => t("logs.source.route", "Route"),
};
/** Where a logged request came from: an app's key, the playground, an eval, a report of a source, or an alias's route. */
export const sourceLabel = (s: string) => SOURCES[s]?.() ?? titled(s);

const KEY_STATES: Record<string, () => string> = {
  active: () => t("common.active", "Active"),
  disabled: () => t("format.keyState.disabled", "Disabled"),
  expired: () => t("common.expired", "Expired"),
  archived: () => t("common.archived", "Archived"),
};
export const keyStateLabel = (s: string) => KEY_STATES[s]?.() ?? titled(s);

const LIMIT_KINDS: Record<string, { label: () => string; unit: (currency: string) => string }> = {
  request_rate: { label: () => t("format.limitKind.requestRate", "Request rate"), unit: () => t("format.limitUnit.requestsPerMinute", "requests / min") },
  token_rate: { label: () => t("format.limitKind.tokenRate", "Token rate"), unit: () => t("format.limitUnit.tokensPerMinute", "tokens / min") },
  token_budget: { label: () => t("format.limitKind.tokenBudget", "Token budget"), unit: () => t("format.limitUnit.tokens", "tokens") },
  spend_budget: { label: () => t("format.limitKind.spendBudget", "Spend budget"), unit: (currency) => currency },
  request_budget: { label: () => t("format.limitKind.requestBudget", "Request budget"), unit: () => t("format.limitUnit.requests", "requests") },
  tool_call_rate: {
    label: () => t("format.limitKind.toolCallRate", "Tool call rate"),
    unit: () => t("format.limitUnit.toolCallsPerMinute", "tool calls / min"),
  },
  tool_call_budget: { label: () => t("format.limitKind.toolCallBudget", "Tool call budget"), unit: () => t("format.limitUnit.toolCalls", "tool calls") },
  duration: { label: () => t("format.limitKind.duration", "Duration"), unit: () => t("format.limitUnit.minutes", "minutes") },
};
const MEASURED_KINDS: Record<string, Record<string, () => string>> = {
  token_budget: {
    input: () => t("format.limitKind.inputTokenBudget", "Input token budget"),
    output: () => t("format.limitKind.outputTokenBudget", "Output token budget"),
    cached: () => t("format.limitKind.cachedTokenBudget", "Cached token budget"),
  },
  token_rate: {
    input: () => t("format.limitKind.inputTokenRate", "Input token rate"),
    output: () => t("format.limitKind.outputTokenRate", "Output token rate"),
    cached: () => t("format.limitKind.cachedTokenRate", "Cached token rate"),
  },
};
export const limitKindLabel = (k: string, measure?: string | null) =>
  (measure ? MEASURED_KINDS[k]?.[measure]?.() : undefined) ?? LIMIT_KINDS[k]?.label() ?? titled(k);
/** A limit's unit; a spend budget's is its currency. */
export const limitUnit = (k: string, currency = "USD") => LIMIT_KINDS[k]?.unit(currency) ?? "";

export interface LimitWindow {
  period: string;
  rolling?: number | null | undefined;
}

export function windowLength(period: string, count: number): string {
  return t("format.limit.window", "{unit, select, day {{count, plural, one {# day} other {# days}}} other {{count, plural, one {# hour} other {# hours}}}}", {
    unit: period === "day" ? "day" : "hour",
    count,
  });
}

type Described = {
  kind: string;
  period: string;
  amount: string;
  currency?: string | null | undefined;
  rolling?: number | null | undefined;
  measure?: string | undefined;
  /** A group's limit that each member has for themselves. */
  each_member?: boolean | undefined;
};

export function limitDescription(l: Described): string {
  const limit = kindDescription(l);
  return l.each_member ? t("format.limit.perMember", "{limit} per member", { limit }) : limit;
}

function kindDescription(l: Described): string {
  const amount = formatNumber(Number(l.amount), { maximumFractionDigits: 6 });
  const period = l.rolling ? "rolling" : l.period;
  const window = l.rolling ? windowLength(l.period, l.rolling) : "";
  const measure = l.measure ?? "all";
  switch (l.kind) {
    case "request_rate":
      return t("format.limit.requestRate", "request rate of {amount} requests per minute", { amount });
    case "token_rate":
      return t(
        "format.limit.tokenRate",
        "{measure, select, input {input } output {output } cached {cached } other {}}token rate of {amount} tokens per minute",
        { amount, measure },
      );
    case "tool_call_rate":
      return t("format.limit.toolCallRate", "tool call rate of {amount} tool calls per minute", { amount });
    case "tool_call_budget":
      return t("format.limit.toolCallBudget", "tool call budget of {amount} tool calls per session", { amount });
    case "duration":
      return t("format.limit.duration", "duration of {amount} minutes per session", { amount });
    case "token_budget":
      return t(
        "format.limit.tokenBudget",
        "{period, select, hour {hourly } day {daily } week {weekly } month {monthly } rolling {} session {} other {total }}{measure, select, input {input } output {output } cached {cached } other {}}token budget of {amount} tokens{period, select, rolling { over {window}} session { per session} other {}}",
        { period, amount, measure, window },
      );
    case "request_budget":
      return t(
        "format.limit.requestBudget",
        "{period, select, hour {hourly } day {daily } week {weekly } month {monthly } rolling {} session {} other {total }}request budget of {amount} requests{period, select, rolling { over {window}} session { per session} other {}}",
        { period, amount, window },
      );
    default:
      return t(
        "format.limit.spendBudget",
        "{period, select, hour {hourly } day {daily } week {weekly } month {monthly } rolling {} session {} other {total }}spend budget of {amount} {currency}{period, select, rolling { over {window}} session { per session} other {}}",
        { period, amount, currency: l.currency ?? "USD", window },
      );
  }
}

const PERIODS: Record<string, () => string> = {
  minute: () => t("format.limitPeriod.minute", "Per minute"),
  hour: () => t("format.limitPeriod.hour", "Per hour"),
  day: () => t("format.limitPeriod.day", "Per day"),
  week: () => t("format.limitPeriod.week", "Per week"),
  month: () => t("format.limitPeriod.month", "Per month"),
  total: () => t("format.limitPeriod.total", "In total"),
  session: () => t("format.limitPeriod.session", "Per session"),
};
export const periodLabel = (p: string) => PERIODS[p]?.() ?? titled(p);

export const windowLabel = (l: LimitWindow): string =>
  l.rolling ? t("format.limitPeriod.rolling", "Last {window}", { window: windowLength(l.period, l.rolling) }) : periodLabel(l.period);

const SESSION_METHODS: Record<string, () => string> = {
  password: () => t("format.sessionMethod.password", "Password"),
  magic_link: () => t("format.sessionMethod.magicLink", "Sign-in link"),
  oidc: () => "SSO",
  setup: () => t("format.sessionMethod.setup", "Setup"),
  signup: () => t("format.sessionMethod.signup", "Sign-up"),
};
export const sessionMethodLabel = (m: string) => SESSION_METHODS[m]?.() ?? titled(m);

const USER_STATES: Record<string, () => string> = {
  active: () => t("common.active", "Active"),
  deactivated: () => t("format.userState.deactivated", "Deactivated"),
  deleted: () => t("format.userState.deleted", "Deleted"),
};
export const userStateLabel = (s: string) => USER_STATES[s]?.() ?? titled(s);

const INVITE_STATES: Record<string, () => string> = {
  pending: () => t("format.inviteState.pending", "Pending"),
  accepted: () => t("format.inviteState.accepted", "Accepted"),
  revoked: () => t("common.revoked", "Revoked"),
  expired: () => t("common.expired", "Expired"),
};
export const inviteStateLabel = (s: string) => INVITE_STATES[s]?.() ?? titled(s);

type ToolTone = "neutral" | "danger" | "warning";
export const TOOL_CALL_STATUSES = ["ok", "error", "refused"] as const;
const TOOL_STATUS: Record<string, { tone: ToolTone; label: () => string }> = {
  ok: { tone: "neutral", label: () => t("logs.tools.status.ok", "Called") },
  error: { tone: "danger", label: () => t("logs.tools.status.error", "Failed") },
  refused: { tone: "warning", label: () => t("logs.tools.status.refused", "Refused") },
};
export const toolCallStatus = (s: string): { tone: ToolTone; label: string } => {
  const found = TOOL_STATUS[s];
  return found ? { tone: found.tone, label: found.label() } : { tone: "warning", label: s };
};

const TOOL_ERRORS: Record<string, () => string> = {
  denied: () => t("logs.tools.error.denied", "Caller may not use the tool"),
  limited: () => t("logs.tools.error.limited", "Tool call rate reached"),
  tool_off: () => t("logs.tools.error.toolOff", "Tool is off"),
  tool_changed: () => t("logs.tools.error.toolChanged", "Tool waits for review"),
  upstream_auth: () => t("logs.tools.error.upstreamAuth", "Server sign-in failed"),
  upstream_unreachable: () => t("logs.tools.error.upstreamUnreachable", "Server unreachable"),
  upstream_error: () => t("logs.tools.error.upstreamError", "Server or tool error"),
  timeout: () => t("logs.tools.error.timeout", "Server too slow"),
  too_large: () => t("logs.tools.error.tooLarge", "Answer too large"),
};
export const TOOL_ERROR_TYPES = Object.keys(TOOL_ERRORS);
export const toolErrorLabel = (e: string) => TOOL_ERRORS[e]?.() ?? e;
