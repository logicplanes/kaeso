import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { orgUsageQuery, projectUsageQuery, usageSpanQuery, type GroupBy } from "~/api/queries/usage";
import { shiftDay, utcDay } from "~/format/period";
import { useOrgMoney } from "~/kaeso/org-money";
import { byBucket } from "~/kaeso/usage-panels";
import { useHomeChoice } from "./home-choice";
import { homeSearch, WINDOWS, type HomeMetric, type HomeSearch, type Window } from "./home-search";
import { forecastFrom, type MetricId } from "./metrics";
import { useLate } from "./use-late";

type UsageQuery = ReturnType<typeof orgUsageQuery> | ReturnType<typeof projectUsageQuery>;

export interface HomeScope {
  org: string;
  project?: string | undefined;
  canUsage: boolean;
  showCost: boolean;
  /** Whether the page ranks what the usage goes to: an organization's projects, a project's models. */
  ranks: boolean;
  /** The address of the scope's Analytics. */
  analytics: string;
}

/** One answer an overview reads. Once it failed only an answer ends that: asking again doesn't bring back a skeleton. */
function useUsage(query: UsageQuery, options: { enabled: boolean; refetchInterval?: number }) {
  const q = useQuery({ ...query, ...options });
  const failed = q.data === undefined && q.errorUpdateCount > 0;
  return { data: q.data, isPending: q.isPending && !failed, isLoadingError: failed, refetch: q.refetch };
}

// Two periods that change within this are one change to the eye.
const MOMENT = 300;
// As long as a page waits for an answer that shapes it (api/in-time.ts).
const CHART_WAITS = 2_000;

/** A period's usage by day, that of as many days before, and what it went to; only the one on the page is `live` and asked for again. */
function usePeriod({ org, project, canUsage, ranks }: HomeScope, window: Window, today: string, live: boolean) {
  const count = WINDOWS[window];
  const from = shiftDay(today, -(count - 1));
  const before = { from: shiftDay(from, -count), to: shiftDay(from, -1) };
  const usage = (f: string, to: string, by: GroupBy) => (project ? projectUsageQuery(org, project, f, to, by) : orgUsageQuery(org, f, to, by));
  const again = (refetchInterval: number) => (live ? { refetchInterval } : {});
  const now = useUsage(usage(from, today, "day"), { enabled: canUsage, ...again(60_000) });
  const prev = useUsage(usage(before.from, before.to, "day"), { enabled: canUsage });
  const ranking = useUsage(usage(from, today, project ? "model" : "project"), { enabled: canUsage && ranks, ...again(30_000) });
  return { count, from, before, now, prev, ranking, pending: now.isPending || prev.isPending || (ranks && ranking.isPending) };
}

/** An overview's one period and one metric, and the usage its chart, figures and rankings read. */
export function useHome(scope: HomeScope, address: HomeSearch) {
  const { org, project, canUsage, showCost, analytics } = scope;
  // The router hands on what the route's check left out, such as a period that doesn't exist.
  const search = homeSearch({ ...address });
  const { period: chosen, metric: asked, choose } = useHomeChoice(search);
  const metric: HomeMetric = asked === "cost" && !showCost ? "requests" : asked;
  const today = utcDay(new Date());
  // Another period changes the page as a whole: the one before stays, under its own name, until all of the new one is in
  // or the moment is over. What isn't in by then loads in its place, so no figure ever stands under another period's name.
  const [last, setLast] = useState(chosen);
  const waits = usePeriod(scope, chosen, today, false).pending && canUsage && last !== chosen;
  const late = useLate(waits, MOMENT);
  const window = waits && !late ? last : chosen;
  if (window !== last) setLast(window);
  const { count, from, before, now, prev, ranking } = usePeriod(scope, window, today, true);
  const monthFrom = forecastFrom(today);
  const money = useOrgMoney(org);
  const monthly = project ? projectUsageQuery(org, project, monthFrom, today, "day") : orgUsageQuery(org, monthFrom, today, "day");
  const month = useUsage(monthly, { enabled: canUsage && showCost, refetchInterval: 60_000 });
  const span = useQuery({ ...usageSpanQuery(org, project), enabled: canUsage });
  const first = span.data?.first_day;
  const days = byBucket(now.data ?? [], from, today);
  const earlier = byBucket(prev.data ?? [], before.from, before.to);
  const compared = (prev.data ?? []).some((r) => r.requests > 0);
  const none = !!now.data && now.data.length === 0 && !compared;
  // The days before can be higher than these, and the scale would jump when they come: the chart waits for them a while.
  const alone = useLate(!!now.data && prev.isPending, CHART_WAITS);
  // Analytics has no preset of 14 days, so it gets the days themselves.
  const period = chosen === "14d" ? `from=${shiftDay(today, 1 - WINDOWS[chosen])}&to=${today}` : `period=${chosen}`;
  return {
    org,
    project,
    canUsage,
    showCost,
    money,
    /** The period chosen; `count` and `from` are those of the one on the page, which may follow a moment later. */
    window: chosen,
    setWindow: (next: Window) => choose({ period: next }),
    count,
    metric,
    setMetric: (next: HomeMetric) => choose({ metric: next }),
    /** The period and figure as the address says them, for a link to another overview; empty where it says neither. */
    chosen: new URLSearchParams({ ...search }).toString(),
    from,
    today,
    before,
    now,
    prev,
    month,
    /** The usage by project, or by a project's models, over the period. */
    ranking,
    monthFrom,
    monthDays: byBucket(month.data ?? [], `${today.slice(0, 8)}01`, today),
    rows: now.data ?? [],
    days,
    earlier,
    compared,
    /** No requests in the period nor in the one before: a new scope, or one that rests. */
    idle: none && !!prev.data,
    /** The chart waits for its days, and for the days before while they are due or where its own are empty. */
    loading: now.isPending || (!!now.data && prev.isPending && (none || !alone)),
    /** The page still shows the period before the one chosen. */
    refreshing: window !== chosen,
    /** There never was a request; undefined until that is known. */
    never: span.isPending ? undefined : !!span.data && !first,
    /** What the figures are held against, once it is known. */
    against: now.data && prev.data && first ? { days, earlier, from, to: today, before, live: true, first } : undefined,
    /** The scope's Analytics with the costs of the month so far. */
    monthLink: `${analytics}?from=${today.slice(0, 8)}01&to=${today}&metric=cost`,
    /** The scope's Analytics, or one of its views, over the same days. */
    link: ({ view, metric: by }: { view?: string; metric?: MetricId } = {}) => `${analytics}${view ? `/${view}` : ""}?${period}${by ? `&metric=${by}` : ""}`,
  };
}

export type Home = ReturnType<typeof useHome>;
