import { useState, type ReactNode } from "react";
import { useNavigate } from "@tanstack/react-router";
import { Button, DataTable, Delta, Empty, Skeleton, Text, Tooltip, col, icons, wholeShares, type SortingState } from "@logicplanes/kaeso-ui";
import { formatNumber, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { UsageRow } from "~/api/generated/types";
import type { Money } from "~/format/currency";
import { columnWidth } from "~/format/text-width";
import { t } from "~/i18n";
import { usePhone } from "~/shell/use-phone";
import { costWidth, hasMedia, mediaSummary, PHONE_NAME_MIN_WIDTH, UsageCost, widest } from "./media-usage";
import { formatRate, formatShare, type MetricId } from "./overview/metrics";
import type { RowChanges } from "./overview/row-changes";
import { totalTokens } from "./tokens";
import {
  costColumns,
  costEach,
  failureRate,
  inputCached,
  saveCsv,
  sortUsage,
  sortsUsage,
  tokensEach,
  usageCsv,
  usagePriority,
  type CsvColumn,
} from "./usage-table";

const VALUE_MAX = 168;
// One failure in twenty is worth a look.
const NOTABLE = 0.05;
const fit = (header: string, values: string[], min: number) => columnWidth(header, values, { min, max: VALUE_MAX });
// What is worked out here, without the digits only a computer means.
const plain = (v: number | null) => (v === null ? null : Number(v.toPrecision(6)));
const Dash = () => <Text tone="secondary">—</Text>;

export interface UsageTableProps {
  "aria-label": string;
  /** What the first column names, such as "Models". */
  heading: string;
  /** The rows, in the order they stand in until a header sorts them. */
  rows: UsageRow[];
  name: (r: UsageRow) => ReactNode;
  nameText: (r: UsageRow) => string;
  /** Names every row for the CSV, also those the page never drew. */
  loadNames: (rows: UsageRow[]) => Promise<(r: UsageRow) => string>;
  /** How the rows changed against the days before; leave it out where that isn't asked for. */
  changes?: RowChanges | undefined;
  /** Whether a row's share of all requests says something, as it doesn't of a day. */
  shares?: boolean | undefined;
  /** Rows in an order of their own, such as days: choosing a figure orders them by it, as it does the rows of any other table. */
  follows?: boolean | undefined;
  /** Whether the rows are read for their cache hit, as routes are: it stays when others give way, on a phone in place of the cost. */
  cached?: boolean | undefined;
  /** Rows whose name takes two lines. */
  tall?: boolean | undefined;
  showCost: boolean;
  money: Money;
  /** The figure the page is about: a phone's table has room for it beside the cost, and elsewhere its column stays longest. */
  metric: MetricId;
  href?: ((r: UsageRow) => string | undefined) | undefined;
  /** The CSV's file name. */
  file: string;
  /** What the CSV had after the tokens before it had every column, so a sheet that reads by position goes on working. */
  cacheFirst?: boolean | undefined;
  loading: boolean;
  failed: boolean;
  onRetry: () => void;
}

/**
 * Usage by any grouping, the same columns wherever it stands. Short of room a column gives way as a whole rather than being
 * squeezed, the least asked for first; the CSV over the table has every row and every column.
 */
export function UsageTable({
  heading,
  rows,
  name,
  nameText,
  loadNames,
  changes,
  shares = true,
  follows,
  cached,
  tall,
  showCost,
  money,
  metric,
  href,
  file,
  ...p
}: UsageTableProps) {
  const navigate = useNavigate();
  const phone = usePhone();
  const [sorting, setSorting] = useState<SortingState>([]);
  // A phone's table swaps its count for the page's figure: it can't stay sorted by a column that left.
  const [last, setLast] = useState(metric);
  if (last !== metric) {
    setLast(metric);
    if (follows) setSorting([{ id: metric, desc: true }]);
    else if (phone) setSorting([]);
  }
  const share = new Map(wholeShares(rows.map((r) => r.requests)).map((s, i) => [rows[i]?.key, s]));
  const changed = (r: UsageRow) => changes?.of("requests", r);
  const shown = sortUsage(rows, sorting, {
    change: (r) => {
      const c = changed(r);
      return typeof c === "object" ? c.value : null;
    },
    name: nameText,
  });
  const heads = {
    requests: t("common.requests", "Requests"),
    change: t("kaeso.analytics.change", "Change"),
    share: t("kaeso.analytics.share", "Share"),
    errors: t("kaeso.usage.failed", "Failed"),
    rate: t("kaeso.overview.errorRate", "Error rate"),
    tokens: t("common.tokens", "Tokens"),
    per: t("kaeso.analytics.avgTokens", "Avg tokens"),
    cache: t("kaeso.overview.cacheHit", "Cache hit"),
    cost: t("common.cost", "Cost"),
    unit: t("kaeso.analytics.avgCost", "Avg cost"),
    media: t("kaeso.usage.media.header", "Media"),
  };
  const end = { align: "end" as const };
  const first = (column: "requests" | "errors" | "tokens", otherwise: number) =>
    phone ? usagePriority(column, metric, true) : column === "requests" ? 1 : column === metric ? 2 : otherwise;
  const columns = [
    col.custom(
      { id: "name", header: heading, size: phone ? 200 : 240, minWidth: phone ? PHONE_NAME_MIN_WIDTH : 160, priority: 1, grow: true },
      // Alone: the table hands an index on, which a page's own function may take for something else.
      (r: UsageRow) => nameText(r),
      (_v, r) => name(r),
    ),
    col.custom(
      {
        id: "requests",
        header: heads.requests,
        size: fit(heads.requests, [widest.count(), ...rows.map((r) => formatNumber(r.requests))], phone ? 88 : 104),
        priority: first("requests", 1),
      },
      (r: UsageRow) => r.requests,
      (v: number) => formatNumber(v),
      end,
    ),
    ...(changes
      ? [
          col.custom(
            { id: "change", header: heads.change, size: fit(heads.change, [], 104), priority: 3 },
            (r: UsageRow) => r.key,
            (_v, r) => {
              const c = changed(r);
              return typeof c === "object" ? (
                <Delta {...c} />
              ) : (
                <Text variant="small" tone={c ? "secondary" : "tertiary"}>
                  {c ?? "—"}
                </Text>
              );
            },
            end,
          ),
        ]
      : []),
    ...(shares
      ? [
          col.custom(
            { id: "share", header: heads.share, size: fit(heads.share, [], 80), priority: 5 },
            (r: UsageRow) => r.requests,
            (_v, r) => share.get(r.key),
            end,
          ),
        ]
      : []),
    col.custom(
      {
        id: "errors",
        header: heads.errors,
        size: fit(heads.errors, [widest.count(), ...rows.map((r) => formatNumber(r.errors))], 88),
        priority: first("errors", 7),
        tone: (r: UsageRow) => ((failureRate(r) ?? 0) >= NOTABLE ? "danger" : undefined),
      },
      (r: UsageRow) => r.errors,
      (v: number) => <Text tone={v ? "inherit" : "secondary"}>{formatNumber(v)}</Text>,
      end,
    ),
    col.custom(
      {
        id: "rate",
        header: heads.rate,
        size: fit(heads.rate, [], 104),
        priority: metric === "errors" ? 2 : 3,
        tone: (r: UsageRow) => ((failureRate(r) ?? 0) >= NOTABLE ? "danger" : undefined),
      },
      failureRate,
      (v: number | null) => (v === null ? <Dash /> : formatRate(v)),
      end,
    ),
    col.custom(
      {
        id: "tokens",
        header: heads.tokens,
        size: fit(heads.tokens, [widest.tokens(), ...rows.map((r) => formatTokens(totalTokens(r)))], phone ? 88 : 96),
        priority: first("tokens", 4),
      },
      (r: UsageRow) => totalTokens(r),
      (v: number) => formatTokens(v),
      end,
    ),
    col.custom(
      { id: "per", header: heads.per, size: fit(heads.per, [widest.tokens()], 112), priority: 8 },
      tokensEach,
      (v: number | null) => (v === null ? <Dash /> : formatTokens(Math.round(v))),
      end,
    ),
    col.custom(
      { id: "cache", header: heads.cache, size: fit(heads.cache, [widest.percent()], phone ? 88 : 96), priority: cached ? 1 : 6 },
      inputCached,
      (v: number | null) => (v === null ? <Dash /> : formatShare(v)),
      end,
    ),
    ...(showCost
      ? [
          col.custom(
            {
              id: "cost",
              header: heads.cost,
              size: fit(heads.cost, [widest.money(money), ...rows.map((r) => money.period(r.converted_cost))], costWidth(phone ? 96 : 120, phone)),
              priority: phone && cached ? 2 : 1,
            },
            (r: UsageRow) => r.converted_cost ?? "",
            (_v: string, r: UsageRow) => <UsageCost row={r} money={money} />,
            end,
          ),
          col.custom(
            { id: "unit", header: heads.unit, size: fit(heads.unit, [], 112), priority: 9 },
            costEach,
            (v: number | null) => (v === null ? <Text tone="secondary">{t("kaeso.usage.costUnknown", "Unknown")}</Text> : money.tile(v.toFixed(8))),
            end,
          ),
        ]
      : []),
    // There from the first frame, a dash for rows without any, rather than arriving with the first row that has some.
    col.custom(
      { id: "media", header: heads.media, size: 200, priority: 10 },
      (r: UsageRow) => mediaSummary(r.media),
      (v: string) => (v ? <Text truncate>{v}</Text> : <Dash />),
    ),
  ].map((c) => ({ ...c, enableSorting: sortsUsage(String(c.id)), enableResizing: false }));

  const requests = rows.reduce((a, r) => a + r.requests, 0) || 1;
  const download = async () => {
    const named = await loadNames(shown);
    const cache: CsvColumn = { header: heads.cache, value: inputCached };
    saveCsv(
      file,
      usageCsv(
        [
          { header: heading, value: named },
          { header: t("project.overview.id", "Id"), value: (r) => r.key },
          { header: heads.requests, value: (r) => r.requests },
          { header: heads.errors, value: (r) => r.errors },
          { header: heads.tokens, value: (r) => totalTokens(r) },
          ...(p.cacheFirst ? [cache] : []),
          ...(showCost ? costColumns(money) : []),
          ...(hasMedia(rows) ? [{ header: heads.media, value: (r: UsageRow) => mediaSummary(r.media) }] : []),
          ...(p.cacheFirst ? [] : [cache]),
          ...(changes
            ? [
                {
                  header: heads.change,
                  value: (r: UsageRow) => {
                    const c = changed(r);
                    return typeof c === "object" ? plain(c.value) : c;
                  },
                },
              ]
            : []),
          ...(shares ? [{ header: heads.share, value: (r: UsageRow) => plain(r.requests / requests) }] : []),
          { header: heads.rate, value: (r) => plain(failureRate(r)) },
          { header: heads.per, value: (r) => plain(tokensEach(r)) },
          ...(showCost ? [{ header: heads.unit, value: (r: UsageRow) => plain(costEach(r)) }] : []),
        ],
        shown,
      ),
    );
  };

  return (
    <section className="mt-48">
      {/* The count starts where the names do and the button's words end where the numbers do: a phone's table has no inset. */}
      <div className={`mb-8 flex items-center justify-between gap-12 ${phone ? "" : "pl-12"}`}>
        <Text as="p" variant="small" tone="secondary">
          {p.loading ? (
            <Skeleton shape="word" className="w-48" />
          ) : (
            t("kaeso.usage.rows", "{count, plural, one {# row} other {# rows}}", { count: rows.length })
          )}
        </Text>
        <span className={phone ? "-mx-12" : undefined}>
          <Tooltip content={t("kaeso.usage.csvAll", "Every row with every column, also those without room here")}>
            <Button size="sm" variant="ghost" leadingIcon={icons.download} disabled={p.loading || rows.length === 0} onClick={() => void download()}>
              {t("project.overview.downloadCsv", "Download CSV")}
            </Button>
          </Tooltip>
        </span>
      </div>
      <DataTable
        aria-label={p["aria-label"]}
        data={p.loading ? [] : shown}
        columns={columns}
        getRowId={(r) => r.key}
        density={tall || phone ? "comfortable" : "default"}
        sorting={sorting}
        onSortingChange={setSorting}
        manualSorting
        {...(href
          ? {
              onRowClick: (r: UsageRow) => {
                const to = href(r);
                if (to) void navigate({ href: to });
              },
            }
          : {})}
        loading={p.loading}
        error={p.failed}
        onRetry={p.onRetry}
        empty={<Empty size="compact" title={t("project.overview.noRequests", "No requests in this period")} />}
      />
    </section>
  );
}
