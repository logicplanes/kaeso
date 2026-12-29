import type { PriceSet, PriceVersionView, ProjectPriceView } from "~/api/generated/types";
import { t } from "~/i18n";

/** The token prices a price list's file holds, per million tokens, in the column order it writes. */
export const CSV_PRICES = [
  "input_price",
  "output_price",
  "cache_read_price",
  "cache_write_price",
  "cache_write_1h_price",
  "reasoning_price",
  "input_image_price",
  "output_image_price",
  "cache_read_image_price",
  "input_audio_price",
  "output_audio_price",
  "cache_read_audio_price",
] as const;

export const CSV_COLUMNS = ["provider", "model_id", "starts_at", "percent", "currency", ...CSV_PRICES, "note"] as const;

type Column = (typeof CSV_COLUMNS)[number];

const DECIMAL = /^\d+(\.\d+)?$/;
const MAX_ROWS = 500;

// A cell a spreadsheet would run as a formula is written with an apostrophe in front.
function cell(v: string): string {
  const safe = /^[=+\-@\t\r]/.test(v) ? `'${v}` : v;
  return /[",\n\r]/.test(safe) ? `"${safe.replace(/"/g, '""')}"` : safe;
}

function versionRow(provider: string, model: string | null | undefined, v: PriceVersionView): string {
  const values: Record<Column, string> = {
    provider,
    model_id: model ?? "",
    starts_at: v.starts_at,
    percent: v.percent ?? "",
    currency: v.prices?.currency ?? "",
    note: v.note,
    ...(Object.fromEntries(CSV_PRICES.map((k) => [k, (v.prices?.[k] as string | null | undefined) ?? ""])) as Record<(typeof CSV_PRICES)[number], string>),
  };
  return CSV_COLUMNS.map((c) => cell(values[c])).join(",");
}

// A version of long-prompt or unit prices alone would be a line that sets nothing, which the gateway refuses.
const inTheFile = (v: PriceVersionView) => !!v.percent || CSV_PRICES.some((k) => v.prices?.[k]);

/** The project's prices in force and scheduled, one version a line, as the import reads them back. */
export function pricesCsv(rows: readonly ProjectPriceView[]): string {
  const lines = [CSV_COLUMNS.join(",")];
  for (const row of rows) {
    for (const v of [...(row.current ? [row.current] : []), ...row.scheduled]) {
      if (!v.removed && inTheFile(v)) lines.push(versionRow(row.provider, row.model_id, v));
    }
  }
  return `${lines.join("\n")}\n`;
}

/** Splits CSV text into rows of cells, each with the line it starts on: quoted cells may hold commas, quotes and line breaks. */
export function csvLines(text: string): { line: number; cells: string[] }[] {
  const rows: { line: number; cells: string[] }[] = [];
  let row: string[] = [];
  let value = "";
  let quoted = false;
  let line = 1;
  let start = 1;
  const end = () => {
    row.push(value);
    if (row.some((v) => v.trim() !== "")) rows.push({ line: start, cells: row });
    row = [];
    value = "";
  };
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === "\n" || (c === "\r" && text[i + 1] !== "\n")) line++;
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') {
        value += '"';
        i++;
      } else if (c === '"') quoted = false;
      else value += c;
    } else if (c === '"' && value === "") quoted = true;
    else if (c === ",") {
      row.push(value);
      value = "";
    } else if (c === "\n" || c === "\r") {
      if (c === "\r" && text[i + 1] === "\n") {
        i++;
        line++;
      }
      end();
      start = line;
    } else value += c;
  }
  if (value !== "" || row.length) end();
  return rows;
}

/** Splits CSV text into rows of cells, leaving out empty lines. */
export function csvRows(text: string): string[][] {
  return csvLines(text).map((r) => r.cells);
}

export type ParsedPrices = {
  sets: PriceSet[];
  /** The file's line of each of `sets`, for the gateway's errors. */
  lines: number[];
  /** Lines that repeat a version in force or scheduled, which the import leaves as they are. */
  unchanged: number;
  problem: { line: number; message: string } | null;
};

const same = (a: string | null | undefined, b: string | null | undefined) => (a ?? "") === (b ?? "") || (!!a && !!b && Number(a) === Number(b));

// Whether a line sets what a version in force or scheduled already holds, from the same start.
function holds(v: PriceVersionView, set: PriceSet, startsAt: Date | null): boolean {
  if (v.removed || !startsAt || Date.parse(v.starts_at) !== startsAt.getTime()) return false;
  const p = (v.prices ?? {}) as Record<string, unknown>;
  const q = (set.prices ?? {}) as Record<string, unknown>;
  return (
    same(v.percent, set.percent as string | undefined) &&
    (v.note ?? "") === (set.note ?? "") &&
    CSV_PRICES.every((k) => same(p[k] as string | undefined, q[k] as string | undefined)) &&
    (!set.prices || (p.currency ?? "USD") === (q.currency ?? "USD"))
  );
}

// Long-prompt and unit prices aren't in the file; a new version of a price keeps those of the one in force, unless the line's own
// prices are in another currency.
function keptPrices(v: PriceVersionView | null | undefined, currency: string | undefined): Record<string, unknown> {
  const p = (v?.prices ?? {}) as Record<string, unknown>;
  const own = (p.currency as string | null | undefined) ?? "USD";
  if (currency && currency !== own) return {};
  const kept = ["price_tiers", "unit_prices"].filter((k) => Array.isArray(p[k]) && (p[k] as unknown[]).length).map((k) => [k, p[k]]);
  return kept.length ? { ...Object.fromEntries(kept), currency: own } : {};
}

/** The prices of a file the export wrote, or one in its columns: a line a model or provider, its prices from its start. */
export function parsePricesCsv(text: string, now: Date, known: readonly ProjectPriceView[] = []): ParsedPrices {
  const rows = csvLines(text.replace(/^\uFEFF/, ""));
  const head = rows[0]?.cells;
  const body = rows.slice(1);
  const fail = (line: number, message: string): ParsedPrices => ({ sets: [], lines: [], unchanged: 0, problem: { line, message } });
  if (!head) return fail(1, t("models.prices.csv.empty", "The file has no lines."));
  const names = head.map((h) => h.trim().toLowerCase());
  const at = (name: Column) => names.indexOf(name);
  if (at("provider") < 0)
    return fail(1, t("models.prices.csv.noProvider", "The first line names the columns, with at least `provider` and a price or `percent`."));
  const unknown = names.find((n) => n && !(CSV_COLUMNS as readonly string[]).includes(n));
  if (unknown) return fail(1, t("models.prices.csv.unknownColumn", "The column `{name}` isn't one Kaeso reads.", { name: unknown }));
  if (!body.length) return fail(2, t("models.prices.csv.noRows", "The file names its columns but holds no prices."));
  if (body.length > MAX_ROWS) return fail(body[MAX_ROWS]?.line ?? MAX_ROWS + 2, t("models.prices.csv.tooMany", "A file holds up to 500 prices; split it."));
  const sets: PriceSet[] = [];
  const lines: number[] = [];
  let unchanged = 0;
  for (const { line, cells: row } of body) {
    const get = (name: Column) => {
      const v = (row[at(name)] ?? "").trim();
      return at(name) < 0 ? "" : v.startsWith("'") ? v.slice(1) : v;
    };
    const provider = get("provider");
    if (!provider) return fail(line, t("models.prices.csv.missingProvider", "This line names no provider."));
    const prices: Record<string, string> = {};
    for (const k of CSV_PRICES) {
      const v = get(k);
      if (!v) continue;
      if (!DECIMAL.test(v))
        return fail(line, t("models.prices.csv.notDecimal", "`{name}` is {value}; prices are decimal amounts, like 3.00.", { name: k, value: v }));
      prices[k] = v;
    }
    const percent = get("percent");
    if (percent && !DECIMAL.test(percent))
      return fail(line, t("models.prices.csv.notPercent", "`percent` is {value}; write a number such as 80.", { value: percent }));
    const currency = get("currency").toUpperCase();
    if (currency && Object.keys(prices).length) prices.currency = currency;
    const starts = get("starts_at");
    // A time without an offset is UTC, as the export writes it.
    const startsAt = starts ? new Date(/^\d{4}-\d{2}-\d{2}T[\d:.]+$/.test(starts) ? `${starts}Z` : starts) : null;
    if (startsAt && Number.isNaN(startsAt.getTime()))
      return fail(line, t("models.prices.csv.notTime", "`starts_at` is {value}; write a time such as 2027-01-01T00:00:00Z.", { value: starts }));
    const set: PriceSet = {
      provider,
      ...(get("model_id") ? { model_id: get("model_id") } : {}),
      ...(Object.keys(prices).length ? { prices } : {}),
      ...(percent ? { percent } : {}),
      ...(startsAt && startsAt > now ? { starts_at: startsAt.toISOString() } : {}),
      ...(get("note") ? { note: get("note") } : {}),
    };
    const entry = known.find((r) => r.provider === provider && (r.model_id ?? "") === get("model_id"));
    if (entry && [entry.current, ...entry.scheduled].some((v) => v && holds(v, set, startsAt))) {
      unchanged++;
      continue;
    }
    if (set.model_id) {
      const kept = keptPrices(entry?.current, Object.keys(prices).length ? (prices.currency ?? "USD") : currency);
      if (Object.keys(kept).length) set.prices = { ...prices, ...kept } as NonNullable<PriceSet["prices"]>;
    }
    sets.push(set);
    lines.push(line);
  }
  return { sets, lines, unchanged, problem: null };
}
