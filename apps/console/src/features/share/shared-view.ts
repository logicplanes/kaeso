import { formatNumber, formatPercent } from "@logicplanes/kaeso-ui/format";
import type { SharedBreakdown, SharedLimit, SharedRow, SharedView, UsageRow } from "~/api/generated/types";
import { sumAmounts, type Money } from "~/format/currency";
import { clientLabel } from "~/format/clients";
import { dayFormat, daysBetween, shiftDay } from "~/format/period";
import { locale, t } from "~/i18n";
import { csvText } from "~/kaeso/usage-table";
import { changeSoFar, formatShare, METRICS, metricTotal, type MetricId } from "~/kaeso/overview/metrics";

/** What a link leaves out. */
export interface Hidden {
  costs: boolean;
  members: boolean;
  keys: boolean;
  projects: boolean;
  organization: boolean;
}

/** A preview's answer, which holds everything its maker sees, as the link shows it: the page and its miniature are drawn from the same thing. */
export function asShown(v: SharedView, hidden: Hidden, over: Partial<Pick<SharedView, "title" | "live" | "metric">> = {}): SharedView {
  const names: Record<string, boolean> = { project: hidden.projects, key: hidden.keys, member: hidden.members };
  const row = (r: SharedRow): SharedRow => (hidden.costs ? { ...r, cost: null, converted_cost: null } : r);
  return {
    ...v,
    ...over,
    organization: hidden.organization ? "" : v.organization,
    organization_picture: v.organization_picture && !hidden.organization,
    project: hidden.projects ? null : (v.project ?? null),
    member: hidden.members ? null : (v.member ?? null),
    costs: v.costs && !hidden.costs,
    days: v.days.map(row),
    previous_days: v.previous_days.map(row),
    breakdowns: v.breakdowns.map((b) => ({
      ...b,
      rows: b.rows.map((r) => ({ ...row(r), ...(names[b.by] ? { name: null } : {}) })),
    })),
    limits: v.limits
      .filter((l) => !hidden.costs || l.kind !== "spend_budget")
      .map((l) => ((l.level === "key" ? hidden.keys : hidden.members) ? { ...l, name: null } : l)),
  };
}

/** A shared row as the usage panels count it. */
export function asUsage(r: SharedRow, currency: string): UsageRow {
  return {
    key: r.key ?? "",
    requests: r.requests,
    errors: r.errors,
    input_tokens: r.input_tokens,
    output_tokens: r.output_tokens,
    cache_read_tokens: r.cache_read_tokens,
    cache_write_tokens: r.cache_write_tokens,
    reasoning_tokens: r.reasoning_tokens,
    cost: r.cost ?? null,
    converted_cost: r.converted_cost ?? null,
    currency,
    tool_calls: r.tool_calls,
    tool_call_errors: 0,
    unpriced: 0,
    media: { images: 0, characters: 0, audio_ms: 0, videos: 0, video_ms: 0 },
  };
}

/** What a breakdown row is called on the page: its model, provider or client, its name, or its place when the link hides names. */
export function rowLabel(by: string, r: SharedRow): string {
  if (r.key === "playground") return t("kaeso.share.playground", "Playground");
  if (r.name) return r.name;
  if (r.number) {
    if (r.key === "source") return t("kaeso.share.sourceNumber", "Source {n}", { n: r.number });
    if (by === "member") return t("kaeso.share.memberNumber", "Member {n}", { n: r.number });
    if (by === "key") return t("kaeso.share.keyNumber", "Key {n}", { n: r.number });
    return t("kaeso.share.projectNumber", "Project {n}", { n: r.number });
  }
  const key = r.key ?? "";
  if (by === "client") return clientLabel(key);
  return key || t("kaeso.share.unknown", "Unknown");
}

const BREAKDOWNS: Record<string, () => string> = {
  project: () => t("kaeso.share.byProject", "Projects"),
  model: () => t("kaeso.share.byModel", "Models"),
  provider: () => t("kaeso.share.byProvider", "Providers"),
  member: () => t("kaeso.share.byMember", "Members"),
  key: () => t("kaeso.share.byKey", "Keys"),
  client: () => t("kaeso.share.byClient", "Apps"),
};

export const breakdownTitle = (by: string) => BREAKDOWNS[by]?.() ?? by;

const COUNTS = [
  "requests",
  "errors",
  "input_tokens",
  "output_tokens",
  "cache_read_tokens",
  "cache_write_tokens",
  "reasoning_tokens",
  "tool_calls",
] as const satisfies readonly (keyof SharedRow)[];

const providerOf = (route: SharedRow): string | undefined => /^[^:]*:[^:]*:(.+)$/.exec(route.key ?? "")?.[1];

/** The rows of the routes added up by their provider: which formats a request went through says nothing to whom the page is for. */
function providers(routes: SharedBreakdown): SharedBreakdown {
  const by = new Map<string, SharedRow>();
  for (const r of routes.rows) {
    const provider = providerOf(r);
    if (!provider) continue;
    const sum = by.get(provider);
    if (!sum) {
      by.set(provider, { ...r, key: provider });
      continue;
    }
    for (const k of COUNTS) sum[k] += r[k];
    for (const k of ["cost", "converted_cost"] as const) if (sum[k] != null) sum[k] = sumAmounts([sum[k], r[k]]);
  }
  return { by: "provider", rows: [...by.values()] };
}

/** The names of the providers a view knows, by their ids. */
export const providerNames = (v: SharedView): Map<string, string> =>
  new Map(
    v.breakdowns
      .filter((b) => b.by === "route")
      .flatMap((b) => b.rows)
      .flatMap((r) => {
        const id = providerOf(r);
        return id && r.name ? [[id, r.name] as const] : [];
      }),
  );

/** Where the usage went, in the order somebody who pays for it asks. */
export function breakdownsOf(v: SharedView): SharedBreakdown[] {
  const all = v.breakdowns.map((b) => (b.by === "route" ? providers(b) : b));
  return Object.keys(BREAKDOWNS)
    .flatMap((by) => all.filter((b) => b.by === by))
    .filter((b) => b.rows.length > 0);
}

export const longDay = dayFormat({ weekday: "long", day: "numeric", month: "long" });
const dayMonth = dayFormat({ day: "numeric", month: "long" });
const dayMonthYear = dayFormat({ day: "numeric", month: "long", year: "numeric" });

/** The period as one says it: a year said once stands at its end, in Chinese at its start. */
export function periodWords(v: Pick<SharedView, "from" | "to">): string {
  if (v.from === v.to) return dayMonthYear(v.from);
  const once = v.from.slice(0, 4) === v.to.slice(0, 4);
  const yearFirst = locale() === "zh-CN";
  return t("kaeso.share.period", "{from} to {to}", {
    from: once && !yearFirst ? dayMonth(v.from) : dayMonthYear(v.from),
    to: once && yearFirst ? dayMonth(v.to) : dayMonthYear(v.to),
  });
}

/** The figures that lead the page: what it cost when the link says so, and how much it was used. */
export const leading = (v: SharedView): [MetricId, MetricId] => (v.costs ? ["cost", "requests"] : ["requests", "tokens"]);

/** The figures one can have drawn; tool calls only where the link charts them, for most pages have none. */
export const metricsOf = (v: SharedView): MetricId[] => [
  ...(v.costs ? (["cost"] as const) : []),
  "requests",
  "tokens",
  "errors",
  "cache",
  ...(v.metric === "tools" ? (["tools"] as const) : []),
];

/** The period against the one before, day for day; today, which still runs, and its counterpart stay out of a live one. */
export function changeOf(v: SharedView, id: MetricId): number | undefined {
  const row = (list: SharedRow[], day: string) => {
    const found = list.find((r) => r.key === day);
    return { row: found && asUsage(found, v.currency) };
  };
  const days = daysBetween(v.from, v.to);
  return changeSoFar(
    id,
    days.map((d) => row(v.days, d)),
    days.map((d) => row(v.previous_days, shiftDay(d, -days.length))),
    v.live,
  );
}

/** A change in words, for whom an arrow beside a figure says nothing. */
export const changeWords = (id: MetricId, change: number, days: number): string =>
  t("kaeso.share.change", "{share} {more, select, yes {more} other {less}} than {days, plural, one {the day before} other {the # days before}}", {
    share: formatPercent(Math.abs(change), Math.abs(change) < 0.1 && id !== "errors" ? 1 : 0),
    more: change > 0 ? "yes" : "no",
    days,
  });

/** One or two sentences on what stands out, for a reader who doesn't study charts; nothing where nothing does. */
export function standsOut(v: SharedView, money: Money): string[] {
  const requests = v.days.reduce((a, r) => a + r.requests, 0);
  if (!requests) return [];
  const said: string[] = [];
  const id: MetricId = v.costs ? "cost" : "requests";
  const value = (r: SharedRow) => METRICS[id].of(asUsage(r, v.currency));
  const peak = [...v.days].sort((a, b) => value(b) - value(a))[0];
  // A day a little over the others isn't worth a sentence.
  const usual = v.days.reduce((a, r) => a + value(r), 0) / daysBetween(v.from, v.to).length;
  if (peak?.key && v.days.length > 2 && value(peak) > usual * 1.2)
    said.push(
      v.costs
        ? t("kaeso.share.dearestDay", "The most was spent on {day}: {amount}.", { day: longDay(peak.key), amount: METRICS.cost.formatRank(value(peak), money) })
        : t("kaeso.share.busiestDay", "The busiest day was {day}, with {count} requests.", { day: longDay(peak.key), count: formatNumber(peak.requests) }),
    );
  const lead = breakdownsOf(v).find((b) => (b.by === "project" || b.by === "model") && b.rows.length > 1);
  const top = lead && [...lead.rows].sort((a, b) => value(b) - value(a))[0];
  const total = metricTotal(
    id,
    v.days.map((r) => asUsage(r, v.currency)),
  );
  if (lead && top && total > 0)
    said.push(
      t("kaeso.share.mostlyCost", "{name} accounts for {share} of {what, select, cost {the cost} other {all requests}}.", {
        name: rowLabel(lead.by, top),
        share: formatShare(value(top) / total),
        what: id,
      }),
    );
  return said;
}

/** What a figure counts, for somebody who has never heard of tokens. */
export const METRIC_WORDS: Record<MetricId, () => string> = {
  requests: () => t("kaeso.share.aboutRequests", "A request is one question an app or a person sends to a model."),
  tokens: () => t("kaeso.share.aboutTokens", "Models read and write text in tokens, pieces of about four letters."),
  cost: () => t("kaeso.share.aboutCost", "What the models' providers charge for these requests."),
  errors: () => t("kaeso.share.aboutErrors", "The share of requests that failed."),
  cache: () => t("kaeso.share.aboutCache", "The share of the text sent that models had read before, which costs less."),
  tools: () => t("kaeso.share.aboutTools", "How often a model used a tool, such as a search."),
};

const usageCells = (v: SharedView, r: SharedRow) => [
  r.requests,
  r.errors,
  r.input_tokens,
  r.output_tokens,
  r.cache_read_tokens,
  r.cache_write_tokens,
  r.tool_calls,
  ...(v.costs ? [r.converted_cost ?? ""] : []),
];

const limitCells = (l: SharedLimit) => [l.level, l.name ?? l.number ?? "", l.kind, l.period, l.used ?? "", l.amount, l.currency ?? "", l.resets_at ?? ""];

/** Everything the page shows as rows for a spreadsheet: each day, then each row of every breakdown, routes as they are. */
export function csvOf(v: SharedView): string {
  return csvText(sheetOf(v));
}

function sheetOf(v: SharedView): (string | number)[][] {
  if (v.kind === "budget") return [["level", "name", "kind", "period", "used", "amount", "currency", "resets_at"], ...v.limits.map(limitCells)];
  return [
    [
      "group",
      "name",
      "requests",
      "failed_requests",
      "input_tokens",
      "output_tokens",
      "cache_read_tokens",
      "cache_write_tokens",
      "tool_calls",
      ...(v.costs ? [`cost_${v.currency.toLowerCase()}`] : []),
    ],
    ...v.days.map((r) => ["day", r.key ?? "", ...usageCells(v, r)]),
    ...v.breakdowns.flatMap((b) => b.rows.map((r) => [b.by, b.by === "route" ? (r.key ?? "") : rowLabel(b.by, r), ...usageCells(v, r)])),
  ];
}

/** A name for the file from the title, in letters every system takes. */
export function csvName(v: SharedView): string {
  const title = v.title
    .toLocaleLowerCase(locale())
    .replace(/[^\p{L}\p{N}]+/gu, "-")
    .replace(/^-|-$/g, "");
  return `${title || "usage"}-${v.from}-${v.to}.csv`;
}
