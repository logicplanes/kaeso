import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode, type RefObject } from "react";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AppFrame,
  Button,
  DataTable,
  DialogScope,
  DisplayOptions,
  Empty,
  Toolbar,
  icons,
  useProviderGroups,
  type DataTableProps,
  type FilterChipChoice,
  type FilterChipProps,
  type IconData,
} from "@logicplanes/kaeso-ui";
import { useModelGroups } from "@logicplanes/kaeso-ui/playground";
import { isApiError } from "~/api/errors";
import { ENDPOINTS, logErrorsQuery, logsInfiniteQuery, type LogFilters } from "~/api/queries/logs";
import type { CatalogueModelView, ErrorGroupView, LogView } from "~/api/generated/types";
import { filtersOf, messagePrefix } from "./error-filters";
import { requestClassChoices, sessionAgentChoices, sessionChoices, sessionPromptChoices } from "./client-sessions";
import { clientLabel } from "~/format/clients";
import { guardrailActionLabel } from "~/format/guardrails";
import { aliasesQuery, catalogueQuery } from "~/api/queries/models";
import { formatDuration, formatISODate, formatNumber, formatTimeZone } from "@logicplanes/kaeso-ui/format";
import { DIALECTS, ERROR_KIND_IDS, dialectLabel, errorKindLabel, sourceLabel } from "~/format/labels";
import { useOrgMoney } from "~/kaeso/org-money";
import { useOrgPrices } from "~/kaeso/org-prices";
import { redactTokens } from "~/format/key-secret";
import { catalogueModelOption } from "~/kaeso/model-options";
import { useModelPickerProviders, useProviderFilterOptions, useProviders } from "~/kaeso/providers";
import { showExportProgress } from "~/shell/export-job";
import { ProjectHeader } from "~/shell/project-header";
import { keepInProject, useLoading } from "~/shell/use-loading";
import { usePhone } from "~/shell/use-phone";
import { usePartyName } from "../keys/party";
import { useSourceNames } from "../sources/names";
import {
  COLUMNS,
  columnLabel,
  drawnColumns,
  firstColumns,
  hasFirstColumns,
  logColumns,
  logsLayout,
  providerInModel,
  storeColumns,
  storedColumns,
  type ColumnId,
} from "./columns";
import { cacheLabel, outcomeLabel } from "./export";
import { scrollParentOf, useLiveLogs } from "./live";
import { mergeRunning, runningMatch, useRunningRows, type LiveRow, type Output } from "./running";
import { RunningAnnouncer } from "./running-cells";
import { Reach, onPress, useReach } from "~/shell/on-press";
import { CommonErrors, LogBody, LogInspector, SessionSummary, ToolCallsPage } from "./parts";
import { LogVolume } from "./volume";
import { PhoneActions } from "~/kaeso/phone-actions";
import { useGroupNames } from "./groups";
import { KindSwitch } from "./kind-switch";
import {
  ClientChoices,
  useDensity,
  densityRow,
  FilterToolbar,
  type FilterDef,
  IdSearch,
  LiveButton,
  RangeControls,
  useLoadMoreNearEnd,
  usePartyFilters,
  useRowStepping,
  type ValuesChip,
} from "./toolbar";
import { useGatewayErrors } from "./messages";
import { useProjectRights } from "~/auth/rights";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { Late } from "~/shell/late";
import { patchSearch, type SearchPatch } from "~/search";

const ExportDialog = onPress(
  () => import("./export-dialog"),
  (m) => m.ExportDialog,
);
const FromLogsDialog = onPress(
  () => import("../datasets/from-logs-dialog"),
  (m) => m.FromLogsDialog,
);

export type LogsSearch = LogFilters & {
  log?: string;
  live?: boolean;
  kind?: "tools";
  call?: string;
  call_status?: "ok" | "error" | "refused";
  call_tool?: string;
  call_server?: string;
  call_error?: string;
};

const STATUSES = [200, 400, 401, 403, 404, 408, 413, 422, 429, 499, 500, 502, 503, 504, 529];
// Amounts a request may cost at least, in the organization's currency, from a cent upwards.
const MIN_COSTS = ["0.01", "0.1", "1", "10"];
type FlagFilterId = "fell_back";
type FilterId =
  | "key"
  | "member"
  | "group"
  | "model"
  | "requested_model"
  | "provider"
  | "alias"
  | "route_label"
  | "ingress"
  | "egress"
  | "endpoint"
  | "status"
  | "error"
  | "stream"
  | "source"
  | "source_id"
  | "min_cost"
  | "failed"
  | "response_cache"
  | "min_duration_ms"
  | "tag"
  | "feedback"
  | "min_score"
  | "max_score"
  | "prompt"
  | "prompt_version"
  | "error_message"
  | "client"
  | "guardrail_action"
  | "client_session"
  | "client_prompt"
  | "client_agent"
  | "client_request_class"
  | "repository"
  | "branch"
  | FlagFilterId;
type ChoiceFilterId = Exclude<FilterId, FlagFilterId>;
const isChoice = (id: string): id is ChoiceFilterId => id !== "fell_back";
const FILTER_IDS: FilterId[] = [
  "key",
  "member",
  "group",
  "model",
  "requested_model",
  "provider",
  "alias",
  "route_label",
  "fell_back",
  "ingress",
  "egress",
  "endpoint",
  "status",
  "failed",
  "error",
  "error_message",
  "stream",
  "source",
  "source_id",
  "client",
  "client_session",
  "client_prompt",
  "client_agent",
  "client_request_class",
  "repository",
  "branch",
  "response_cache",
  "min_duration_ms",
  "min_cost",
  "tag",
  "feedback",
  "min_score",
  "max_score",
  "prompt",
  "prompt_version",
  "guardrail_action",
];
// Scores a request's feedback may reach at least or stay at most, from 0 to 1.
const SCORES = [0, 0.25, 0.5, 0.75, 1];
const scoreOf = (v: string | undefined) => (v === undefined || v === "" ? undefined : Number(v));
const GUARDRAIL_ACTIONS = ["allow", "block", "replace"] as const;
// Durations a request may take at least, in milliseconds.
const SLOWER_THAN = [1_000, 5_000, 10_000, 30_000, 60_000];
const VERDICTS = ["hit", "miss", "bypass"] as const;
const SOURCES = ["api", "playground", "eval", "observed", "route"] as const;
const ELSE = "else";
const CHOICE_PATCH: { [K in ChoiceFilterId]: (v: string | undefined) => SearchPatch<LogsSearch> } = {
  key: (key) => ({ key }),
  member: (member) => ({ member }),
  group: (group) => ({ group }),
  model: (model) => ({ model }),
  requested_model: (requested_model) => ({ requested_model }),
  tag: (tag) => ({ tag }),
  feedback: (feedback) => ({ feedback }),
  min_score: (v) => ({ min_score: scoreOf(v) }),
  max_score: (v) => ({ max_score: scoreOf(v) }),
  prompt: (prompt) => ({ prompt, prompt_version: undefined }),
  prompt_version: (v) => ({ prompt_version: v ? Number(v) : undefined }),
  error_message: (error_message) => ({ error_message }),
  client: (client) => ({ client }),
  guardrail_action: (v) => ({ guardrail_action: GUARDRAIL_ACTIONS.find((a) => a === v) }),
  provider: (provider) => ({ provider }),
  ingress: (ingress) => ({ ingress }),
  egress: (egress) => ({ egress }),
  alias: (alias) => ({ alias }),
  route_label: (route_label) => ({ route_label }),
  endpoint: (endpoint) => ({ endpoint }),
  min_cost: (min_cost) => ({ min_cost }),
  failed: (v) => ({ failed: v === undefined ? undefined : v === "true" }),
  response_cache: (v) => ({ response_cache: VERDICTS.find((c) => c === v) }),
  min_duration_ms: (v) => ({ min_duration_ms: v ? Number(v) : undefined }),
  error: (error) => ({ error }),
  status: (v) => ({ status: v ? Number(v) : undefined }),
  stream: (v) => ({ stream: v === undefined ? undefined : v === "true" }),
  source: (v) => ({ source: v as LogFilters["source"] }),
  source_id: (source_id) => ({ source_id }),
  client_session: (client_session) => ({ client_session, client_prompt: undefined, client_agent: undefined }),
  client_prompt: (client_prompt) => ({ client_prompt }),
  client_agent: (client_agent) => ({ client_agent }),
  client_request_class: (client_request_class) => ({ client_request_class }),
  repository: (repository) => ({ repository }),
  branch: (branch) => ({ branch }),
};
/** Their names say how they compare: “Slower than 5 s”. */
const COMPARES: ReadonlySet<FilterId> = new Set(["min_score", "max_score", "min_duration_ms", "min_cost"]);

const filterLabel = (id: FilterId): string =>
  ({
    key: t("logs.filter.key", "Key"),
    member: t("logs.filter.member", "Member"),
    group: t("logs.filter.group", "Group"),
    model: common.model(),
    requested_model: t("logs.filter.requestedModel", "Requested model"),
    tag: t("logs.filter.tag", "Tag"),
    route_label: t("logs.filter.routeLabel", "Route label"),
    feedback: t("logs.filter.feedback", "Feedback"),
    min_score: t("logs.filter.minScore", "Score at least"),
    max_score: t("logs.filter.maxScore", "Score at most"),
    prompt: t("logs.filter.prompt", "Prompt"),
    prompt_version: t("logs.filter.promptVersion", "Prompt version"),
    error_message: t("logs.filter.errorMessage", "Error message"),
    client: t("logs.filter.client", "Client"),
    guardrail_action: t("logs.filter.guardrail", "Guardrail"),
    provider: common.provider(),
    ingress: t("logs.filter.appFormat", "App format"),
    egress: t("logs.filter.providerFormat", "Provider format"),
    status: common.status(),
    failed: t("logs.filter.outcome", "Outcome"),
    response_cache: t("logs.filter.responseCache", "Response cache"),
    min_duration_ms: t("logs.filter.slowerThan", "Slower than"),
    error: t("logs.filter.error", "Error kind"),
    stream: t("logs.filter.streaming", "Streaming"),
    source: t("logs.filter.source", "Source"),
    source_id: t("logs.filter.reportedBy", "Reported by"),
    alias: t("logs.filter.alias", "Alias"),
    fell_back: t("logs.filter.fellBack", "Fell back"),
    endpoint: t("logs.filter.endpoint", "Endpoint"),
    min_cost: t("logs.filter.minCost", "Cost at least"),
    client_session: t("logs.filter.session", "Session"),
    client_prompt: t("logs.filter.userPrompt", "User prompt"),
    client_agent: t("logs.filter.agent", "Agent"),
    client_request_class: t("logs.filter.requestKind", "Request kind"),
    repository: t("logs.filter.repository", "Repository"),
    branch: t("logs.filter.branch", "Branch"),
  })[id];

/** What a filter narrows by: a list this long is read by its parts. */
const filterGroup = (id: FilterId): string => {
  switch (id) {
    case "model":
    case "requested_model":
    case "provider":
    case "alias":
    case "route_label":
    case "fell_back":
    case "ingress":
    case "egress":
    case "endpoint":
      return t("logs.filters.model", "Model and route");
    case "status":
    case "failed":
    case "error":
    case "error_message":
    case "stream":
    case "response_cache":
    case "min_duration_ms":
    case "min_cost":
    case "guardrail_action":
      return t("logs.filters.outcome", "Outcome and cost");
    case "prompt":
    case "prompt_version":
    case "feedback":
    case "min_score":
    case "max_score":
      return t("logs.filters.prompt", "Prompt and feedback");
    default:
      return t("logs.inspector.sentBy", "Sent by");
  }
};

// The names an app may send: each alias, and each model's id with and without its provider. A
// name from the URL that none of them is, such as a deleted alias, stays as the chip's value.
// The log has no list of every tag, so the filter offers those of the requests loaded, and the
// one in the address.
// Messages can't be listed, so the filter offers the start of the most common errors' and takes
// any text typed.
function messageChoices(groups: readonly ErrorGroupView[], current: string | undefined): FilterChipChoice[] {
  const texts = new Set(groups.flatMap((g) => messagePrefix(g.example) ?? []));
  if (current) texts.add(current);
  return [...texts].map((text) => ({ value: text, label: text }));
}

function labelChoices(rows: readonly { route_labels: { label: string }[] }[], current: string | undefined): FilterChipChoice[] {
  const labels = new Set(rows.flatMap((r) => r.route_labels.map((l) => l.label)).filter((l) => l !== ELSE));
  if (current && current !== ELSE) labels.add(current);
  return [...[...labels].sort().map((label) => ({ value: label, label })), { value: ELSE, label: t("logs.routeLabel.else", "Else") }];
}

// As with tags: the repositories and branches of the requests loaded, and the one in the address.
function valueChoices(values: readonly (string | null | undefined)[], current: string | undefined): FilterChipChoice[] {
  const seen = new Set(values.flatMap((v) => (v ? [v] : [])));
  if (current) seen.add(current);
  return [...seen].sort().map((v) => ({ value: v, label: v }));
}

function tagChoices(rows: readonly { tags: string[] }[], current: string | undefined): FilterChipChoice[] {
  const tags = new Set(rows.flatMap((r) => r.tags));
  if (current) tags.add(current);
  return [...tags].sort().map((tag) => ({ value: tag, label: tag }));
}

// As with tags: the names of the scores on the requests loaded, and the one in the address.
function feedbackChoices(rows: readonly { feedback: { name: string }[] }[], current: string | undefined): FilterChipChoice[] {
  const names = new Set(rows.flatMap((r) => r.feedback.map((f) => f.name)));
  if (current) names.add(current);
  return [...names].sort().map((name) => ({ value: name, label: name }));
}

// As with tags: the prompts of the requests loaded, and the one in the address.
function promptChoices(rows: readonly LogView[], current: string | undefined): FilterChipChoice[] {
  const named = new Map(rows.flatMap((r) => (r.prompt ? [[r.prompt.id, r.prompt.name] as const] : [])));
  if (current && !named.has(current)) named.set(current, current);
  return [...named].map(([value, label]) => ({ value, label }));
}

function promptVersions(rows: readonly LogView[], prompt: string | undefined, current: number | undefined): FilterChipChoice[] {
  const versions = new Set(rows.flatMap((r) => (r.prompt && (r.prompt.id === prompt || r.prompt.name === prompt) ? [r.prompt.version] : [])));
  if (current) versions.add(current);
  return [...versions].sort((a, b) => b - a).map((v) => ({ value: String(v), label: t("logs.filter.promptVersionValue", "v{version}", { version: v }) }));
}

function requestedNames(models: { provider: string; model_id: string }[], aliases: { name: string }[]): FilterChipChoice[] {
  const names = [...new Set([...aliases.map((a) => a.name), ...models.flatMap((m) => [m.model_id, `${m.provider}/${m.model_id}`])])];
  return names.map((n) => ({ value: n, label: n }));
}

// A catalogue can hold thousands of models: the Model filter's choices are built only while its chip is shown.
function ModelChoices({
  org,
  models,
  provider,
  chip,
}: {
  org: string;
  models: CatalogueModelView[] | undefined;
  provider: string | undefined;
  chip: (groups: FilterChipProps["groups"]) => ReactNode;
}) {
  const prices = useOrgPrices(org);
  const options = useMemo(
    () =>
      (models ?? [])
        .filter((m) => !provider || m.provider === provider)
        .map((m) => {
          const { deprecated: _, ...option } = catalogueModelOption(m, prices);
          return { ...option, value: m.model_id };
        }),
    [models, provider, prices],
  );
  const providers = useModelPickerProviders(
    org,
    useMemo(() => [...new Set((models ?? []).map((m) => m.provider))], [models]),
  );
  return chip(useModelGroups(options, { providers }));
}

export function LogsPage({ org, project, search }: { org: string; project: string; search: LogsSearch }) {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const { log, live, kind: _kind, call: _call, call_status: _status, call_tool: _tool, call_server: _server, call_error: _error, ...filters } = search;
  const money = useOrgMoney(org);
  const logs = useInfiniteQuery({ ...logsInfiniteQuery(org, project, filters), placeholderData: keepInProject(org, project) });
  const loading = useLoading(logs);
  const { keyName, memberName, keyChoices, memberChoices } = usePartyFilters(org, project);
  const groupNames = useGroupNames(org);
  const catalogue = useQuery(catalogueQuery(org, project));
  // Someone who reads the log may not see the aliases; the chip then offers none.
  const aliases = useQuery({ ...aliasesQuery(org, project), meta: { quiet: true } });
  const providers = useProviderFilterOptions(org);
  const catalog = useProviders(org);
  const partyName = usePartyName(org, project);
  const sources = useSourceNames(org, project);
  const [columns, setColumns] = useState<ColumnId[]>(storedColumns);
  const [density, setDensity] = useDensity();
  const [squeezed, setSqueezed] = useState<string[]>([]);
  const [exporting, setExporting] = useState(false);
  const [copying, setCopying] = useState(false);
  const scroller = useRef<HTMLDivElement | null>(null);
  const width = useWidth(scroller);

  const setSearch = (patch: SearchPatch<LogsSearch>) => {
    void navigate({ to: "/orgs/$org/projects/$project/logs", params: { org, project }, search: patchSearch(search, patch), replace: true });
  };

  const base = useMemo(() => (loading ? [] : (logs.data?.pages.flatMap((p) => p.data) ?? [])), [logs.data, loading]);
  const {
    rows: logged,
    pending,
    fresh: freshLogged,
    cut,
    showPending: showPendingLogged,
  } = useLiveLogs({ org, project, filters, live: !!live, base, scroller });
  // Shown above the failures, and the message filter's choices; the same query either way.
  const commonErrors = useQuery({ ...logErrorsQuery(org, project, filters), enabled: filters.failed === true });
  const hasNextPage = logs.hasNextPage && !logs.isPlaceholderData && !cut;
  useLoadMoreNearEnd(scroller, { ...logs, hasNextPage });

  const spansDays = filters.from ? filters.from !== filters.to : filters.range !== "1h";
  const phone = usePhone();
  // Its texts are many, so they come with the first request that failed.
  const errors = useGatewayErrors(logged.some((r) => !!r.error_message));
  const layout = logsLayout(width, phone, spansDays, columns);
  const withProvider = providerInModel(layout, columns);
  // Built again only when what they show changes: opening a request or a live row arriving keeps the columns, so the
  // table hands back the rows it drew instead of drawing every one again. The time zone is in the time column's header.
  const timeZone = formatTimeZone();
  const columnsFor = useCallback(
    (output: ReadonlyMap<string, Output>) => {
      const all = logColumns({
        spansDays,
        layout,
        withProvider,
        keyName,
        partyName,
        providerName: catalog.name,
        sourceOf: sources.source,
        errors,
        timeZone,
        output,
        shown: columns,
      });
      return drawnColumns(columns, layout).map((c) => all[c]);
    },
    [spansDays, layout, withProvider, keyName, partyName, catalog.name, sources.source, errors, columns, timeZone],
  );

  const requested = useMemo(() => requestedNames(catalogue.data ?? [], aliases.data ?? []), [catalogue.data, aliases.data]);
  const modelLabel = (id: string) => {
    const m = catalogue.data?.find((c) => c.model_id === id);
    return m?.effective.display_name && m.effective.display_name !== id ? m.effective.display_name : id;
  };
  const providerGroups = useProviderGroups(useMemo(() => providers.map(({ hint: _, ...p }) => p), [providers]));
  const choice = (id: ChoiceFilterId): FilterChipChoice[] =>
    id === "group"
      ? groupNames.choices(logged, filters.group)
      : id === "status"
        ? STATUSES.map((s) => ({ value: String(s), label: String(s) }))
        : id === "error"
          ? ERROR_KIND_IDS.map((k) => ({ value: k, label: errorKindLabel(k) }))
          : id === "ingress" || id === "egress"
            ? Object.keys(DIALECTS).map((d) => ({ value: d, label: dialectLabel(d) }))
            : id === "alias"
              ? (aliases.data ?? []).map((a) => ({ value: a.name, label: a.name }))
              : id === "requested_model"
                ? requested
                : id === "tag"
                  ? tagChoices(logged, filters.tag)
                  : id === "route_label"
                    ? labelChoices(logged, filters.route_label)
                    : id === "feedback"
                      ? feedbackChoices(logged, filters.feedback)
                      : id === "prompt"
                        ? promptChoices(logged, filters.prompt)
                        : id === "prompt_version"
                          ? promptVersions(logged, filters.prompt, filters.prompt_version)
                          : id === "min_score" || id === "max_score"
                            ? SCORES.map((n) => ({ value: String(n), label: formatNumber(n) }))
                            : id === "error_message"
                              ? messageChoices(commonErrors.data ?? [], filters.error_message)
                              : id === "client_session"
                                ? sessionChoices(logged, filters.client_session)
                                : id === "client_prompt"
                                  ? sessionPromptChoices(logged, filters.client_session, filters.client_prompt)
                                  : id === "client_agent"
                                    ? sessionAgentChoices(logged, filters.client_session, filters.client_agent)
                                    : id === "client_request_class"
                                      ? requestClassChoices(filters.client_request_class)
                                      : id === "repository"
                                        ? valueChoices(
                                            logged.map((r) => r.repository),
                                            filters.repository,
                                          )
                                        : id === "branch"
                                          ? valueChoices(
                                              logged.map((r) => r.branch),
                                              filters.branch,
                                            )
                                          : id === "guardrail_action"
                                            ? GUARDRAIL_ACTIONS.map((a) => ({ value: a, label: guardrailActionLabel(a) }))
                                            : id === "endpoint"
                                              ? ENDPOINTS.map((e) => ({ value: e, label: e }))
                                              : id === "min_cost"
                                                ? MIN_COSTS.map((c) => ({ value: c, label: money.price(c) }))
                                                : id === "failed"
                                                  ? [
                                                      { value: "true", label: outcomeLabel(true) },
                                                      { value: "false", label: outcomeLabel(false) },
                                                    ]
                                                  : id === "response_cache"
                                                    ? VERDICTS.map((v) => ({ value: v, label: cacheLabel(v) }))
                                                    : id === "min_duration_ms"
                                                      ? SLOWER_THAN.map((ms) => ({ value: String(ms), label: formatDuration(ms) }))
                                                      : id === "stream"
                                                        ? [
                                                            { value: "true", label: t("logs.filter.streamed", "Streamed") },
                                                            { value: "false", label: t("logs.filter.notStreamed", "Not streamed") },
                                                          ]
                                                        : id === "source_id"
                                                          ? sources.sources.map((x) => ({ value: x.id, label: x.name }))
                                                          : SOURCES.map((s) => ({ value: s, label: sourceLabel(s) }));
  const current = (id: ChoiceFilterId): string | undefined => {
    const v = filters[id];
    return v === undefined ? undefined : String(v);
  };
  // A duration from the URL that isn't one of the presets, such as an hour's 95th percentile.
  const valueLabel = (id: ChoiceFilterId, value: string): ReactNode =>
    id === "model"
      ? modelLabel(value)
      : id === "provider"
        ? catalog.name(value)
        : id === "min_duration_ms"
          ? formatDuration(Number(value))
          : id === "source_id"
            ? sources.name(value)
            : id === "key"
              ? keyName(value)
              : id === "member"
                ? memberName(value)
                : id === "client"
                  ? clientLabel(value)
                  : (choice(id).find((c) => c.value === value)?.label ?? value);
  // Reported by offers the project's sources, so it shows where there are some, or one is chosen.
  // A session's prompts and agents are offered once a session is chosen, as a prompt's versions are once a prompt is.
  const filterIds = FILTER_IDS.filter(
    (id) =>
      (id !== "source_id" || sources.sources.length > 0 || filters.source_id) &&
      (id !== "prompt_version" || filters.prompt) &&
      ((id !== "client_prompt" && id !== "client_agent") || filters.client_session || filters[id]),
  );
  const filterDefs: FilterDef[] = filterIds.map((id) =>
    !isChoice(id)
      ? { id, label: filterLabel(id), group: filterGroup(id), flag: true, value: filters[id] ? "true" : undefined }
      : {
          id,
          label: filterLabel(id),
          group: filterGroup(id),
          value: current(id),
          valueLabel: (v) => valueLabel(id, v),
          ...(id === "model"
            ? {
                withGroups: (chip: (groups: FilterChipProps["groups"]) => ReactNode) => (
                  <ModelChoices org={org} models={catalogue.data} provider={filters.provider} chip={chip} />
                ),
                width: "lg" as const,
              }
            : id === "provider"
              ? { groups: providerGroups, width: "sm" as const }
              : id === "key" || id === "member"
                ? { withValues: id === "key" ? keyChoices : memberChoices, searchable: true }
                : id === "client"
                  ? {
                      withValues: (chip: ValuesChip) => <ClientChoices org={org} project={project} period={filters} chip={chip} />,
                      searchable: true,
                      width: "md" as const,
                    }
                  : {
                      values: choice(id),
                      ...(COMPARES.has(id) ? { operator: "" } : {}),
                      searchable:
                        id === "group" ||
                        id === "alias" ||
                        id === "endpoint" ||
                        id === "requested_model" ||
                        id === "tag" ||
                        id === "route_label" ||
                        id === "feedback" ||
                        id === "prompt" ||
                        id === "source_id" ||
                        id === "client_session",
                      ...(id === "error_message"
                        ? {
                            operator: t("logs.filter.contains", "contains"),
                            width: "lg" as const,
                            freeText: (text: string) => t("logs.filter.containsTyped", "Contains “{text}”", { text }),
                          }
                        : {}),
                    }),
        },
  );
  // A message from the list is what the gateway stored; a typed one can hold a key, which mustn't get into the address.
  const messageOf = (v: string) => (choice("error_message").some((c) => c.value === v) ? v : redactTokens(v));
  const setFilter = (id: string, v: string | undefined) =>
    isChoice(id)
      ? setSearch({ ...CHOICE_PATCH[id](id === "error_message" && v ? messageOf(v) : v), log: undefined })
      : setSearch({ [id]: v ? true : undefined, log: undefined });
  const filtered = filterDefs.some((f) => f.value !== undefined);
  const clearFilters = () =>
    setSearch(
      Object.assign({ log: undefined }, ...filterIds.map((id): SearchPatch<LogsSearch> => (isChoice(id) ? CHOICE_PATCH[id](undefined) : { [id]: undefined }))),
    );

  const canExport = rights.has("logs.export");
  const nothingToExport = logs.isSuccess && !loading && logged.length === 0;
  const opensFromLogs = [...(canExport ? [ExportDialog] : []), ...(rights.has("datasets.logs.add") ? [FromLogsDialog] : [])];
  const reachFromBar = useReach(phone ? opensFromLogs : []);
  const unavailable = logs.error && isApiError(logs.error) && logs.error.type === "unavailable";

  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("logs.title", "Request logs")}
        path="logs"
        actions={
          phone ? (
            <>
              <LiveButton live={!!live} onChange={(on) => setSearch({ live: on || undefined })} />
              <PhoneActions
                reach={reachFromBar}
                items={[
                  ...(canExport
                    ? [
                        {
                          icon: icons.download,
                          label: common.export(),
                          disabled: nothingToExport,
                          reason: t("logs.noMatch", "No requests match these filters"),
                          onClick: () => void (showExportProgress() || setExporting(true)),
                        },
                      ]
                    : []),
                  ...(rights.has("datasets.logs.add")
                    ? [
                        {
                          icon: icons.list,
                          label: t("logs.addToDataset", "Add to dataset"),
                          disabled: nothingToExport,
                          reason: t("logs.noMatch", "No requests match these filters"),
                          onClick: () => setCopying(true),
                        },
                      ]
                    : []),
                ]}
              />
            </>
          ) : (
            <Reach opens={opensFromLogs}>
              {canExport && (
                <HeaderAction
                  icon={icons.download}
                  label={common.export()}
                  disabled={nothingToExport}
                  disabledReason={nothingToExport ? t("logs.noMatch", "No requests match these filters") : undefined}
                  onClick={() => showExportProgress() || setExporting(true)}
                />
              )}
              {rights.has("datasets.logs.add") && (
                <HeaderAction
                  icon={icons.list}
                  label={t("logs.addToDataset", "Add to dataset")}
                  disabled={nothingToExport}
                  disabledReason={nothingToExport ? t("logs.noMatch", "No requests match these filters") : undefined}
                  onClick={() => setCopying(true)}
                />
              )}
            </Reach>
          )
        }
      />
      <DialogScope open={copying}>
        <FromLogsDialog org={org} project={project} filters={filters} open={copying} onClose={() => setCopying(false)} />
      </DialogScope>
      {canExport && (
        <ExportDialog
          org={org}
          project={project}
          filters={filters}
          names={{
            key: filters.key && keyName(filters.key),
            member: filters.member && memberName(filters.member),
            group: filters.group && groupNames.name(filters.group),
            model: catalogue.data?.find((m) => m.model_id === filters.model)?.effective.display_name ?? undefined,
            provider: filters.provider && catalog.name(filters.provider),
            source: filters.source_id && sources.name(filters.source_id),
            minCost: filters.min_cost && money.price(filters.min_cost),
          }}
          canContent={rights.has("logs.content.view")}
          open={exporting}
          onClose={() => setExporting(false)}
        />
      )}
      <LogsBody
        org={org}
        project={project}
        filters={filters}
        live={!!live}
        log={log}
        logged={logged}
        pending={pending}
        freshLogged={freshLogged}
        showPendingLogged={showPendingLogged}
        scroller={scroller}
        columnsFor={columnsFor}
        keyName={keyName}
        setSearch={setSearch}
        toolbar={
          <FilterToolbar
            filters={filterDefs}
            onChange={setFilter}
            compact={phone}
            aria-label={t("logs.filtersLabel", "Filter requests")}
            end={
              <>
                <IdSearch
                  label={t("logs.openById", "Open a request by id")}
                  placeholder={t("logs.column.requestId", "Request id")}
                  onOpen={(id) => setSearch({ log: id })}
                />
                {!phone && <LiveButton live={!!live} onChange={(on) => setSearch({ live: on || undefined })} />}
                <DisplayOptions
                  trigger={phone ? "ghost" : "secondary"}
                  rows={phone ? [] : [densityRow(density, setDensity)]}
                  properties={{
                    label: t("logs.columns", "Columns"),
                    value: columns,
                    onChange: (v) => {
                      const next = v as ColumnId[];
                      setColumns(next);
                      storeColumns(next);
                    },
                    options: COLUMNS.map((c) => ({ value: c, label: columnLabel(c) })),
                    hidden: squeezed,
                  }}
                  footer={
                    !hasFirstColumns(columns) && (
                      <Button
                        size="sm"
                        aria-label={t("logs.resetColumns", "Reset the columns")}
                        onClick={(e) => {
                          // The button goes with what it did; the keyboard stays in the options.
                          e.currentTarget.closest<HTMLElement>("[role=dialog]")?.focus();
                          setColumns(firstColumns());
                        }}
                      >
                        {t("logs.reset", "Reset")}
                      </Button>
                    )
                  }
                />
              </>
            }
          >
            <Reach opens={[ToolCallsPage]}>
              <KindSwitch value="models" onChange={(kind) => setSearch({ kind, log: undefined })} />
            </Reach>
            {phone && <Toolbar.Spacer />}
            <RangeControls value={filters} onChange={setSearch} />
          </FilterToolbar>
        }
        above={
          <>
            <LogVolume
              org={org}
              project={project}
              filters={filters}
              live={!!live}
              listed={!loading}
              onFailed={() => setSearch({ failed: true, log: undefined })}
            />
            {filters.client_session && (
              <div className="mx-16 my-12">
                <Late fallback={null}>
                  <SessionSummary
                    org={org}
                    project={project}
                    session={filters.client_session}
                    filters={filters}
                    onPick={(pick) => setSearch({ ...pick, log: undefined })}
                  />
                </Late>
              </div>
            )}
            {filters.failed === true && (
              <div className="mx-16 my-12 max-sm:my-0">
                <Late fallback={null}>
                  <CommonErrors
                    org={org}
                    project={project}
                    filters={filters}
                    providerName={catalog.name}
                    listed={!loading}
                    onPick={(g) => setSearch({ ...filtersOf(g), log: undefined })}
                  />
                </Late>
              </div>
            )}
          </>
        }
        table={{
          // A phone's rows hold two lines.
          density: phone ? "comfortable" : density,
          loading,
          error: logs.isError && !unavailable ? t("logs.loadFailed", "Requests couldn't load") : undefined,
          onRetry: () => void logs.refetch(),
          empty: unavailable ? (
            <Empty
              title={t("logs.unavailable", "Request logs are unavailable for now")}
              description={t("logs.unavailableHint", "Usage and limits still work.")}
            />
          ) : filtered ? (
            <Empty
              title={t("logs.noMatch", "No requests match these filters")}
              description={t("logs.noMatchHint", "Remove a filter or widen the time range.")}
              actions={
                <Button size="sm" onClick={clearFilters}>
                  {t("logs.clearFilters", "Clear filters")}
                </Button>
              }
            />
          ) : (
            <Empty
              title={t("logs.emptyRange", "No requests in this range")}
              description={t("logs.emptyRangeHint", "Requests appear here as apps call the gateway with this project's keys.")}
            />
          ),
          hasMore: hasNextPage,
          loadingMore: logs.isFetchingNextPage,
          onLoadMore: () => void logs.fetchNextPage(),
          onHiddenColumnsChange: setSqueezed,
        }}
      />
    </>
  );
}

function HeaderAction({
  icon,
  label,
  disabled,
  disabledReason,
  onClick,
}: {
  icon: IconData;
  label: string;
  disabled: boolean;
  disabledReason: string | undefined;
  onClick: () => void;
}) {
  const reason = disabledReason ? { disabledReason } : {};
  return (
    <Button size="sm" leadingIcon={icon} disabled={disabled} {...reason} onClick={onClick}>
      {label}
    </Button>
  );
}

type LogColumn = ReturnType<typeof logColumns>[ColumnId];
type TableProps = Pick<
  DataTableProps<LiveRow>,
  "density" | "loading" | "onRetry" | "empty" | "hasMore" | "loadingMore" | "onLoadMore" | "onHiddenColumnsChange"
> & { error: string | undefined };

// The requests that run come and go several times a second; they live here, below the page, so only the table and its sheet
// draw again for them, not the header, the filters and the dialogs.
function LogsBody({
  org,
  project,
  filters,
  live,
  log,
  logged,
  pending,
  freshLogged,
  showPendingLogged,
  scroller,
  columnsFor,
  keyName,
  setSearch,
  toolbar,
  above,
  table,
}: {
  org: string;
  project: string;
  filters: LogFilters;
  live: boolean;
  log: string | undefined;
  logged: LogView[];
  pending: readonly { id: string }[];
  freshLogged: ReadonlySet<string>;
  showPendingLogged: () => void;
  scroller: RefObject<HTMLDivElement | null>;
  columnsFor: (output: ReadonlyMap<string, Output>) => LogColumn[];
  keyName: (id: string) => string;
  setSearch: (patch: SearchPatch<LogsSearch>) => void;
  toolbar: ReactNode;
  above: ReactNode;
  table: TableProps;
}) {
  const watching = live && runningMatch(filters, formatISODate(new Date(), { utc: !!filters.utc }));
  const running = useRunningRows({ org, project, filters, enabled: watching });
  const ran = useMemo(() => [...running.rows, ...running.landed], [running.rows, running.landed]);
  const { held, fresh, showHeld } = useNewRunning(ran, freshLogged, scroller);
  const rows = useMemo(() => mergeRunning(logged, running.rows, running.landed, held), [logged, running.rows, running.landed, held]);
  const waiting = pending.length + [...held].filter((id) => !pending.some((p) => p.id === id)).length;
  const showPending = () => {
    showHeld();
    showPendingLogged();
  };
  useRowStepping(rows, log, (id) => setSearch({ log: id }));
  // Built again only when what they show changes: opening a request or a live row arriving keeps the columns, so the
  // table hands back the rows it drew instead of drawing every one again.
  const columns = useMemo(() => columnsFor(running.output), [columnsFor, running.output]);
  const { error, ...rest } = table;
  return (
    <>
      <AppFrame.Body padding="none" top={toolbar}>
        <div ref={scroller} className="flex min-h-0 flex-col">
          {waiting > 0 && (
            <div className="my-8 flex justify-center">
              <Button size="sm" onClick={showPending}>
                {t("logs.showNew", "{count, plural, one {Show # new request} other {Show # new requests}}", { count: waiting })}
              </Button>
            </div>
          )}
          <RunningAnnouncer count={running.total} on={running.ready} />
          {above}
          <Reach opens={[LogInspector, LogBody]}>
            <DataTable
              {...rest}
              aria-label={common.requests()}
              data={rows}
              columns={columns}
              getRowId={(r) => r.id}
              error={rows.length === 0 ? error : undefined}
              onRowClick={(r) => setSearch({ log: r.id })}
              activeRowId={log}
              listOnPhone
              freshRowIds={fresh}
            />
          </Reach>
        </div>
      </AppFrame.Body>
      <LogInspector
        open={!!log}
        org={org}
        project={project}
        logId={log}
        summary={rows.find((r) => r.id === log)}
        output={running.output}
        keyName={keyName}
        onClose={() => setSearch({ log: undefined })}
        onFilter={(filter) => setSearch(filter)}
      />
    </>
  );
}

const FRESH_MS = 1000;
const NO_IDS: ReadonlySet<string> = new Set();

// A request that starts while the list is scrolled down waits behind "Show new requests", as a logged one does, so no row
// moves under the reader, also once it ended and its entry landed; one that starts with the list at its top comes in with
// the new-row highlight. A request that ran in view already completed in place, so its log entry coming in later isn't new.
interface NewRunning {
  held: ReadonlySet<string>;
  started: ReadonlySet<string>;
  ran: ReadonlySet<string>;
}
const NO_NEW: NewRunning = { held: NO_IDS, started: NO_IDS, ran: NO_IDS };

function useNewRunning(running: { id: string }[], logged: ReadonlySet<string>, scroller: RefObject<HTMLElement | null>) {
  const known = useRef<ReadonlySet<string>>(NO_IDS);
  const [seen, setSeen] = useState<NewRunning>(NO_NEW);
  useEffect(() => {
    const ids = new Set(running.map((r) => r.id));
    const arrived = running.filter((r) => !known.current.has(r.id)).map((r) => r.id);
    const left = [...known.current].some((id) => !ids.has(id));
    known.current = ids;
    if (!arrived.length && !left) return;
    const scrolled = arrived.length > 0 && !!scrollParentOf(scroller.current)?.scrollTop;
    setSeen((s) => {
      const kept = [...s.held].filter((id) => ids.has(id));
      return {
        held: new Set(scrolled ? [...kept, ...arrived] : kept),
        started: arrived.length && !scrolled ? new Set(arrived) : s.started,
        ran: arrived.length ? new Set([...s.ran, ...arrived]) : s.ran,
      };
    });
  }, [running, scroller]);
  useEffect(() => {
    if (!seen.started.size) return;
    const timer = setTimeout(() => setSeen((s) => ({ ...s, started: NO_IDS })), FRESH_MS);
    return () => clearTimeout(timer);
  }, [seen.started]);
  const { held, started, ran } = seen;
  const fresh = useMemo(() => {
    if (!started.size && ![...logged].some((id) => ran.has(id))) return logged;
    return new Set([...[...logged].filter((id) => !ran.has(id)), ...started]);
  }, [logged, started, ran]);
  return { held, fresh, showHeld: () => setSeen((s) => ({ ...s, held: NO_IDS })) };
}

function useWidth(ref: RefObject<HTMLElement | null>): number {
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setWidth(Math.round(el.getBoundingClientRect().width));
    measure();
    const seen = new ResizeObserver(measure);
    seen.observe(el);
    return () => seen.disconnect();
  }, [ref]);
  return width;
}
