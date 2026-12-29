import { TrippedBadge } from "./agent-tripped";
import type { ReactNode } from "react";
import { Badge, Icon, CopyButton, ProviderBadge, StatusCode, Text, Tooltip, col, icons, useProviderTile } from "@logicplanes/kaeso-ui";
import { dateFormatter, formatNumber, formatPercent, formatTimeZone, formatTokens } from "@logicplanes/kaeso-ui/format";
import { timeTaken } from "~/format/time-taken";
import type { ExternalSourceView, LogView, Party } from "~/api/generated/types";
import { dialectLabel, errorKindLabel, sourceLabel } from "~/format/labels";
import { shownCost } from "~/format/currency";
import { locale, t, type Locale } from "~/i18n";
import { common } from "~/i18n/common";
import { inputTokens, totalTokens } from "~/kaeso/tokens";
import { mediaCount, mediaLabel, mediaShort } from "./media";
import { ReportedBy } from "../sources/reported-by";
import { isDecisionDialect } from "./decision-dialects";
import { namedScore } from "./scores";
import { readStoredJson, writeStored } from "~/storage";
import { CodeText } from "~/kaeso/code-text";
import { logMessage, useGatewayErrors } from "./messages";
import type { LiveRow, Output } from "./running";
import { RunningDuration, RunningStatus, RunningTokens, phaseLabel } from "./running-cells";

export const COLUMNS = [
  "time",
  "status",
  "endpoint",
  "model",
  "provider",
  "stream",
  "duration",
  "ttfb",
  "tokens",
  "cost",
  "key",
  "source",
  "principal",
  "request",
  "agent",
  "client",
  "alias",
  "formats",
  "cache",
  "fallbacks",
  "upstream",
  "feedback",
] as const;
export type ColumnId = (typeof COLUMNS)[number];
export const columnLabel = (id: ColumnId): string =>
  ({
    time: t("logs.column.started", "Started"),
    status: common.status(),
    endpoint: t("logs.column.endpoint", "Endpoint"),
    model: common.model(),
    provider: common.provider(),
    stream: t("logs.column.stream", "Stream"),
    duration: t("logs.column.duration", "Duration"),
    ttfb: t("logs.column.firstByte", "First byte"),
    tokens: common.tokens(),
    cost: common.cost(),
    key: t("logs.column.key", "Key"),
    source: t("logs.filter.source", "Source"),
    principal: t("logs.column.principal", "Principal"),
    request: t("logs.column.requestId", "Request id"),
    agent: t("logs.column.userAgent", "User agent"),
    client: t("logs.column.clientIp", "Client IP"),
    alias: t("logs.column.alias", "Alias"),
    formats: t("logs.column.formats", "Formats"),
    cache: t("logs.column.responseCache", "Response cache"),
    fallbacks: t("logs.column.fallbacks", "Fallbacks"),
    upstream: t("logs.column.upstreamRequest", "Upstream request"),
    feedback: t("logs.feedback.title", "Feedback"),
  })[id];
const DAY_TIME_WIDTH: Record<Locale, number> = { en: 148, de: 156, "zh-CN": 160 };
const SHORT_DAY_TIME_WIDTH: Record<Locale, number> = { en: 128, de: 136, "zh-CN": 144 };
const TIME_WIDTH: Record<Locale, number> = { en: 128, de: 128, "zh-CN": 144 };
const STACKED_WIDTH: Record<Locale, number> = { en: 88, de: 88, "zh-CN": 96 };
const PHONE_TIME_WIDTH = 96;
const PROVIDER_WIDTH = 144;
const MODEL_WIDTH = 276;
const NARROW_MODEL_WIDTH = 160;
const NARROW_BELOW = 800;
const PHONE_FIGURES_WIDTH = 120;

/** The shorter way to write a count: "2,12 Tsd." is longer than "2.124", and the cell would cut what comes after it. */
const briefTokens = (n: number) => {
  const short = formatTokens(n);
  const whole = formatNumber(n);
  return whole.length < short.length ? whole : short;
};

/** What a phone's two-line rows hold in two columns: the request on the left, its cost over its tokens on the right. */
const PHONE_REQUEST: readonly ColumnId[] = ["model", "time", "status", "provider", "duration"];
const PHONE_FIGURES: readonly ColumnId[] = ["cost", "tokens"];

/** The columns a table draws of those chosen: a phone folds the main ones into two, the rest stay their own. */
export function drawnColumns(shown: readonly ColumnId[], layout: LogsLayout): ColumnId[] {
  if (layout !== "phone") return COLUMNS.filter((c) => shown.includes(c) && !(c === "provider" && providerInModel(layout, shown)));
  const some = (folded: readonly ColumnId[]) => folded.some((c) => shown.includes(c));
  return [
    ...(some(PHONE_REQUEST) ? (["model"] as const) : []),
    ...COLUMNS.filter((c) => shown.includes(c) && !PHONE_REQUEST.includes(c) && !PHONE_FIGURES.includes(c)),
    ...(some(PHONE_FIGURES) ? (["cost"] as const) : []),
  ];
}

export type LogsLayout = "wide" | "medium" | "narrow" | "phone";

function timeWidth(spansDays: boolean, layout: LogsLayout): number {
  if (layout === "phone" && spansDays) return STACKED_WIDTH[locale()];
  if (layout === "phone") return PHONE_TIME_WIDTH;
  if (!spansDays) return TIME_WIDTH[locale()];
  return (layout === "narrow" ? SHORT_DAY_TIME_WIDTH : DAY_TIME_WIDTH)[locale()];
}

const ROW_END_RESERVE = 48;
const STATUS_WIDTH = 80;
const KEPT_WIDTHS = { duration: 104, tokens: 184, cost: 120 } as const;

export function logsLayout(width: number, phone: boolean, spansDays: boolean, shown: readonly ColumnId[]): LogsLayout {
  if (phone) return "phone";
  if (!width) return "wide";
  if (width < NARROW_BELOW) return "narrow";
  const kept = (Object.keys(KEPT_WIDTHS) as (keyof typeof KEPT_WIDTHS)[]).filter((c) => shown.includes(c));
  const full =
    ROW_END_RESERVE +
    (shown.includes("time") ? timeWidth(spansDays, "wide") : 0) +
    (shown.includes("status") ? STATUS_WIDTH : 0) +
    (shown.includes("model") ? MODEL_WIDTH : 0) +
    (shown.includes("provider") ? PROVIDER_WIDTH : 0) +
    kept.reduce((sum, c) => sum + KEPT_WIDTHS[c], 0);
  return width < full ? "medium" : "wide";
}

function zoneName(timeZone: string | undefined): string {
  const parts = new Intl.DateTimeFormat(locale() === "en" ? "en-GB" : locale(), { timeZoneName: "short", ...(timeZone ? { timeZone } : {}) }).formatToParts(
    new Date(),
  );
  return parts.find((p) => p.type === "timeZoneName")?.value ?? "UTC";
}
// Shown only once someone turns them on under the display options.
const OPTIONAL: readonly ColumnId[] = ["source", "request", "agent", "client", "alias", "formats", "cache", "fallbacks", "upstream", "feedback"];
const DEFAULT_COLUMNS: ColumnId[] = COLUMNS.filter((c) => !OPTIONAL.includes(c));

const CACHE_VERDICTS: Record<NonNullable<LogView["response_cache"]>, () => string> = {
  hit: () => t("logs.cache.hit", "Hit"),
  miss: () => t("logs.cache.miss", "Miss"),
  bypass: () => t("logs.cache.bypass", "Bypass"),
};

const COLUMNS_KEY = "kaeso:logs-columns";

export function storedColumns(): ColumnId[] {
  const v = readStoredJson(COLUMNS_KEY);
  return Array.isArray(v) ? (v.filter((c) => (COLUMNS as readonly string[]).includes(c)) as ColumnId[]) : DEFAULT_COLUMNS;
}

export function storeColumns(next: ColumnId[]): void {
  writeStored(COLUMNS_KEY, JSON.stringify(next));
}

export const hasFirstColumns = (chosen: readonly ColumnId[]) => chosen.length === DEFAULT_COLUMNS.length && DEFAULT_COLUMNS.every((c) => chosen.includes(c));

/** Forgets the choice, so that a column a later release shows at first shows here too. */
export function firstColumns(): ColumnId[] {
  writeStored(COLUMNS_KEY, null);
  return DEFAULT_COLUMNS;
}

/** The start time in the console's time zone; a page that keeps its columns passes the zone so a new one builds them again. */
export function startedColumn<T extends { started_at: string }>(spansDays: boolean, layout: LogsLayout, timeZone = formatTimeZone()) {
  const stacked = layout === "phone" && spansDays;
  const zone = timeZone ? { timeZone } : {};
  const format = (iso: string, parts: Intl.DateTimeFormatOptions) => dateFormatter({ ...parts, hourCycle: "h23", ...zone }, locale())(iso);
  const clock = (iso: string) => format(iso, { hour: "2-digit", minute: "2-digit", ...(layout === "narrow" && spansDays ? {} : { second: "2-digit" }) });
  // Joined here: Safari's English says "25 Dec at 09:41", and the column would cut the minutes.
  const time = (iso: string) =>
    spansDays ? `${format(iso, { day: "numeric", month: "short" })}${locale() === "zh-CN" ? " " : ", "}${clock(iso)}` : clock(iso);
  return col.custom(
    {
      id: "time",
      header: layout === "phone" ? columnLabel("time") : t("logs.column.startedIn", "Started ({zone})", { zone: zoneName(timeZone) }),
      size: timeWidth(spansDays, layout),
      priority: 1,
    },
    (r: T) => r.started_at,
    (v) =>
      stacked ? (
        <time dateTime={v} className="flex flex-col">
          <Text tabular>{format(v, { hour: "2-digit", minute: "2-digit" })}</Text>
          <Text variant="small" tone="secondary">
            {format(v, { day: "numeric", month: "short" })}
          </Text>
        </time>
      ) : (
        <Text tabular>
          <time dateTime={v}>{time(v)}</time>
        </Text>
      ),
  );
}

export const providerInModel = (layout: LogsLayout, shown: readonly ColumnId[]) =>
  shown.includes("provider") && shown.includes("model") && (layout === "medium" || layout === "narrow");

export function logColumns({
  spansDays,
  layout = "wide",
  withProvider = false,
  keyName,
  partyName,
  providerName,
  sourceOf,
  timeZone,
  output,
  shown = COLUMNS,
}: {
  spansDays: boolean;
  /** The columns chosen, of which a phone's rows show those they fold. */
  shown?: readonly ColumnId[] | undefined;
  /** Output so far of the requests that still run, which their rows count up from. */
  output?: ReadonlyMap<string, Output> | undefined;
  timeZone?: string | undefined;
  layout?: LogsLayout | undefined;
  withProvider?: boolean | undefined;
  keyName: (id: string) => string;
  partyName: (p: Party) => string;
  providerName: (id: string) => string;
  /** The source that reported an observed request, when the person may see the project's sources. */
  sourceOf: (id: string | null | undefined) => ExternalSourceView | undefined;
}) {
  const phone = layout === "phone";
  return {
    time: startedColumn<LiveRow>(spansDays, layout, timeZone),
    status: col.custom(
      { id: "status", header: columnLabel("status"), size: STATUS_WIDTH, priority: 1 },
      (r: LiveRow) => r.status,
      (v, r) => (r.running ? <RunningStatus running={r.running} /> : <StatusCode code={v} />),
    ),
    endpoint: col.mono({ id: "endpoint", header: columnLabel("endpoint"), size: phone ? 184 : 152, priority: 3 }, (r: LiveRow) => r.endpoint),
    model: col.custom(
      {
        id: "model",
        header: phone ? t("logs.inspector.title", "Request") : columnLabel("model"),
        size: layout === "narrow" || phone ? NARROW_MODEL_WIDTH : MODEL_WIDTH,
        // On two lines the endpoint gives way before a model's name is cut.
        minWidth: phone ? 232 : 104,
        priority: 1,
        grow: true,
      },
      (r: LiveRow) => r.model,
      (_v, r) => {
        const mark = r.provider ? <ProviderMark provider={r.provider} name={providerName(r.provider)} model={r.model || undefined} /> : null;
        return phone ? (
          <PhoneRequest
            row={r}
            shown={shown}
            provider={shown.includes("provider") ? mark : null}
            name={providerName(r.provider)}
            started={r.error_kind ? shortStarted(r.started_at, spansDays, timeZone) : startedText(r.started_at, spansDays, timeZone)}
          />
        ) : (
          <ModelCell row={r} providerName={providerName} provider={withProvider ? mark : null} />
        );
      },
    ),
    provider: col.custom(
      { id: "provider", header: columnLabel("provider"), size: PROVIDER_WIDTH, priority: 1 },
      (r: LiveRow) => r.provider,
      (v) => (v ? <ProviderBadge provider={v} name={providerName(v)} withName size="sm" /> : null),
    ),
    stream: col.custom(
      { id: "stream", header: columnLabel("stream"), size: 104, priority: 4 },
      (r: LiveRow) => r.stream,
      (v) => (v ? <Badge>{t("logs.streamPill", "Stream")}</Badge> : null),
    ),
    duration: col.custom(
      { id: "duration", header: columnLabel("duration"), size: KEPT_WIDTHS.duration, priority: 2 },
      (r: LiveRow) => r.duration_ms ?? null,
      (v, r) => (r.running ? <RunningDuration running={r.running} /> : v === null ? "—" : timeTaken(v)),
      { align: "end" },
    ),
    ttfb: col.custom(
      { id: "ttfb", header: columnLabel("ttfb"), size: 104, priority: 4 },
      (r: LiveRow) => r.ttfb_ms ?? null,
      (v) => (v === null ? "—" : timeTaken(v)),
      { align: "end" },
    ),
    tokens: col.custom(
      { id: "tokens", header: t("logs.column.tokensInOutCached", "Tokens in / out · cached"), size: KEPT_WIDTHS.tokens, priority: 2 },
      (r: LiveRow) => totalTokens(r.usage),
      (_v, r) => (r.running && output ? <RunningTokens row={r} output={output} /> : <TokensCell row={r} />),
      { align: "end" },
    ),
    cost: col.custom(
      {
        id: "cost",
        header: columnLabel(phone && !shown.includes("cost") ? "tokens" : "cost"),
        size: phone ? PHONE_FIGURES_WIDTH : KEPT_WIDTHS.cost,
        priority: phone ? 1 : 2,
      },
      (r: LiveRow) => shownCost(r).amount,
      (_v, r) => (phone ? <PhoneFigures row={r} shown={shown} output={output} /> : <Cost row={r} />),
      { align: "end" },
    ),
    // An observed request came with no key of Kaeso's; the source that reported it stands in.
    key: col.custom(
      { id: "key", header: columnLabel("key"), size: 152, priority: 3 },
      (r: LiveRow) => r.key_id ?? null,
      (v, r) => (v ? keyName(v) : r.source_id ? <ReportedBy source={sourceOf(r.source_id)} /> : "—"),
    ),
    source: col.custom(
      { id: "source", header: columnLabel("source"), size: 184, priority: 5 },
      (r: LiveRow) => r.source_id ?? r.source,
      (_v, r) => (r.source_id ? <ReportedBy source={sourceOf(r.source_id)} /> : sourceLabel(r.source)),
    ),
    principal: col.custom(
      { id: "principal", header: columnLabel("principal"), size: 152, priority: 4 },
      (r: LiveRow) => r.principal_id,
      (_v, r) => partyName({ kind: r.principal_kind === "service_account" ? "service_account" : "user", id: r.principal_id }),
    ),
    request: col.custom(
      { id: "request", header: columnLabel("request"), size: 248, priority: 5 },
      (r: LiveRow) => r.id,
      (v) => <CopyButton display="inline" value={v} label={t("logs.copyRequestId", "Copy request id")} />,
    ),
    agent: col.text({ id: "agent", header: columnLabel("agent"), size: 200, priority: 5 }, (r: LiveRow) => r.user_agent),
    client: col.custom(
      { id: "client", header: columnLabel("client"), size: 136, priority: 5 },
      (r: LiveRow) => r.client_ip,
      (v) => <Text mono>{v}</Text>,
    ),
    alias: col.text({ id: "alias", header: columnLabel("alias"), size: 136, priority: 5 }, (r: LiveRow) => r.alias ?? ""),
    // The app's format, and the provider's after an arrow when Kaeso translated.
    formats: col.text({ id: "formats", header: columnLabel("formats"), size: 240, priority: 5 }, (r: LiveRow) =>
      r.egress_dialect && r.egress_dialect !== r.ingress_dialect
        ? `${dialectLabel(r.ingress_dialect)} → ${dialectLabel(r.egress_dialect)}`
        : dialectLabel(r.ingress_dialect),
    ),
    cache: col.text({ id: "cache", header: columnLabel("cache"), size: 120, priority: 5 }, (r: LiveRow) =>
      r.response_cache ? CACHE_VERDICTS[r.response_cache]() : "",
    ),
    fallbacks: col.custom(
      { id: "fallbacks", header: columnLabel("fallbacks"), size: 104, priority: 5 },
      // A try the step made again isn't a fallback; the inspector lists both.
      (r: LiveRow) => r.fallbacks.filter((f) => !f.retried).length,
      (v) => (v > 0 ? formatNumber(v) : null),
      { align: "end" },
    ),
    upstream: col.custom(
      { id: "upstream", header: columnLabel("upstream"), size: 248, priority: 5 },
      (r: LiveRow) => r.upstream_request_id,
      (v) => (v ? <CopyButton display="inline" value={v} label={t("logs.copyUpstreamRequestId", "Copy the provider's request id")} /> : null),
    ),
    feedback: col.text({ id: "feedback", header: columnLabel("feedback"), size: 200, priority: 4 }, (r: LiveRow) =>
      r.feedback.map(namedScore).join(t("orgHome.listSeparator", ", ")),
    ),
  };
}

function Cost({ row }: { row: LiveRow }) {
  if (row.running) return <Text tone="tertiary">—</Text>;
  if (!row.cost_known) return <Text tone="secondary">{t("kaeso.usage.costUnknown", "Unknown")}</Text>;
  const cost = shownCost(row);
  return <Text tabular>{cost.money.request(cost.amount)}</Text>;
}

export function startedText(iso: string, spansDays: boolean, timeZone = formatTimeZone()): string {
  return dateFormatter(
    {
      ...(spansDays ? { day: "numeric", month: "short" } : { second: "2-digit" }),
      hour: "2-digit",
      minute: "2-digit",
      hourCycle: "h23",
      ...(timeZone ? { timeZone } : {}),
    },
    locale(),
  )(iso);
}

/** The start beside a reason, whole but short: the clock for today's requests, or where the list has one day alone, and the day for any other. */
function shortStarted(iso: string, spansDays: boolean, timeZone = formatTimeZone()): string {
  const zone = timeZone ? { timeZone } : {};
  const day = dateFormatter({ day: "numeric", month: "short", ...zone }, locale());
  const clock = !spansDays || (day(iso) === day(new Date()) && Date.now() - Date.parse(iso) < 2 * 86_400_000);
  return clock ? dateFormatter({ hour: "2-digit", minute: "2-digit", hourCycle: "h23", ...zone }, locale())(iso) : day(iso);
}

/** A phone's row: the model over its status, its start and how long it took, or how it failed. */
function PhoneRequest({
  row,
  shown,
  provider,
  name,
  started,
}: {
  row: LiveRow;
  shown: readonly ColumnId[];
  provider: ReactNode;
  name: string;
  started: string;
}) {
  const took = row.duration_ms ?? null;
  // On a list of thousands, 200 beside a model says nothing; what went wrong or still runs does. The open request always says it.
  const status = shown.includes("status") && (!!row.running || row.status >= 400 || !shown.includes("model"));
  return (
    <span className="flex w-full min-w-0 flex-col gap-3">
      <span className="flex min-w-0 items-center gap-8">
        {provider}
        {"agent_tripped" in row && row.agent_tripped[0] && <TrippedBadge tripped={row.agent_tripped[0]} />}
        {shown.includes("model") ? (
          <Text mono variant="small" truncate tone={row.model ? undefined : "secondary"}>
            {row.model || row.requested_model || row.endpoint}
          </Text>
        ) : (
          provider && <Text truncate>{name}</Text>
        )}
      </span>
      <span className="flex min-w-0 whole-pieces items-center gap-x-6">
        {(status || row.error_kind) && (
          <span className="flex max-w-full min-w-0 items-center gap-6">
            {status && (row.running ? <RunningStatus running={row.running} /> : <StatusCode code={row.status} />)}
            {row.error_kind && (
              <Text variant="small" tone="secondary" truncate>
                {errorKindLabel(row.error_kind)}
              </Text>
            )}
          </span>
        )}
        {shown.includes("time") && (
          <Text variant="small" tone="secondary" tabular className="shrink-0">
            <time dateTime={row.started_at}>{started}</time>
          </Text>
        )}
        {!row.error_kind && shown.includes("duration") && (
          <Text variant="small" tone="secondary" tabular className={shown.includes("time") ? "shrink-0 max-[374px]:hidden" : "shrink-0"}>
            {row.running ? <RunningDuration running={row.running} bare /> : took === null ? "—" : timeTaken(took)}
          </Text>
        )}
      </span>
    </span>
  );
}

function PhoneFigures({ row, shown, output }: { row: LiveRow; shown: readonly ColumnId[]; output: ReadonlyMap<string, Output> | undefined }) {
  const u = row.usage;
  return (
    <span className="flex min-w-0 flex-col items-end gap-3">
      {shown.includes("cost") && <Cost row={row} />}
      {shown.includes("tokens") && (
        <Text variant="small" tone="secondary" tabular truncate className="max-w-full">
          {row.running && output ? (
            <RunningTokens row={row} output={output} />
          ) : row.media && totalTokens(u) === 0 ? (
            mediaShort(row.media)
          ) : (
            `${u.estimated ? "≈ " : ""}${briefTokens(inputTokens(u))} / ${briefTokens(u.output_tokens)}`
          )}
        </Text>
      )}
    </span>
  );
}

const errorTone = (row: LogView) => (row.error_kind === "client_disconnected" ? "neutral" : row.status >= 500 ? "danger" : "warning");

// The resolved model only: a requested name can be a client's alias or a route that went to another maker.
function ProviderMark({ provider, name, model }: { provider: string; name: string; model: string | undefined }) {
  const { label } = useProviderTile({ provider, name, model });
  return (
    <Tooltip content={label}>
      <Text tabIndex={0} role="img" aria-label={label} className="flex shrink-0">
        <ProviderBadge provider={provider} model={model} size="sm" decorative />
      </Text>
    </Tooltip>
  );
}

const TOLD_SOURCES = new Set(["playground", "eval", "observed", "route"]);

function ModelCell({ row, providerName, provider }: { row: LiveRow; providerName: (id: string) => string; provider: ReactNode }) {
  // The texts are many and come after the rows: asked for here, only a request that failed is drawn again for them, not the table.
  const errors = useGatewayErrors(!!row.error_message);
  const message = logMessage(errors, row.error_message, row.provider, providerName);
  const running = row.running && !row.running.ended ? row.running : undefined;
  const aliased = !!row.model && row.requested_model !== row.model && !row.requested_model.endsWith(`/${row.model}`);
  return (
    <span className="@container flex w-full min-w-0 items-center gap-8">
      {provider}
      {"agent_tripped" in row && row.agent_tripped[0] && <TrippedBadge tripped={row.agent_tripped[0]} />}
      {/* A request that never reached a model shows the name the app sent. */}
      {(row.model || row.requested_model) && (
        <Text mono variant="small" truncate tone={row.model ? undefined : "secondary"}>
          {row.model || row.requested_model}
        </Text>
      )}
      {running && (
        <Text variant="small" tone="secondary" truncate className="hidden min-w-0 shrink @cell-sm:block">
          {running.tries > 1 && running.phase !== "retrying" && running.phase !== "falling_back"
            ? t("logs.running.phaseAfterTries", "{phase} · try {count}", { phase: phaseLabel(running.phase), count: running.tries })
            : phaseLabel(running.phase)}
        </Text>
      )}
      {row.error_kind && (
        <Badge tone={errorTone(row)} className="hidden @cell-sm:inline-block">
          {errorKindLabel(row.error_kind)}
        </Badge>
      )}
      {TOLD_SOURCES.has(row.source) && (
        <Badge className={row.error_kind ? "hidden @min-[272px]:inline-block" : "hidden @cell-sm:inline-block"}>{sourceLabel(row.source)}</Badge>
      )}
      {aliased && (
        <Text mono variant="small" tone="secondary" truncate className="hidden max-w-240 @cell-lg:block">
          {t("logs.fromModel", "from {model}", { model: row.requested_model })}
        </Text>
      )}
      {message && (
        <Text variant="small" tone="secondary" truncate className="hidden min-w-0 flex-1 basis-0 @cell-lg:block">
          <CodeText
            text={message.provider ? t("logs.providerSaid", "{provider}: {message}", { provider: message.provider, message: message.text }) : message.text}
          />
        </Text>
      )}
    </span>
  );
}

const EMBEDDINGS_DIALECTS: readonly string[] = ["openai_embeddings", "gemini_embeddings"];

export const isEmbedding = (row: Pick<LogView, "ingress_dialect" | "egress_dialect">) =>
  EMBEDDINGS_DIALECTS.includes(row.ingress_dialect) || (row.egress_dialect !== null && EMBEDDINGS_DIALECTS.includes(row.egress_dialect));

export const isDecision = (row: Pick<LogView, "ingress_dialect">) => isDecisionDialect(row.ingress_dialect);

const RERANK_DIALECTS: readonly string[] = ["cohere_rerank", "voyage_rerank", "jina_rerank"];

/** Whether the request was a rerank request, which no provider caches. */
export const isRerank = (row: Pick<LogView, "ingress_dialect" | "egress_dialect">) =>
  RERANK_DIALECTS.includes(row.ingress_dialect) || (row.egress_dialect !== null && RERANK_DIALECTS.includes(row.egress_dialect));

export const cachedShare = (u: LogView["usage"]): number | null => {
  const input = inputTokens(u);
  return input > 0 ? u.cache_read_tokens / input : null;
};

export const sentWithoutBreakpoint = (row: LogView) =>
  row.cache_breakpoints === 0 && inputTokens(row.usage) > 0 && row.usage.cache_read_tokens === 0 && row.usage.cache_write_tokens === 0;

function TokensCell({ row }: { row: LogView }) {
  const u = row.usage;
  if (row.media && totalTokens(u) === 0) {
    return (
      <Tooltip content={t("logs.media.hint", "{label}: {units}", { label: mediaLabel(row.media.unit), units: mediaCount(row.media) })}>
        <Text tabular tabIndex={0} truncate>
          {mediaShort(row.media)}
        </Text>
      </Tooltip>
    );
  }
  const share = isEmbedding(row) || isRerank(row) ? null : cachedShare(u);
  const unmarked = sentWithoutBreakpoint(row);
  const detail = [
    unmarked && t("logs.tokens.noBreakpoint", "Sent without a cache breakpoint, and nothing was cached"),
    u.cache_read_tokens && t("logs.tokens.cacheRead", "{count} cache read", { count: formatNumber(u.cache_read_tokens) }),
    u.cache_write_tokens && t("logs.tokens.cacheWrite", "{count} cache write", { count: formatNumber(u.cache_write_tokens) }),
    u.reasoning_tokens && t("logs.tokens.reasoning", "{count} reasoning", { count: formatNumber(u.reasoning_tokens) }),
    isDecision(row) && t("logs.tokens.decision", "A decision; its output tokens cost nothing"),
  ].filter(Boolean);
  if (u.estimated) detail.unshift(t("logs.tokens.estimated", "Estimated: the stream ended before the provider's final count"));
  const text = `${u.estimated ? "≈ " : ""}${formatNumber(inputTokens(u))} / ${formatNumber(u.output_tokens)}`;
  const content = (
    <span className="inline-flex items-baseline gap-6">
      <Text tabular>{text}</Text>
      {share !== null && (
        <Text variant="small" tone={unmarked ? "warning" : "secondary"} tabular className="inline-flex items-center gap-4">
          {"· "}
          {unmarked && <Icon icon={icons.warning} size="xs" label={t("logs.inspector.noBreakpoint", "No cache breakpoint")} />}
          {formatPercent(share, 0)}
        </Text>
      )}
    </span>
  );
  return detail.length ? (
    <Tooltip content={detail.join(" · ")}>
      <Text tabIndex={0}>{content}</Text>
    </Tooltip>
  ) : (
    content
  );
}
