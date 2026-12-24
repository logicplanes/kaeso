import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { orgUsageQuery, projectUsageQuery, type GroupBy } from "~/api/queries/usage";
import { shiftDay, utcDay } from "~/format/period";
import { useOrgMoney } from "~/kaeso/org-money";
import { byBucket } from "~/kaeso/usage-panels";
import { keepWithin } from "./keep-within";
import { changeSoFar, forecastFrom, type MetricId } from "./metrics";

export const WINDOWS = { "7d": 7, "14d": 14, "30d": 30 } as const;
export type Window = keyof typeof WINDOWS;
export type HomeMetric = Extract<MetricId, "requests" | "tokens" | "cost" | "errors">;

export interface HomeScope {
  org: string;
  project?: string | undefined;
  canUsage: boolean;
  showCost: boolean;
  /** The address of the scope's Analytics. */
  analytics: string;
}

/** An overview's one period and one metric, and the usage its chart, figures and rankings read. */
export function useHome({ org, project, canUsage, showCost, analytics }: HomeScope) {
  const [window, setWindow] = useState<Window>("14d");
  const [metric, setMetric] = useState<HomeMetric>("requests");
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
    setWindow,
    count,
    metric,
    setMetric,
    from,
    today,
    before,
    now,
    prev,
    month,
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
    changeOf: (id: MetricId) => (now.isPlaceholderData || prev.isPlaceholderData ? undefined : changeSoFar(id, days, earlier)),
    /** The scope's Analytics with the costs of the month so far. */
    monthLink: `${analytics}?from=${today.slice(0, 8)}01&to=${today}&metric=cost`,
    /** The scope's Analytics, or one of its views, over the same days. */
    link: ({ view, metric: by }: { view?: string; metric?: MetricId } = {}) => `${analytics}${view ? `/${view}` : ""}?${period}${by ? `&metric=${by}` : ""}`,
  };
}

export type Home = ReturnType<typeof useHome>;
