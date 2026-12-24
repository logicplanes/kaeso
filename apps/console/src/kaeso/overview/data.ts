import { useSourceNames } from "~/features/project/sources/names";
import { useQuery, type QueryKey } from "@tanstack/react-query";
import type { UsageRow } from "~/api/generated/types";
import { allKeysQuery } from "~/api/queries/keys";
import { awaitingFirst } from "~/api/first-answer";
import { limitsQuery } from "~/api/queries/limits";
import { mcpServersQuery } from "~/api/queries/mcp-servers";
import { catalogueQuery } from "~/api/queries/models";
import { serviceAccountLookupQuery } from "~/api/queries/members";
import { orgMembersQuery } from "~/api/queries/orgs";
import { orgProjectsQuery } from "~/api/queries/projects";
import { projectServersQuery } from "~/api/queries/tools";
import { orgUsageQuery, projectUsageQuery, timelineQuery, usageSpanQuery, type GroupBy, type TimelineStep } from "~/api/queries/usage";
import { useProjectRights } from "~/auth/rights";
import { everyProjectRights, useOrgRights, useRequestLogs, useSession } from "~/auth/session";
import { analyticsGranularity } from "~/format/buckets";
import { previousPeriod, shiftDay, utcDay, type PeriodSearch } from "~/format/period";
import { comparedWith, resolvePeriod } from "~/format/presets";
import { t } from "~/i18n";
import { useOrgMoney } from "~/kaeso/org-money";
import { useProviders } from "~/kaeso/providers";
import { byBucket, totals } from "~/kaeso/usage-panels";
import { keyLabel, serviceAccountName, usePartyName, usePartyNamesLoading } from "~/features/project/keys/party";
import { forecast, forecastFrom, type Dimension } from "./metrics";
import { fill, iso, useMinute } from "./timeline";

/** Keeps the last period's rows on screen while the next period loads, but only for the same scope and grouping, so another project's numbers never show through. */
function keepWithin(key: QueryKey, by: GroupBy) {
  const scope = JSON.stringify(key.slice(0, -1));
  return (previous: UsageRow[] | undefined, query: { queryKey: QueryKey } | undefined): UsageRow[] | undefined => {
    if (!query) return undefined;
    const last = query.queryKey.at(-1) as { groupBy?: string } | undefined;
    return JSON.stringify(query.queryKey.slice(0, -1)) === scope && last?.groupBy === by ? previous : undefined;
  };
}

const DAY_MS = 86_400_000;
// The timeline answers by the hour for at most 62 days; a chart of hours stays readable for two.
const HOURLY_DAYS = 62;
const CHART_HOURS_DAYS = 2;

/** An organization's service accounts by id, which only the projects they belong to can name. */
export function useServiceAccounts(org: string, ids: readonly string[], enabled: boolean) {
  const session = useSession();
  const projects = useQuery({ ...orgProjectsQuery(org, true), enabled });
  return useQuery({
    ...serviceAccountLookupQuery(
      org,
      (projects.data ?? []).map((p) => ({ id: p.id, name: p.name })),
      ids,
    ),
    enabled: enabled && !!projects.data && ids.length > 0 && everyProjectRights(session, org).has("service_accounts.view"),
  });
}

export interface Scope {
  org: string;
  project?: string | undefined;
}

/** `members`: whether an organization's page shows its members, whose service accounts are named by asking project after project. */
export function useOverview(scope: Scope, search: PeriodSearch, { members = true }: { members?: boolean } = {}) {
  const { org, project } = scope;
  const session = useSession();
  const orgRights = useOrgRights(org);
  const projectRights = useProjectRights(org, project ?? "");
  const can = (right: string) => projectRights.has(right);
  const canUsage = project ? true : orgRights.has("usage.org.view");
  const showCost = project ? projectRights.has("costs.view") : orgRights.has("costs.org.view");

  const logsOn = useRequestLogs();
  const span = useQuery({ ...usageSpanQuery(org, project), enabled: canUsage });
  const { from, to, period } = resolvePeriod(search, span.data?.first_day);
  const money = useOrgMoney(org);
  const ready = canUsage && (period !== "all" || !span.isPending);
  const g = analyticsGranularity(from, to);
  const before = previousPeriod(from, to);
  const compare = comparedWith(period, from, to);
  const base = (f: string, tt: string, by: GroupBy) => (project ? projectUsageQuery(org, project, f, tt, by) : orgUsageQuery(org, f, tt, by));
  const usage = (f: string, tt: string, by: GroupBy) => {
    const q = base(f, tt, by);
    return { ...q, placeholderData: keepWithin(q.queryKey, by) };
  };

  const daily = useQuery({ ...usage(from, to, g), enabled: ready });
  const nowMs = useMinute();
  const startMs = Date.parse(`${from}T00:00:00Z`);
  const endMs = Math.min(Date.parse(`${to}T00:00:00Z`) + 86_400_000, nowMs + 60_000);
  const periodMs = Date.parse(`${to}T00:00:00Z`) + 86_400_000 - startMs;
  const hourly = logsOn && periodMs <= HOURLY_DAYS * DAY_MS;
  const step: TimelineStep | undefined = hourly && periodMs <= CHART_HOURS_DAYS * DAY_MS ? "hour" : undefined;
  const fine = useQuery({
    ...timelineQuery(org, project, iso(startMs), iso(endMs), "hour"),
    enabled: ready && hourly,
    placeholderData: (p) => p,
    retry: false,
  });
  // The request log expires before the usage does; a day it no longer holds would chart as zero. A day the hours only
  // cover up to `until` may have had its requests later.
  const expired = (days: UsageRow[] | undefined, hours: typeof fine, until: number) =>
    !!hours.data &&
    !!days?.some((d) => d.requests > 0 && Date.parse(`${d.key}T00:00:00Z`) + DAY_MS <= until && !hours.data.some((b) => b.start.startsWith(d.key)));
  const settled = !fine.isPlaceholderData && !daily.isPlaceholderData;
  const fineStep = fine.isError || (step && settled && expired(daily.data, fine, endMs)) ? undefined : step;
  const finePrev = useQuery({
    ...timelineQuery(org, project, iso(startMs - periodMs), iso(endMs - periodMs), "hour"),
    enabled: ready && !!step && !!compare,
    placeholderData: (p) => p,
  });
  const failures = useQuery({
    ...timelineQuery(org, project, iso(startMs), iso(endMs), "hour", { group_by: "error_kind", failed: true }),
    enabled: ready && hourly,
    placeholderData: (p) => p,
    retry: false,
  });
  const today = utcDay(new Date(nowMs));
  const monthFrom = forecastFrom(today);
  const month = useQuery({ ...usage(monthFrom, today, "day"), enabled: ready && showCost });
  const single = from === to;
  const contextFrom = shiftDay(to, -13);
  const context = useQuery({ ...usage(contextFrom, to, "day"), enabled: ready && single });
  const previous = useQuery({ ...usage(before.from, before.to, g), enabled: ready && !!compare });
  const [first, second, third]: [Dimension, Dimension, Dimension] = project ? ["model", "key", "member"] : ["model", "project", "member"];
  const byFirst = useQuery({ ...usage(from, to, first), enabled: ready });
  const bySecond = useQuery({ ...usage(from, to, second), enabled: ready });
  const thirdShown = !!project || members;
  // Without the placeholder: a period never asked for would keep the last one's rows, and the page dimmed, for good.
  const byThird = useQuery({ ...usage(from, to, third), enabled: ready && thirdShown, ...(thirdShown ? {} : { placeholderData: () => undefined }) });
  const grouped: Partial<Record<Dimension, typeof byFirst>> = { [first]: byFirst, [second]: bySecond, [third]: byThird };
  const wasFirst = useQuery({ ...usage(before.from, before.to, first), enabled: ready && !!compare });
  const wasSecond = useQuery({ ...usage(before.from, before.to, second), enabled: ready && !!compare });
  const groupedBefore: Partial<Record<Dimension, typeof byFirst>> = compare ? { [first]: wasFirst, [second]: wasSecond } : {};

  const models = useQuery({ ...catalogueQuery(org, project ?? ""), enabled: !!project && can("models.view") });
  const keys = useQuery({ ...allKeysQuery(org, project ?? "", { include_archived: true }), enabled: !!project && can("keys.all.view") });
  const sources = useSourceNames(org, project ?? "");
  const projects = useQuery({ ...orgProjectsQuery(org, true), enabled: !project });
  const orgMembers = useQuery({ ...orgMembersQuery(org), enabled: !project && orgRights.has("members.view") });
  const limits = useQuery({ ...limitsQuery(org, project ?? "", { level: "project" }), enabled: !!project && can("limits.view") });
  const accountIds =
    project || !members ? [] : [...new Set((byThird.data ?? []).flatMap((r) => (r.key.startsWith("service_account:") ? [r.key.slice(16)] : [])))].sort();
  const accounts = useServiceAccounts(org, accountIds, !project);
  const showErrors = !!project && logsOn && can("logs.metadata.view");
  const providers = useProviders(org);
  const partyName = usePartyName(org, project ?? "");
  // Member and service account names come from their own lists; the views wait for them, or labels change under the numbers.
  const partyNamesLoading = usePartyNamesLoading(org, project ?? "");

  const modelName = (key: string, kpmrName?: string | null) => {
    const id = key.split("/").slice(1).join("/");
    if (!id) return t("project.overview.noModel", "No model");
    return models.data?.find((m) => m.model_id === id && key.startsWith(`${m.provider}/`))?.effective.display_name || kpmrName || id;
  };
  const keyName = (id: string) => {
    if (id === "playground") return t("project.overview.playground", "Playground");
    if (id.startsWith("source:")) return sources.asKey(id.slice(7));
    const key = keys.data?.find((k) => k.id === id);
    return key ? keyLabel(key) : id;
  };
  const memberName = (k: string) => {
    const [kind, id = ""] = k.split(":");
    const sa = kind === "service_account";
    if (!project) {
      if (sa) {
        const found = accounts.data?.find((a) => a.account.id === id);
        return found ? serviceAccountName(found.account.name) : t("orgHome.serviceAccount", "Service account");
      }
      const m = orgMembers.data?.find((x) => x.user.id === id);
      if (!m) return t("orgHome.formerMember", "Former member");
      return m.user.id === session.user.id ? t("orgHome.nameYou", "{name} (you)", { name: m.user.name }) : m.user.name;
    }
    const name = partyName({ kind: sa ? "service_account" : "user", id });
    return sa ? serviceAccountName(name) : name;
  };
  const projectOf = (id: string) => projects.data?.find((p) => p.id === id);

  // Only MCP calls count as tool calls, so their tab shows where there are MCP servers: a list the route loads before
  // the period's numbers, so the tabs are settled from the first frame. Calls in the period count too, for servers
  // since removed and for people who can't see the list.
  const projectServers = useQuery({ ...projectServersQuery(org, project ?? ""), enabled: !!project && can("tools.view") });
  const orgServers = useQuery({ ...mcpServersQuery(org), enabled: !project && orgRights.has("mcp_servers.view") });
  const servers = project ? projectServers.data : orgServers.data;

  const rows = daily.data ?? [];
  const prevDaily = previous.data;
  const points = fineStep
    ? fill(fine.data, startMs, endMs, fineStep)
    : byBucket(daily.data ?? [], from, to, g).map((d) => ({ t: new Date(`${d.day}T00:00:00Z`), row: d.row }));
  const prevPoints = fineStep
    ? fill(finePrev.data, startMs - periodMs, endMs - periodMs, fineStep)
    : byBucket(prevDaily ?? [], before.from, before.to, g).map((d) => ({ t: new Date(`${d.day}T00:00:00Z`), row: d.row }));
  const prevRowsByIndex = byBucket(previous.data ?? [], before.from, before.to, g);
  const prevRows = prevRowsByIndex.flatMap((x) => (x.row ? [x.row] : []));
  // What the chart has a place for: as many days can touch one week or month more, and hours stop at the time it is now.
  const prevCharted = fineStep && !finePrev.isPending ? prevPoints : prevRowsByIndex;
  const prevDrawn = prevCharted.slice(0, points.length).some((x) => x.row && x.row.requests > 0);

  return {
    org,
    project,
    from,
    to,
    period,
    g,
    compare,
    compareLabel: compare ?? "",
    canUsage,
    showCost,
    /** Writes spend in the organization's currency, which the usage endpoints convert it to. */
    money,
    can,
    daily,
    rows,
    days: byBucket(rows, from, to, g),
    prevDays: prevRowsByIndex,
    prevRows: compare && !(fineStep && expired(previous.data, finePrev, endMs - periodMs)) && prevDrawn ? prevRows : undefined,
    now: totals(rows),
    /** The period's rows couldn't load: its figures are unknown, not zero. */
    lost: daily.isLoadingError,
    toolsTab: (servers?.length ?? 0) > 0 || totals(rows).toolCalls > 0,
    loading: daily.isPending || (!!compare && previous.isLoading),
    refreshing: [daily, previous, byFirst, bySecond, byThird].some((q) => q.isPlaceholderData),
    single,
    step: fineStep,
    points,
    prevPoints,
    pointsLoading: fineStep ? fine.isPending : daily.isPending,
    context: single ? { query: context, days: byBucket(context.data ?? [], contextFrom, to, "day") } : undefined,
    grouped,
    groupedBefore,
    hours: hourly && !fine.isError ? fine : undefined,
    /** Whether the hourly timeline covers the period: the request log is on and it spans at most 62 days. */
    hourly,
    failures: hourly && !failures.isError ? failures : undefined,
    spend: limits.data?.find((l) => l.kind === "spend_budget"),
    /** The project's limits haven't answered yet: whether a spend budget's meter belongs under the forecast isn't known. */
    spendPending: !!project && can("limits.view") && awaitingFirst(limits),
    limits,
    showErrors,
    providers,
    projects,
    modelName,
    keyName,
    memberName,
    projectOf,
    namesLoading: models.isLoading || keys.isLoading || projects.isLoading || orgMembers.isLoading || accounts.isLoading || (!!project && partyNamesLoading),
    live: to === utcDay(new Date()),
    forecast: month.data ? forecast(month.data, monthFrom, today) : undefined,
    forecastLoading: showCost && month.isPending,
  };
}

export type Overview = ReturnType<typeof useOverview>;
