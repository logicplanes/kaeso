import { formatLocale, formatNumber, formatPercent, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { UsageRow } from "~/api/generated/types";
import { shiftDay } from "~/format/period";
import { t } from "~/i18n";
import { totalTokens } from "~/kaeso/tokens";
import type { Money } from "~/format/currency";
import { totals } from "~/kaeso/usage-panels";

export type MetricId = "requests" | "tokens" | "cost" | "errors" | "tools" | "cache";
export type Dimension = "project" | "model" | "key" | "member";

export interface Metric {
  id: MetricId;
  label: () => string;
  color: string;
  of: (r: UsageRow | undefined) => number;
  rank: (r: UsageRow) => number;
  /** `money` writes amounts of spend in the organization's currency. */
  format: (v: number, money: Money) => string;
  formatRank: (v: number, money: Money) => string;
  better: "up" | "down" | "none";
}

export function cacheHit(rows: UsageRow[]): number | null {
  const read = rows.reduce((a, r) => a + r.cache_read_tokens, 0);
  const all = rows.reduce((a, r) => a + r.input_tokens + r.cache_read_tokens + r.cache_write_tokens, 0);
  return all ? read / all : null;
}

/** A share in whole percents; one that isn't nothing but rounds to it reads "<1%", and one that isn't everything ">99%". */
export function formatShare(share: number): string {
  if (share > 0 && share < 0.005) return `<${formatPercent(0.01, 0)}`;
  if (share < 1 && share >= 0.995) return `>${formatPercent(0.99, 0)}`;
  return formatPercent(share, 0);
}

/** The line of the period before, beside a metric's own color. */
export const PREVIOUS = "var(--k-text-tertiary)";

// The chart palette's tokens by name: importing VIZ would load the chart code into every page that shows a metric.
const viz = (i: number) => `var(--k-viz-${i + 1})`;
const costOf = (r: UsageRow | undefined) => Number(r?.converted_cost ?? 0);
const tokens = (v: number) => formatTokens(v);

export const METRICS: Record<MetricId, Metric> = {
  requests: {
    id: "requests",
    label: () => t("common.requests", "Requests"),
    color: viz(0),
    of: (r) => r?.requests ?? 0,
    rank: (r) => r.requests,
    format: (v) => formatNumber(v),
    formatRank: (v) => formatNumber(v),
    better: "none",
  },
  tokens: {
    id: "tokens",
    label: () => t("common.tokens", "Tokens"),
    color: viz(1),
    of: (r) => (r ? totalTokens(r) : 0),
    rank: (r) => totalTokens(r),
    format: tokens,
    formatRank: tokens,
    better: "none",
  },
  cost: {
    id: "cost",
    label: () => t("common.cost", "Cost"),
    color: viz(2),
    of: costOf,
    rank: (r) => costOf(r),
    format: (v, money) => money.tile(v.toFixed(6)),
    formatRank: (v, money) => money.period(v.toFixed(6)),
    better: "none",
  },
  errors: {
    id: "errors",
    label: () => t("kaeso.overview.errorRate", "Error rate"),
    color: viz(3),
    of: (r) => (r && r.requests ? r.errors / r.requests : 0),
    rank: (r) => r.errors,
    format: (v) => formatPercent(v),
    formatRank: (v) => formatNumber(v),
    better: "down",
  },
  tools: {
    id: "tools",
    label: () => t("kaeso.usage.toolCalls", "Tool calls"),
    color: viz(4),
    of: (r) => r?.tool_calls ?? 0,
    rank: (r) => r.tool_calls,
    format: (v) => formatNumber(v),
    formatRank: (v) => formatNumber(v),
    better: "none",
  },
  cache: {
    id: "cache",
    label: () => t("kaeso.overview.cacheHit", "Cache hit"),
    color: viz(5),
    of: (r) => cacheHit(r ? [r] : []) ?? 0,
    rank: (r) => r.cache_read_tokens,
    format: (v) => formatPercent(v, 0),
    formatRank: tokens,
    better: "up",
  },
};

/** A metric's formatter for a chart, with amounts of spend in `money`. */
export const formatWith = (id: MetricId, money: Money) => (v: number) => METRICS[id].format(v, money);

export const change = (now: number, before: number | undefined) => (before ? (now - before) / before : undefined);

// Ten times as much says that the days before were hardly used, not how much more this period is.
const MOST_CHANGE = 10;

/** A period up to today against the one before, day for day: today is still running, so it and its counterpart stay out. */
export function changeSoFar(id: MetricId, days: { row: UsageRow | undefined }[], before: { row: UsageRow | undefined }[]): number | undefined {
  const whole = (list: typeof days) => list.slice(0, days.length - 1).flatMap((d) => (d.row ? [d.row] : []));
  const [now, then] = [whole(days), whole(before)];
  if (!now.length || !then.length) return undefined;
  // A percentage of a percentage is misread, so a rate changes by points, and by nothing where they round to nothing.
  if (id === "errors") {
    const points = metricTotal(id, now) - metricTotal(id, then);
    return Math.abs(points) < 0.00005 ? undefined : points;
  }
  const c = change(metricTotal(id, now), metricTotal(id, then));
  return c !== undefined && c < MOST_CHANGE ? c : undefined;
}

export function runningTotal(values: number[]): number[] {
  const out: number[] = [];
  for (const v of values) out.push((out.at(-1) ?? 0) + v);
  return out;
}

export type Ranked = Exclude<Dimension, "member">;

const RANKED_BY: Record<Ranked, (by: string) => string> = {
  project: (by) => t("kaeso.overview.topProjects", "Projects by {metric}", { metric: by }),
  model: (by) => t("kaeso.overview.topModels", "Models by {metric}", { metric: by }),
  key: (by) => t("kaeso.overview.topKeys", "Keys by {metric}", { metric: by }),
};
// German nouns keep their capital inside a sentence.
const inSentence = (label: string) => (formatLocale().startsWith("de") ? label : label.toLowerCase());

export const rankedBy = (dim: Ranked, metric: MetricId) =>
  RANKED_BY[dim](metric === "errors" ? t("kaeso.overview.failures", "failed requests") : inSentence(METRICS[metric].label()));

export function metricTotal(id: MetricId, rows: UsageRow[]): number {
  const s = totals(rows);
  switch (id) {
    case "requests":
      return s.requests;
    case "tokens":
      return s.tokens;
    case "cost":
      return Number(s.cost ?? 0);
    case "errors":
      return s.requests ? s.errors / s.requests : 0;
    case "tools":
      return s.toolCalls;
    case "cache":
      return cacheHit(rows) ?? 0;
  }
}

/** Spend so far this month and where it lands if the last seven full days keep their pace. */
// The pace takes the seven days before `today`, which reach into the previous month during the
// first week; the rows the forecast reads start there.
export function forecastFrom(today: string): string {
  const monthStart = `${today.slice(0, 8)}01`;
  const weekAgo = shiftDay(today, -7);
  return weekAgo < monthStart ? weekAgo : monthStart;
}

export function forecast(rows: UsageRow[], from: string, to: string) {
  const monthStart = `${to.slice(0, 8)}01`;
  if (from > forecastFrom(to)) return undefined;
  const byDay = new Map(rows.map((r) => [r.key, Number(r.converted_cost ?? 0)]));
  const [y = 1970, m = 1, d = 1] = to.split("-").map(Number);
  const daysInMonth = new Date(Date.UTC(y, m, 0)).getUTCDate();
  let soFar = 0;
  for (let day = monthStart; day <= to; day = shiftDay(day, 1)) soFar += byDay.get(day) ?? 0;
  let week = 0;
  for (let i = 1; i <= 7; i++) week += byDay.get(shiftDay(to, -i)) ?? 0;
  const pace = week / 7;
  const today = byDay.get(to) ?? 0;
  return { soFar, projected: soFar - today + pace * (daysInMonth - d + 1), month: monthStart };
}
