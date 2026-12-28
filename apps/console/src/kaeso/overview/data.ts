import { useCallback, useState } from "react";
import { useSourceNames } from "~/features/project/sources/names";
import { useQueries, useQuery, type QueryKey, type UseQueryOptions } from "@tanstack/react-query";
import type { TimelineBucket, UsageRow } from "~/api/generated/types";
import { awaitingFirst } from "~/api/first-answer";
import { limitsQuery } from "~/api/queries/limits";
import { mcpServersQuery } from "~/api/queries/mcp-servers";
import { modelTokensQuery } from "~/api/queries/model-tokens";
import { catalogueQuery } from "~/api/queries/models";
import { orgMemberByIdQuery } from "~/api/queries/by-id";
import { orgProjectsQuery } from "~/api/queries/projects";
import { projectServersQuery } from "~/api/queries/tools";
import { orgUsageQuery, projectUsageQuery, timelineQuery, usageSpanQuery, type GroupBy, type TimelineFilter, type TimelineStep } from "~/api/queries/usage";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights, useRequestLogs, useSession } from "~/auth/session";
import { analyticsGranularity } from "~/format/buckets";
import { previousPeriod, shiftDay, utcDay, type PeriodSearch } from "~/format/period";
import { comparedWith, resolvePeriod } from "~/format/presets";
import { t } from "~/i18n";
import { useOrgMoney } from "~/kaeso/org-money";
import { useProviders } from "~/kaeso/providers";
import { byBucket, totals } from "~/kaeso/usage-panels";
import { keyLabel, serviceAccountName, useKeysById, useParties } from "~/features/project/keys/party";
import { useOrgServiceAccounts } from "~/features/org/party";
import { useById } from "~/kaeso/by-id";
import { partyText, userLabel } from "~/kaeso/party";
import type { PartyAvatar } from "~/kaeso/party-avatar";
import { forecast, forecastFrom, type Dimension } from "./metrics";
import { changeQueries, useRowChanges, type Comparison, type RowChanges } from "./row-changes";
import { fill, iso, useMinute } from "./timeline";
import { useHeld } from "./use-held";

const DAY_MS = 86_400_000;
// The timeline answers by the hour for at most 62 days; a chart of hours stays readable for two.
const HOURLY_DAYS = 62;
const CHART_HOURS_DAYS = 2;

export interface Scope {
  org: string;
  project?: string | undefined;
}

/** The hours of the same period stay while its end moves with the minute; those of another one never stand in. */
function sameDays(key: QueryKey) {
  const days = (k: QueryKey) => {
    const { from, to, ...rest } = k.at(-1) as { from: string; to: string };
    return JSON.stringify([k.slice(0, -1), from, iso(Date.parse(to) - 1).slice(0, 10), rest]);
  };
  return (rows: TimelineBucket[] | undefined, query: { queryKey: QueryKey } | undefined) => (query && days(query.queryKey) === days(key) ? rows : undefined);
}

/** The questions a view asks about the period its address names, each with whether it is asked. */
function periodQueries({ org, project }: Scope, search: PeriodSearch, first: string | null | undefined, nowMs: number, logsOn: boolean) {
  const { from, to, period } = resolvePeriod(search, first);
  const g = analyticsGranularity(from, to);
  const before = previousPeriod(from, to);
  const compare = comparedWith(period, from, to);
  // Weeks and months aren't cut at today, so they count whole.
  const live = g === "day" && to === utcDay(new Date(nowMs));
  const startMs = Date.parse(`${from}T00:00:00Z`);
  const endMs = Math.min(Date.parse(`${to}T00:00:00Z`) + DAY_MS, nowMs + 60_000);
  const periodMs = Date.parse(`${to}T00:00:00Z`) + DAY_MS - startMs;
  const hourly = logsOn && periodMs <= HOURLY_DAYS * DAY_MS;
  const step: TimelineStep | undefined = hourly && periodMs <= CHART_HOURS_DAYS * DAY_MS ? "hour" : undefined;
  const usage = (by: GroupBy) => (f: string, t: string) => (project ? projectUsageQuery(org, project, f, t, by) : orgUsageQuery(org, f, t, by));
  const hours = (shift: number, filter?: TimelineFilter) => {
    const q = timelineQuery(org, project, iso(startMs - shift), iso(endMs - shift), "hour", filter);
    return { ...q, placeholderData: sameDays(q.queryKey) };
  };
  return {
    from,
    to,
    period,
    g,
    before,
    compare,
    live,
    startMs,
    endMs,
    periodMs,
    hourly,
    step,
    daily: usage(g)(from, to),
    previous: { ...usage(g)(before.from, before.to), enabled: !!compare },
    fine: { ...hours(0), enabled: hourly, retry: false },
    finePrev: { ...hours(periodMs), enabled: !!step && !!compare },
    failures: { ...hours(0, { group_by: "error_kind", failed: true }), enabled: hourly, retry: false },
    grouped: (by: GroupBy) => usage(by)(from, to),
  };
}

const anyPending = (results: { isPending: boolean }[]) => results.some((r) => r.isPending);

/** `own` is a grouping the view on the page adds to those every view reads, so another period waits for its rows too. */
export function useOverview(scope: Scope, search: PeriodSearch, own?: GroupBy) {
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
  const money = useOrgMoney(org);
  const nowMs = useMinute();
  const [main, second]: [Dimension, Dimension] = project ? ["model", "key"] : ["model", "project"];
  const isReady = (id: PeriodSearch["period"]) => canUsage && (id !== "all" || !span.isPending);

  // The period chosen, and the one on the page, which follows once its answers are in or a moment later.
  const chosen = periodQueries(scope, search, first, nowMs, logsOn);
  const asked = [
    chosen.daily,
    chosen.previous,
    chosen.fine,
    chosen.finePrev,
    chosen.failures,
    ...[...new Set<GroupBy>([main, second, ...(own ? [own] : [])])].flatMap((by) => {
      const { beforeQuery, todayQuery } = changeQueries({ org, project, ...chosen, on: true }, by);
      return [chosen.grouped(by), { ...beforeQuery, enabled: !!chosen.compare }, { ...todayQuery, enabled: !!chosen.compare && chosen.live }];
    }),
  ].filter((q) => isReady(chosen.period) && !("enabled" in q && q.enabled === false));
  const waiting = useQueries({ queries: asked as unknown as UseQueryOptions[], combine: anyPending }) || (canUsage && !isReady(chosen.period));
  const key = JSON.stringify([search.period, search.from, search.to]);
  const shownKey = useHeld(key, waiting);
  const [shownPeriod, shownFrom, shownTo] = JSON.parse(shownKey) as [PeriodSearch["period"], string?, string?];
  const p = shownKey === key ? chosen : periodQueries(scope, { period: shownPeriod, from: shownFrom, to: shownTo }, first, nowMs, logsOn);
  const { from, to, period, g, before, compare, live, startMs, endMs, periodMs, hourly, step } = p;
  const ready = isReady(period);
  const base = (f: string, tt: string, by: GroupBy) => (project ? projectUsageQuery(org, project, f, tt, by) : orgUsageQuery(org, f, tt, by));

  const daily = useQuery({ ...p.daily, enabled: ready });
  const fine = useQuery({ ...p.fine, enabled: ready && hourly });
  // The request log expires before the usage does; a day it no longer holds would chart as zero. A day the hours only
  // cover up to `until` may have had its requests later.
  const expired = (days: UsageRow[] | undefined, hours: typeof fine, until: number) =>
    !!hours.data &&
    !!days?.some((d) => d.requests > 0 && Date.parse(`${d.key}T00:00:00Z`) + DAY_MS <= until && !hours.data.some((b) => b.start.startsWith(d.key)));
  const fineStep = fine.isError || (step && expired(daily.data, fine, endMs)) ? undefined : step;
  const finePrev = useQuery({ ...p.finePrev, enabled: ready && !!step && !!compare });
  const failures = useQuery({ ...p.failures, enabled: ready && hourly });
  const today = utcDay(new Date(nowMs));
  const monthFrom = forecastFrom(today);
  const month = useQuery({ ...base(monthFrom, today, "day"), enabled: ready && showCost });
  const single = from === to;
  const contextFrom = shiftDay(to, -13);
  const context = useQuery({ ...base(contextFrom, to, "day"), enabled: ready && single });
  const previous = useQuery({ ...p.previous, enabled: ready && !!compare });
  const byFirst = useQuery({ ...p.grouped(main), enabled: ready });
  const bySecond = useQuery({ ...p.grouped(second), enabled: ready });
  const grouped: Partial<Record<Dimension, typeof byFirst>> = { [main]: byFirst, [second]: bySecond };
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
  const firstChanges = useRowChanges(comparison, main);
  const secondChanges = useRowChanges(comparison, second);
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
  const parties = useParties(org, project ?? "");
  // Keys that belong to a model's token, which the project's keys don't list.
  const modelTokens = useQuery({ ...modelTokensQuery(org, project ?? ""), enabled: own === "key" && !!project && can("keys.all.view") });

  const modelName = (key: string, kpmrName?: string | null) => {
    const id = key.split("/").slice(1).join("/");
    if (!id) return t("project.overview.noModel", "No model");
    return models.data?.find((m) => m.model_id === id && key.startsWith(`${m.provider}/`))?.effective.display_name || kpmrName || id;
  };
  // Keys and people are named by id as they are drawn: a grouping can list hundreds, and a page shows a few of them.
  const isKey = (id: string) => id !== "playground" && !id.startsWith("source:") && !modelTokens.data?.items.some((token) => token.id === id);
  const keyLabelled = (id: string, find = keys.find): { name: string; waits?: boolean | undefined } => {
    if (id === "playground") return { name: t("project.overview.playground", "Playground") };
    if (id.startsWith("source:")) return { name: sources.asKey(id.slice(7)) };
    const token = modelTokens.data?.items.find((x) => x.id === id);
    if (token) return { name: token.name };
    if (modelTokens.isLoading) return { name: id, waits: true };
    const key = find(id);
    return { name: key ? keyLabel(key) : id, waits: key === undefined };
  };
  const partyOf = (k: string) => {
    const [kind, id = ""] = k.split(":");
    return { kind: kind === "service_account" ? ("service_account" as const) : ("user" as const), id };
  };
  const memberLabelled = (k: string, find = { member: orgMembers.find, account: accounts.find }): { name: string; waits?: boolean | undefined } => {
    const { kind, id } = partyOf(k);
    const sa = kind === "service_account";
    if (project) {
      const party = parties.label({ kind, id });
      return { name: sa ? serviceAccountName(party.name) : partyText(party), waits: party.waits };
    }
    if (sa) {
      const found = find.account(id);
      return { name: found ? serviceAccountName(found.name) : t("orgHome.serviceAccount", "Service account"), waits: found === undefined };
    }
    if (id === session.user.id) return { name: t("orgHome.nameYou", "{name} (you)", { name: session.user.name }) };
    const m = find.member(id);
    const unknown = orgMembers.failed(id) || !orgRights.has("members.view") ? t("orgHome.member", "Member") : t("orgHome.formerMember", "Former member");
    return { name: m ? m.user.name : unknown, waits: m === undefined };
  };
  /** What a row of a member shows beside the name: its picture and, in an organization, a service account's project and the id of who is gone. */
  const memberMore = (k: string): { picture?: Parameters<typeof PartyAvatar>[0]; beside?: string | undefined } => {
    const { kind, id } = partyOf(k);
    if (project) return { picture: { kind, label: parties.label({ kind, id }) } };
    if (kind === "service_account") {
      const found = accounts.find(id);
      return { picture: { kind, label: { name: found?.name ?? id } }, beside: found ? projectOf(found.project_id)?.name : id };
    }
    const m = orgMembers.find(id);
    return m ? { picture: { kind, label: userLabel(m.user) } } : { beside: id };
  };
  const projectOf = (id: string) => projects.data?.find((p) => p.id === id);
  /** Names every row of a grouping, also those the page never drew, for its CSV. */
  const loadNames = async (dim: Dimension, all: UsageRow[]): Promise<(r: UsageRow) => string> => {
    const ids = all.map((r) => r.key);
    if (dim === "key") {
      const find = await keys.load(ids.filter(isKey));
      return (r) => keyLabelled(r.key, find).name;
    }
    if (dim === "member" && project) {
      const name = await parties.load(ids.map(partyOf));
      return (r) => {
        const p = partyOf(r.key);
        return p.kind === "service_account" ? serviceAccountName(name(p)) : name(p);
      };
    }
    if (dim === "member") {
      const of = (kind: string) => ids.map(partyOf).flatMap((p) => (p.kind === kind ? [p.id] : []));
      const [member, account] = await Promise.all([orgMembers.load(of("user")), accounts.load(of("service_account"))]);
      // A file is read by others, for whom "(you)" is someone else.
      return (r) => (r.key === `user:${session.user.id}` ? session.user.name : memberLabelled(r.key, { member, account }).name);
    }
    return (r) => (dim === "model" ? modelName(r.key, r.name) : (projectOf(r.key)?.name ?? r.key));
  };

  // Only MCP calls count as tool calls, so their tab shows where there are MCP servers: a list the route loads before
  // the period's numbers, so the tabs are settled from the first frame. Calls in the period count too, for servers
  // since removed and for people who can't see the list.
  const projectServers = useQuery({ ...projectServersQuery(org, project ?? ""), enabled: !!project && can("tools.view") });
  const orgServers = useQuery({ ...mcpServersQuery(org), enabled: !project && orgRights.has("mcp_servers.view") });
  const servers = project ? projectServers.data : orgServers.data;

  const rows = daily.data ?? [];
  // Once seen, their tab stays while another period loads, or it would leave and come back.
  const calls = totals(rows).toolCalls > 0;
  const [called, setCalled] = useState(calls);
  if (daily.data && called !== calls) setCalled(calls);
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
      compare && first && daily.data && previous.data
        ? { days: byBucket(rows, from, to, g), earlier: prevRowsByIndex, from, to, before, live, first }
        : undefined,
    /** The period's rows couldn't load: its figures are unknown, not zero. */
    lost: daily.isLoadingError,
    toolsTab: (servers?.length ?? 0) > 0 || called,
    loading: daily.isPending || (!!compare && previous.isLoading),
    /** The page still shows the period before the one chosen. */
    refreshing: shownKey !== key,
    /** The period as the address names it, for what leads on from here. */
    chosen: { from: chosen.from, to: chosen.to, period: chosen.period },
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
    memberMore,
    loadNames,
    projectOf,
    // Only until they first answer: another part of the page may ask again for a list that failed, and the rows stay then.
    namesLoading: (models.isLoading && awaitingFirst(models)) || (projects.isLoading && awaitingFirst(projects)),
    live: to === utcDay(new Date()),
    forecast: month.data ? forecast(month.data, monthFrom, today) : undefined,
    forecastLoading: showCost && month.isPending,
  };
}

export type Overview = ReturnType<typeof useOverview>;
