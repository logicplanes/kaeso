import { formatLocale, formatNumber, formatPercent, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { Change } from "@logicplanes/kaeso-ui";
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
  /** What a chart draws for a day; NaN for a rate of nothing, which has no point there instead of a zero. */
  of: (r: UsageRow | undefined) => number;
  rank: (r: UsageRow) => number;
  /** `money` writes amounts of spend in the organization's currency. */
  format: (v: number, money: Money) => string;
  formatRank: (v: number, money: Money) => string;
  better: "up" | "down" | "none";
}

/** A share of something, whose curve starts at zero, a small one too. */
export const isRate = (id: MetricId): boolean => id === "errors" || id === "cache";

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

/** A rate to a tenth of a percent, such as failed requests; some never read 0%, and not quite all never 100%. */
export function formatRate(rate: number): string {
  if (rate > 0 && rate < 0.0005) return `<${formatPercent(0.001)}`;
  if (rate < 1 && rate >= 0.9995) return `>${formatPercent(0.999)}`;
  return formatPercent(rate);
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
    of: (r) => (r?.requests ? r.errors / r.requests : NaN),
    rank: (r) => r.errors,
    format: (v) => formatRate(v),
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
    of: (r) => cacheHit(r ? [r] : []) ?? NaN,
    rank: (r) => r.cache_read_tokens,
    format: (v) => formatShare(v),
    formatRank: tokens,
    better: "up",
  },
};

/** A metric's formatter for a chart, with amounts of spend in `money`. */
export const formatWith = (id: MetricId, money: Money) => (v: number) => METRICS[id].format(v, money);

const change = (now: number, before: number | undefined) => (before ? (now - before) / before : undefined);

// Ten times as much says that the days before were hardly used, not how much more this period is.
const TOO_MUCH = 10;
// Fewer requests than this make any change chance.
const LEAST_REQUESTS = 100;

/** A period against the one before, day for day: in one up to today, which still runs, today and its counterpart stay out. */
export function changeSoFar(id: MetricId, days: { row: UsageRow | undefined }[], before: { row: UsageRow | undefined }[], live = true): number | undefined {
  const whole = (list: typeof days) => (live ? list.slice(0, days.length - 1) : list).flatMap((d) => (d.row ? [d.row] : []));
  return changeOf(id, whole(days), whole(before));
}

/** The one rule for a change, of a whole period and of a single row: nothing where chance or rounding would speak. */
export function changeOf(id: MetricId, now: UsageRow[], then: UsageRow[]): number | undefined {
  const [requests, base] = [metricTotal("requests", now), metricTotal("requests", then)];
  if (base < LEAST_REQUESTS || requests >= base * TOO_MUCH) return undefined;
  // A percentage of a percentage is misread, so a rate changes by points.
  if (id === "errors") {
    if (requests < LEAST_REQUESTS) return undefined;
    const points = metricTotal(id, now) - metricTotal(id, then);
    return Math.abs(points) < 0.00005 ? undefined : points;
  }
  const c = change(metricTotal(id, now), metricTotal(id, then));
  // What rounds to nothing is no change.
  return c !== undefined && c < TOO_MUCH - 1 && Math.round(Math.abs(c) * 1_000) > 0 ? c : undefined;
}

/** A change as the library draws it: a rate's in points, and in colour only where one direction is better. */
export const asChange = (id: MetricId, value: number | undefined): Change | undefined =>
  value === undefined ? undefined : { value, better: METRICS[id].better, ...(id === "errors" ? { unit: "points" as const } : {}) };

/** A row of a period less what `part` of it holds, such as today; two answers a moment apart never leave less than nothing. */
export function without(row: UsageRow, part: UsageRow | undefined): UsageRow {
  if (!part) return row;
  const rest = { ...row };
  for (const key of [
    "requests",
    "errors",
    "input_tokens",
    "output_tokens",
    "cache_read_tokens",
    "cache_write_tokens",
    "reasoning_tokens",
    "tool_calls",
    "unpriced",
  ] as const)
    rest[key] = Math.max(0, row[key] - part[key]);
  if (row.converted_cost) rest.converted_cost = Math.max(0, Number(row.converted_cost) - Number(part.converted_cost ?? 0)).toFixed(9);
  return rest;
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
      return s.requests ? s.errors / s.requests : NaN;
    case "tools":
      return s.toolCalls;
    case "cache":
      return cacheHit(rows) ?? NaN;
  }
}

/** A figure over its rows; a rate of nothing is a dash, not 0%. */
export function formatTotal(id: MetricId, rows: UsageRow[], money: Money): string {
  const total = metricTotal(id, rows);
  return Number.isNaN(total) ? "—" : METRICS[id].format(total, money);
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
