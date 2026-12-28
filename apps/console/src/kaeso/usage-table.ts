import type { SortingState } from "@logicplanes/kaeso-ui";
import { formatLocale } from "@logicplanes/kaeso-ui/format";
import type { UsageRow } from "~/api/generated/types";
import { USD, type Money } from "~/format/currency";
import { t } from "~/i18n";
import { costUnknown } from "./media-usage";
import { cacheHit } from "./overview/metrics";
import { totalTokens } from "./tokens";
import { TWO_LINES } from "./two-lines";

/** The share of a row's requests that failed; null without requests. */
export const failureRate = (r: UsageRow): number | null => (r.requests ? r.errors / r.requests : null);

export const tokensEach = (r: UsageRow): number | null => (r.requests ? totalTokens(r) / r.requests : null);

/** What a request with a known price cost, in the organization's currency. */
export const costEach = (r: UsageRow): number | null =>
  r.converted_cost && !costUnknown(r) && r.requests > r.unpriced ? Number(r.converted_cost) / (r.requests - r.unpriced) : null;

/** The share of the input read from the cache; null without input, and for a route that never caches. */
export const inputCached = (r: UsageRow): number | null => (r.cache_hit_rate === undefined ? cacheHit([r]) : r.cache_hit_rate);

// The number each sortable usage column orders by; null for what isn't known, which sorts last.
const SORT_VALUE: Record<string, (r: UsageRow) => number | null> = {
  requests: (r) => r.requests,
  errors: (r) => r.errors,
  tokens: (r) => totalTokens(r),
  share: (r) => r.requests,
  rate: failureRate,
  per: tokensEach,
  unit: costEach,
  cache: inputCached,
  // Cost is a decimal string; one the gateway can't price has none.
  cost: (r) => (r.converted_cost ? Number(r.converted_cost) : null),
};

/** Whether a usage table's column sorts: the numeric ones, the change and the name. */
export const sortsUsage = (id: string): boolean => id in SORT_VALUE || id === "change" || id === "name";

/** On a phone a name takes a second line before it is cut. */
export const nameLines = (phone: boolean) => (phone ? { className: TWO_LINES } : { truncate: true });

/** A phone's usage table has room for the name, one count and the cost: the count is the one the page is ranked by. */
export function usagePriority(column: "requests" | "errors" | "tokens", metric: string, phone: boolean): number {
  const counted = phone && (metric === "errors" || metric === "tokens") ? metric : "requests";
  return column === counted ? 1 : 2;
}

/** The rows in the table's order: as given, or by the sorted column with unknown values last. `own` reads what a row alone doesn't say. */
export function sortUsage(
  rows: UsageRow[],
  sorting: SortingState,
  own: { change?: (r: UsageRow) => number | null; name?: (r: UsageRow) => string } = {},
): UsageRow[] {
  const by = sorting[0];
  const { name } = own;
  if (by?.id === "name" && name) return [...rows].sort((a, b) => name(a).localeCompare(name(b), formatLocale()) * (by.desc ? -1 : 1));
  const value = by?.id === "change" ? own.change : by ? SORT_VALUE[by.id] : undefined;
  if (!by || !value) return rows;
  return [...rows].sort((a, b) => {
    const x = value(a);
    const y = value(b);
    if (x === y) return 0;
    if (x === null) return 1;
    if (y === null) return -1;
    return by.desc ? y - x : x - y;
  });
}

export interface CsvColumn {
  header: string;
  value: (r: UsageRow) => string | number | null | undefined;
}

/** The cost in the organization's currency, named by its code, and in US dollars beside it for accounting. */
export function costColumns(money: Money): CsvColumn[] {
  const named = (currency: string) => t("kaeso.usage.costIn", "Cost ({currency})", { currency });
  return [
    { header: named(money.code), value: (r) => r.converted_cost },
    ...(money.code === USD ? [] : [{ header: named(USD), value: (r: UsageRow) => r.cost }]),
  ];
}

// A spreadsheet runs a cell that starts like a formula, so a name such as `=SUM(…)` is kept as text.
const cell = (v: string | number | null | undefined): string => {
  if (v === null || v === undefined) return "";
  if (typeof v === "number") return String(v);
  const text = /^[=+\-@\t\r]/.test(v) ? `'${v}` : v;
  return /[",\n\r]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
};

export const csvText = (rows: readonly (readonly (string | number | null | undefined)[])[]): string =>
  `${rows.map((r) => r.map(cell).join(",")).join("\r\n")}\r\n`;

/** The rows as CSV, one line per row in the given order, with a header line. */
export function usageCsv(columns: readonly CsvColumn[], rows: readonly UsageRow[]): string {
  return csvText([columns.map((c) => c.header), ...rows.map((r) => columns.map((c) => c.value(r)))]);
}

/** Saves the CSV through the browser; nothing is sent anywhere. */
export function saveCsv(name: string, text: string): void {
  const href = URL.createObjectURL(new Blob([text], { type: "text/csv;charset=utf-8" }));
  const a = document.createElement("a");
  a.href = href;
  a.download = name;
  a.click();
  URL.revokeObjectURL(href);
}
