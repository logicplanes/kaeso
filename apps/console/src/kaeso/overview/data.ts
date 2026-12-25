import { useCallback } from "react";
import { useSourceNames } from "~/features/project/sources/names";
import { useQuery } from "@tanstack/react-query";
import type { UsageRow } from "~/api/generated/types";
import { awaitingFirst } from "~/api/first-answer";
import { limitsQuery } from "~/api/queries/limits";
import { mcpServersQuery } from "~/api/queries/mcp-servers";
import { catalogueQuery } from "~/api/queries/models";
import { orgMemberByIdQuery } from "~/api/queries/by-id";
import { orgProjectsQuery } from "~/api/queries/projects";
import { projectServersQuery } from "~/api/queries/tools";
import { orgUsageQuery, projectUsageQuery, timelineQuery, usageSpanQuery, type GroupBy, type TimelineStep } from "~/api/queries/usage";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights, useRequestLogs, useSession } from "~/auth/session";
import { analyticsGranularity } from "~/format/buckets";
import { previousPeriod, shiftDay, utcDay, type PeriodSearch } from "~/format/period";
import { comparedWith, resolvePeriod } from "~/format/presets";
import { t } from "~/i18n";
import { useOrgMoney } from "~/kaeso/org-money";
import { useProviders } from "~/kaeso/providers";
import { byBucket, totals } from "~/kaeso/usage-panels";
import { keyLabel, serviceAccountName, useKeysById, usePartyLabel } from "~/features/project/keys/party";
import { useOrgServiceAccounts } from "~/features/org/party";
import { useById } from "~/kaeso/by-id";
import { partyText } from "~/kaeso/party";
import { keepWithin } from "./keep-within";
import { forecast, forecastFrom, type Dimension } from "./metrics";
import { useRowChanges, type Comparison, type RowChanges } from "./row-changes";
import { fill, iso, useMinute } from "./timeline";

const DAY_MS = 86_400_000;
// The timeline answers by the hour for at most 62 days; a chart of hours stays readable for two.
const HOURLY_DAYS = 62;
const CHART_HOURS_DAYS = 2;

export interface Scope {
  org: string;
  project?: string | undefined;
}

export function useOverview(scope: Scope, search: PeriodSearch) {
  const { org, project } = scope;
  const session = useSession();
  const orgRights = useOrgRights(org);
  const projectRights = useProjectRights(org, project ?? "");
  const can = (right: string) => projectRights.has(right);
  const canUsage = project ? true : orgRights.has("usage.org.view");
  const showCost = project ? projectRights.has("costs.view") : orgRights.has("costs.org.view");

  const logsOn = useRequestLogs();
  const span = useQuery({ ...usageSpanQuery(org, project), enabled: canUsage });
  const first = span.data?.first_day;
  const { from, to, period } = resolvePeriod(search, first);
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
  const [main, second]: [Dimension, Dimension] = project ? ["model", "key"] : ["model", "project"];
  const byFirst = useQuery({ ...usage(from, to, main), enabled: ready });
  const bySecond = useQuery({ ...usage(from, to, second), enabled: ready });
  const grouped: Partial<Record<Dimension, typeof byFirst>> = { [main]: byFirst, [second]: bySecond };
  // Weeks and months aren't cut at today, so they count whole.
  const live = g === "day" && to === today;
  const comparison: Comparison = {
    org,
    project,
    from,
    to,
    before,
    on: ready && !!compare,
    live,
    tooNew: span.isPending ? undefined : !!first && first >= before.from,
  };
  const firstChanges = useRowChanges(comparison, main, { stale: byFirst.isPlaceholderData });
  const secondChanges = useRowChanges(comparison, second, { stale: bySecond.isPlaceholderData });
  const changes: Partial<Record<Dimension, RowChanges>> = { [main]: firstChanges, [second]: secondChanges };

  const models = useQuery({ ...catalogueQuery(org, project ?? ""), enabled: !!project && can("models.view") });
  const keys = useKeysById(org, project ?? "", !!project);
  const sources = useSourceNames(org, project ?? "");
  const projects = useQuery({ ...orgProjectsQuery(org, true), enabled: !project });
  const orgMembers = useById(
    useCallback((id: string) => orgMemberByIdQuery(org, id), [org]),
    !project && orgRights.has("members.view"),
  );
  const accounts = useOrgServiceAccounts(org, !project);
  const limits = useQuery({ ...limitsQuery(org, project ?? "", { level: "project" }), enabled: !!project && can("limits.view") });
  const showErrors = !!project && logsOn && can("logs.metadata.view");
  const providers = useProviders(org);
  const partyLabel = usePartyLabel(org, project ?? "");

  const modelName = (key: string, kpmrName?: string | null) => {
    const id = key.split("/").slice(1).join("/");
    if (!id) return t("project.overview.noModel", "No model");
    return models.data?.find((m) => m.model_id === id && key.startsWith(`${m.provider}/`))?.effective.display_name || kpmrName || id;
  };
  // Keys and people are named by id as they are drawn: a grouping can list hundreds, and a page shows a few of them.
  const keyLabelled = (id: string): { name: string; waits?: boolean | undefined } => {
    if (id === "playground") return { name: t("project.overview.playground", "Playground") };
    if (id.startsWith("source:")) return { name: sources.asKey(id.slice(7)) };
    const key = keys.find(id);
    return { name: key ? keyLabel(key) : id, waits: key === undefined };
  };
  const memberLabelled = (k: string): { name: string; waits?: boolean | undefined } => {
    const [kind, id = ""] = k.split(":");
    const sa = kind === "service_account";
    if (project) {
      const party = partyLabel({ kind: sa ? "service_account" : "user", id });
      return { name: sa ? serviceAccountName(party.name) : partyText(party), waits: party.waits };
    }
    if (sa) {
      const found = accounts.find(id);
      return { name: found ? serviceAccountName(found.name) : t("orgHome.serviceAccount", "Service account"), waits: found === undefined };
    }
    if (id === session.user.id) return { name: t("orgHome.nameYou", "{name} (you)", { name: session.user.name }) };
    const m = orgMembers.find(id);
    const unknown = orgMembers.failed(id) ? t("orgHome.member", "Member") : t("orgHome.formerMember", "Former member");
    return { name: m ? m.user.name : unknown, waits: m === undefined };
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
    /** What the figures are held against, once both periods are in. */
    against:
      compare && first && daily.data && previous.data && !daily.isPlaceholderData && !previous.isPlaceholderData
        ? { days: byBucket(rows, from, to, g), earlier: prevRowsByIndex, from, to, before, live, first }
        : undefined,
    /** The period's rows couldn't load: its figures are unknown, not zero. */
    lost: daily.isLoadingError,
    toolsTab: (servers?.length ?? 0) > 0 || totals(rows).toolCalls > 0,
    loading: daily.isPending || (!!compare && previous.isLoading),
    refreshing: [daily, previous, byFirst, bySecond].some((q) => q.isPlaceholderData),
    single,
    step: fineStep,
    points,
    prevPoints,
    pointsLoading: fineStep ? fine.isPending : daily.isPending,
    context: single ? { query: context, days: byBucket(context.data ?? [], contextFrom, to, "day") } : undefined,
    grouped,
    changes,
    comparison,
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
    keyLabelled,
    memberLabelled,
    projectOf,
    namesLoading: models.isLoading || projects.isLoading,
    live: to === utcDay(new Date()),
    forecast: month.data ? forecast(month.data, monthFrom, today) : undefined,
    forecastLoading: showCost && month.isPending,
  };
}

export type Overview = ReturnType<typeof useOverview>;
