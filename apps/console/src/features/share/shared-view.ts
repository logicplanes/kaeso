import type { SharedBreakdown, SharedLimit, SharedPart, SharedRow, SharedView, UsageSplitPart, UsageSplitSum } from "~/api/generated/types";
import { sumAmounts } from "~/format/currency";
import { clientLabel } from "~/format/clients";
import { dayFormat, dayLabel, fullDayLabel } from "~/format/period";
import { locale, t } from "~/i18n";
import { csvText } from "~/kaeso/csv";

/** What a link leaves out. */
export interface Hidden {
  costs: boolean;
  members: boolean;
  keys: boolean;
  projects: boolean;
  organization: boolean;
  /** The parts of the page it leaves out, as the breakdowns name them. */
  parts: readonly string[];
}

const freeSum = (s: UsageSplitSum | null | undefined): UsageSplitSum | null => (s ? { ...s, cost: null } : null);
const uncosted = (p: UsageSplitPart) => ({
  sum: { ...p.sum, cost: null },
  compared: freeSum(p.compared),
  before: freeSum(p.before),
  change: freeSum(p.change),
  steps: { ...p.steps, cost: null },
  steps_before: p.steps_before ? { ...p.steps_before, cost: null } : null,
});

/** A preview's answer, which holds everything its maker sees, as the link shows it: the page and its miniature are drawn from the same thing. */
export function asShown(v: SharedView, hidden: Hidden, over: Partial<Pick<SharedView, "title" | "live" | "metric">> = {}): SharedView {
  const names: Record<string, boolean> = { project: hidden.projects, key: hidden.keys, member: hidden.members };
  const row = (r: SharedRow): SharedRow => (hidden.costs ? { ...r, cost: null, converted_cost: null } : r);
  const left = (by: string) => hidden.parts.includes(by === "route" ? "provider" : by);
  const pairs = !left("project") && !left("model");
  const bare = <P extends SharedPart>(p: P): P => (hidden.costs ? { ...p, ...uncosted(p) } : p);
  const part = <P extends SharedPart>(by: string, p: P): P => ({ ...bare(p), ...(names[by] ? { name: null, swatch: null } : {}) });
  const other = (p: UsageSplitPart | null | undefined): UsageSplitPart | null => (!p ? null : hidden.costs ? { ...p, ...uncosted(p) } : p);
  return {
    ...v,
    ...over,
    organization: hidden.organization ? "" : v.organization,
    organization_picture: v.organization_picture && !hidden.organization,
    project: hidden.projects ? null : (v.project ?? null),
    member: hidden.members ? null : (v.member ?? null),
    costs: v.costs && !hidden.costs,
    unpriced: hidden.costs ? null : (v.unpriced ?? null),
    days: v.days.map(row),
    previous_days: v.previous_days.map(row),
    splits: v.splits
      .filter((s) => !left(s.by))
      .map((s) => ({
        ...s,
        total: hidden.costs ? { ...s.total, ...uncosted(s.total) } : s.total,
        other: other(s.other),
        groups: s.groups.map((g) => ({
          ...part(s.by, g),
          groups: pairs && g.groups ? g.groups.map((p) => part(s.by === "project" ? "model" : "project", p)) : null,
          other: pairs ? other(g.other) : null,
          groups_total: pairs ? (g.groups_total ?? null) : null,
        })),
      })),
    breakdowns: v.breakdowns
      .filter((b) => !left(b.by))
      .map((b) => ({
        ...b,
        rows: b.rows.map((r) => ({ ...row(r), ...(names[b.by] ? { name: null } : {}) })),
      })),
    limits: v.limits
      .filter((l) => !hidden.costs || l.kind !== "spend_budget")
      .map((l) => ((l.level === "key" ? hidden.keys : hidden.members) ? { ...l, name: null } : l)),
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

/** When the numbers were counted; a gateway from before says only when the link was made. */
export const countedAt = (v: Pick<SharedView, "as_of" | "created_at">): string => v.as_of ?? v.created_at;

/** The same where there is little room: "29 Nov – 28 Dec 2026". */
export function periodShort(v: Pick<SharedView, "from" | "to">): string {
  if (v.from === v.to) return fullDayLabel(v.from);
  const once = v.from.slice(0, 4) === v.to.slice(0, 4);
  const yearFirst = locale() === "zh-CN";
  return `${(once && !yearFirst ? dayLabel : fullDayLabel)(v.from)} \u2013 ${(once && yearFirst ? dayLabel : fullDayLabel)(v.to)}`;
}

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
