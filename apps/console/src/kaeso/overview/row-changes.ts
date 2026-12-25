import { useQuery } from "@tanstack/react-query";
import type { Change } from "@logicplanes/kaeso-ui";
import type { UsageRow } from "~/api/generated/types";
import { orgUsageQuery, projectUsageQuery, type GroupBy } from "~/api/queries/usage";
import { shiftDay } from "~/format/period";
import { t } from "~/i18n";
import { asChange, changeOf, without, type MetricId } from "./metrics";

/** A period and the one before it, as a grouping's rows are held against each other. */
export interface Comparison {
  org: string;
  project?: string | undefined;
  from: string;
  to: string;
  before: { from: string; to: string };
  /** Whether the period has one before it. */
  on: boolean;
  /** Up to today, which still runs: today and the day it would be held against stay out, as in the figures above the rows. */
  live: boolean;
  /** Usage began in the days before, so they say nothing; undefined until that is known. */
  tooNew: boolean | undefined;
}

/** What the changes of a grouping's rows are read from: the days before, and today while it still runs. */
export function changeQueries(c: Omit<Comparison, "tooNew">, by: GroupBy) {
  const usage = (from: string, to: string) => (c.project ? projectUsageQuery(c.org, c.project, from, to, by) : orgUsageQuery(c.org, from, to, by));
  const today = usage(c.to, c.to);
  return {
    beforeQuery: usage(c.before.from, c.live ? shiftDay(c.before.to, -1) : c.before.to),
    // Named by its period too, so today's rows always load beside the rows they are taken off.
    todayQuery: { ...today, queryKey: [...today.queryKey.slice(0, -1), { from: c.to, to: c.to, groupBy: by, beside: c.from }] },
  };
}

/**
 * How a grouping's rows changed, by the rule of the figures above them (`changeOf`). Today is asked for alone and taken off:
 * the period's whole days as a question of their own would take as long as the period itself.
 */
export function useRowChanges(c: Comparison, by: GroupBy, enabled = true) {
  const on = c.on && enabled;
  const { beforeQuery, todayQuery } = changeQueries(c, by);
  const before = useQuery({ ...beforeQuery, enabled: on });
  const today = useQuery({ ...todayQuery, enabled: on && c.live });
  const asked = c.live ? [before, today] : [before];
  const ready = on && c.tooNew !== undefined && asked.every((q) => q.data);
  const was = new Map((before.data ?? []).map((r) => [r.key, r]));
  const running = new Map((c.live && today.data ? today.data : []).map((r) => [r.key, r]));
  const whole = (r: UsageRow) => without(r, running.get(r.key));
  return {
    ready,
    tooNew: c.tooNew === true,
    pending: on && (c.tooNew === undefined || asked.some((q) => q.isPending)),
    failed: asked.some((q) => q.isError),
    refetch: () => void asked.filter((q) => q.isError).forEach((q) => void q.refetch()),
    /** The rows of the days before. */
    before: ready ? (before.data ?? []) : [],
    was: (key: string) => was.get(key)?.requests ?? 0,
    whole,
    of: (id: MetricId, r: UsageRow): Change | string | undefined => {
      if (!ready || c.tooNew) return undefined;
      const then = was.get(r.key);
      return then?.requests ? asChange(id, changeOf(id, [whole(r)], [then])) : t("kaeso.analytics.newInPeriod", "New");
    },
  };
}

export type RowChanges = ReturnType<typeof useRowChanges>;
