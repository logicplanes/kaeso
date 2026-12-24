import { useQuery } from "@tanstack/react-query";
import { orgUsageQuery, projectUsageQuery, usageSpanQuery, type GroupBy } from "~/api/queries/usage";
import { shiftDay, utcDay } from "~/format/period";
import { useOrgMoney } from "~/kaeso/org-money";
import { byBucket } from "~/kaeso/usage-panels";
import { keepWithin } from "./keep-within";
import { useHomeChoice } from "./home-choice";
import { WINDOWS, type HomeMetric, type HomeSearch, type Window } from "./home-search";
import { changeSoFar, forecastFrom, type MetricId } from "./metrics";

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

/** An overview's one period and one metric, and the usage its chart, figures and rankings read. */
export function useHome({ org, project, canUsage, showCost, ranks, analytics }: HomeScope, search: HomeSearch) {
  const { period: window, metric: asked, choose } = useHomeChoice(search);
  const metric: HomeMetric = asked === "cost" && !showCost ? "requests" : asked;
  const today = utcDay(new Date());
  const count = WINDOWS[window];
  const from = shiftDay(today, -(count - 1));
  const before = { from: shiftDay(from, -count), to: shiftDay(from, -1) };
  const monthFrom = forecastFrom(today);
  const money = useOrgMoney(org);
  const usage = (f: string, to: string, by: GroupBy) => {
    const q = project ? projectUsageQuery(org, project, f, to, by) : orgUsageQuery(org, f, to, by);
    return { ...q, placeholderData: keepWithin(q.queryKey, by) };
  };
  const now = useQuery({ ...usage(from, today, "day"), enabled: canUsage, refetchInterval: 60_000 });
  const prev = useQuery({ ...usage(before.from, before.to, "day"), enabled: canUsage });
  const month = useQuery({ ...usage(monthFrom, today, "day"), enabled: canUsage && showCost, refetchInterval: 60_000 });
  const ranking = useQuery({ ...usage(from, today, project ? "model" : "project"), enabled: canUsage && ranks, refetchInterval: 30_000 });
  const span = useQuery({ ...usageSpanQuery(org, project), enabled: canUsage });
  const first = span.data?.first_day;
  const days = byBucket(now.data ?? [], from, today);
  const earlier = byBucket(prev.data ?? [], before.from, before.to);
  // The days before are in for the same period as the days shown, not for the one shown last.
  const settled = !prev.isPending && prev.isPlaceholderData === now.isPlaceholderData;
  const compared = settled && (prev.data ?? []).some((r) => r.requests > 0);
  const none = !!now.data && now.data.length === 0 && !compared;
  // Analytics has no preset of 14 days, so it gets the days themselves.
  const period = window === "14d" ? `from=${from}&to=${today}` : `period=${window}`;
  return {
    org,
    project,
    canUsage,
    showCost,
    money,
    window,
    setWindow: (next: Window) => choose({ period: next }),
    count,
    metric,
    setMetric: (next: HomeMetric) => choose({ metric: next }),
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
    idle: none && settled && !!prev.data,
    /** Neither the days nor, where they are empty, the days before are in. */
    loading: now.isPending || (none && !settled),
    /** Something on the page still counts the period shown before. */
    refreshing: [now, prev, ranking].some((q) => q.isPlaceholderData),
    /** There never was a request; undefined until that is known. */
    never: span.isPending ? undefined : !!span.data && !first,
    /** Usage began within the days it would be held against, so more of it says nothing. */
    tooNew: !!first && first >= before.from,
    changeOf: (id: MetricId) =>
      now.isPlaceholderData || prev.isPlaceholderData || !first || first >= before.from ? undefined : changeSoFar(id, days, earlier),
    /** The scope's Analytics with the costs of the month so far. */
    monthLink: `${analytics}?from=${today.slice(0, 8)}01&to=${today}&metric=cost`,
    /** The scope's Analytics, or one of its views, over the same days. */
    link: ({ view, metric: by }: { view?: string; metric?: MetricId } = {}) => `${analytics}${view ? `/${view}` : ""}?${period}${by ? `&metric=${by}` : ""}`,
  };
}

export type Home = ReturnType<typeof useHome>;
