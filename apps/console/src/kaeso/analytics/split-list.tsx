import { useState, type ReactNode } from "react";
import { DataTable, List, Text, Tooltip, col, type SortingState } from "@logicplanes/kaeso-ui";
import { formatLocale, formatNumber, formatPercent, formatTokens } from "@logicplanes/kaeso-ui/format";
import { LOG_REACH, type SplitBy } from "~/api/queries/usage-split";
import { USD, type Money } from "~/format/currency";
import { figureWidth } from "~/format/text-width";
import { timeTaken } from "~/format/time-taken";
import { t } from "~/i18n";
import { formatRate, formatShare } from "~/kaeso/overview/metrics";
import { csvText } from "~/kaeso/csv";
import { costUnknown, mediaSummary } from "~/kaeso/media-usage";
import { usePhone } from "~/shell/use-phone";
import type { Named } from "./names";
import type { Measure } from "./measures";
import { against, amount, FACTS, keyOf, type Split, type SplitGroup } from "./split";
import { changeText, measureName, splitName, unitCost } from "./words";

type ColumnId = Measure | "share" | "change" | "unit" | "cache" | "rate" | "median" | "p95" | "media";

// What belongs to a measure stands straight after it, and is what a narrow window keeps.
const OWN: Record<Measure, ColumnId[]> = { cost: ["unit"], requests: ["median", "p95"], tokens: ["cache"], errors: ["rate"] };
const ALL: ColumnId[] = ["cost", "requests", "tokens", "errors", "rate", "unit", "cache", "median", "p95", "media"];

function columnsOf(measure: Measure, by: SplitBy, showCost: boolean, timed: boolean, media: boolean): ColumnId[] {
  if (by === "error_kind") return ["errors", "share", "change"];
  const own = OWN[measure];
  return [measure, "share" as const, "change" as const, ...own, ...ALL.filter((id) => id !== measure && !own.includes(id))].filter(
    (id) => (showCost || (id !== "cost" && id !== "unit")) && (timed || (id !== "median" && id !== "p95")) && (media || id !== "media"),
  );
}

/** A column's head, and in full where the head is short. */
function headOf(id: ColumnId): { head: string; full?: string } {
  switch (id) {
    case "share":
      return { head: t("kaeso.analytics.share", "Share") };
    case "change":
      return { head: t("kaeso.analytics.change", "Change") };
    case "unit":
      return { head: t("kaeso.analytics.unit", "Per request"), full: t("kaeso.analytics.unitFull", "Cost per request") };
    case "cache":
      return { head: t("kaeso.analytics.cache", "Cache"), full: t("kaeso.analytics.cacheFull", "Input tokens read from the cache") };
    case "rate":
      return { head: t("kaeso.overview.errorRate", "Error rate"), full: t("kaeso.analytics.rateFull", "Its failed requests among all of its own") };
    case "median":
      return { head: t("kaeso.analytics.median", "Median"), full: t("kaeso.analytics.medianFull", "Response time, median: half of the requests were faster") };
    case "p95":
      return {
        head: t("kaeso.analytics.p95", "95th percentile"),
        full: t("kaeso.analytics.p95Full", "Response time, 95th percentile: 95 of 100 requests were faster"),
      };
    case "media":
      return { head: t("kaeso.analytics.media", "Media"), full: t("kaeso.analytics.mediaFull", "Besides tokens: images, characters, audio and videos") };
    default:
      return { head: measureName(id) };
  }
}

const mediaOf = (g: SplitGroup) => mediaSummary(g.media ?? undefined);
const unknown = (g: SplitGroup) => costUnknown({ requests: g.sum.requests, cost: g.sum.cost ?? null, unpriced: g.unpriced ?? 0 });

interface Figures {
  value: (g: SplitGroup, id: ColumnId) => number | null;
  text: (g: SplitGroup, id: ColumnId) => string;
}

function figuresOf(whole: SplitGroup, measure: Measure, counted: Split["before_counted"], money: Money): Figures {
  const all = amount(whole.sum, measure);
  const value: Figures["value"] = (g, id) => {
    switch (id) {
      case "share":
        return all ? amount(g.sum, measure) / all : null;
      case "change": {
        const a = against(g, measure, counted);
        return a.kind === "changed" ? a.ratio : a.kind === "new" ? Infinity : a.kind === "gone" ? -1 : null;
      }
      case "median":
        return g.answer_time?.median_ms ?? null;
      case "p95":
        return g.answer_time?.p95_ms ?? null;
      case "cost":
        return unknown(g) ? null : amount(g.sum, id);
      case "unit":
        return FACTS.unit(g.sum, g.unpriced ?? 0);
      case "media":
        return mediaOf(g) ? 1 : null;
      case "cache":
      case "rate":
        return FACTS[id](g.sum);
      default:
        return amount(g.sum, id);
    }
  };
  const text: Figures["text"] = (g, id) => {
    if (id === "media") return mediaOf(g) || "–";
    if (id === "cost" && unknown(g)) return t("kaeso.usage.costUnknown", "Unknown");
    const v = value(g, id);
    if (v === null) return "–";
    if (id === "change") return v === Infinity ? t("kaeso.analytics.new", "new") : changeText(v);
    if (id === "share") return formatShare(v);
    if (id === "unit") return unitCost(money, v);
    if (id === "cache") return formatPercent(v, 0);
    if (id === "rate") return formatRate(v);
    if (id === "median" || id === "p95") return timeTaken(v);
    return id === "cost" ? money.period(v.toFixed(8)) : id === "tokens" ? formatTokens(v) : formatNumber(v);
  };
  return { value, text };
}

/** What a phone's second line says of the measure's own figures, each with its words. */
function ownWords(id: ColumnId, text: string): string {
  switch (id) {
    case "unit":
      return t("kaeso.analytics.says.each", "{amount} per request", { amount: text });
    case "cache":
      return t("kaeso.analytics.says.cached", "{percent} from the cache", { percent: text });
    case "rate":
      return t("kaeso.analytics.ofItsRequests", "{percent} of its requests", { percent: text });
    case "median":
      return t("kaeso.analytics.halfWithin", "Half within {time}", { time: text });
    case "p95":
      return t("kaeso.analytics.mostWithin", "95% within {time}", { time: text });
    default:
      return text;
  }
}

type NameOf = (by: SplitBy, id: string, given?: string | null) => Named;

export interface SplitListProps {
  groups: readonly SplitGroup[];
  /** What isn't among them, and how many those are where that is known. */
  other?: { group: SplitGroup; label: string } | undefined;
  /** What they are shares of. */
  whole: SplitGroup;
  by: SplitBy;
  nameOf: NameOf;
  measure: Measure;
  counted: Split["before_counted"];
  money: Money;
  showCost: boolean;
  /** Whether the response times stand among the figures, which only the request log knows. */
  timed: boolean;
  /** Whether the period lies within what the request log keeps. */
  reaches: boolean;
  onOpen?: ((key: string) => void) | undefined;
  /** Whether a press on one leads anywhere; what has no key never does. */
  opens?: ((key: string) => boolean) | undefined;
}

/** The board as figures: every one it has, exactly, those of the chosen measure first. */
export function SplitList({ groups, other, whole, by, nameOf, measure, counted, money, showCost, timed, reaches, onOpen, opens }: SplitListProps) {
  const phone = usePhone();
  // What the log has no name for has an empty key, the rest none at all.
  const rowId = (g: SplitGroup) => g.key ?? "other";
  const canOpen = (g: SplitGroup) => !!g.key && opens?.(g.key) !== false;
  const [sorting, setSorting] = useState<SortingState>([]);
  const live = [...groups, ...(other ? [other.group] : [])].filter((g) => amount(g.sum, by === "error_kind" ? "errors" : "requests") > 0);
  const { value, text } = figuresOf(whole, measure, counted, money);
  const ids = columnsOf(
    measure,
    by,
    showCost,
    timed,
    live.some((g) => mediaOf(g)),
  );
  const name = (g: SplitGroup) => (g === other?.group ? { label: other.label, mark: undefined } : nameOf(by, keyOf(g), g.name));
  const by_ = sorting[0] ?? { id: measure, desc: true };
  const rows = [...live].sort((a, b) => {
    // The rest stands last, however the others are sorted.
    const last = Number(a === other?.group) - Number(b === other?.group);
    if (last) return last;
    const way = by_.desc ? -1 : 1;
    if (by_.id === "name") return way * name(a).label.localeCompare(name(b).label, formatLocale());
    const [x, y] = [value(a, by_.id as ColumnId), value(b, by_.id as ColumnId)];
    // What isn't known stands last, whichever way the rest goes.
    return x === null || y === null ? Number(x === null) - Number(y === null) : x === y ? 0 : way * (x < y ? -1 : 1);
  });
  const labelled = (g: SplitGroup): ReactNode => (
    <span className="flex min-w-0 items-center gap-8">
      {name(g).mark}
      <Text truncate weight="medium">
        {name(g).label}
      </Text>
    </span>
  );
  const note = !reaches && by !== "error_kind" && (
    <Text as="p" variant="small" tone="secondary" className="mt-12">
      {t("kaeso.analytics.timesReach", "Response times go back {days} days.", { days: LOG_REACH })}
    </Text>
  );
  if (phone)
    return (
      <div>
        <List
          density="comfortable"
          aria-label={splitName(by)}
          items={rows.map((g) => ({
            id: rowId(g),
            opens: canOpen(g),
            title: name(g).label,
            leading: name(g).mark,
            subtitle: (by === "error_kind" ? ["share" as const] : OWN[measure].filter((id) => ids.includes(id)))
              .map((id) => ownWords(id, text(g, id)))
              .join(" · "),
            end: (
              <span className="flex flex-col items-end">
                <Text weight="medium">{text(g, measure)}</Text>
                <Text variant="small" tone="secondary">
                  {text(g, "change")}
                </Text>
              </span>
            ),
          }))}
          {...(onOpen ? { onOpen: (item: { id: string }) => onOpen(item.id) } : {})}
        />
        {measure === "requests" && note}
      </div>
    );
  const columns = [
    col.custom(
      { id: "name", header: splitName(by), size: 184, minWidth: 160, priority: 1, grow: true },
      (g: SplitGroup) => name(g).label,
      (_v, g) => labelled(g),
    ),
    ...ids.map((id, i) => {
      const { head, full } = headOf(id);
      const size = figureWidth(
        head,
        live.map((g) => text(g, id)),
        56,
      );
      return col.custom(
        {
          id,
          header: full ? (
            <Tooltip content={full}>
              <span>{head}</span>
            </Tooltip>
          ) : (
            head
          ),
          size,
          priority: i + 1,
        },
        (g: SplitGroup) => value(g, id),
        (_v, g) => (
          <span className="flex flex-col items-end">
            {id === measure ? <Text weight="medium">{text(g, id)}</Text> : <Text tone="secondary">{text(g, id)}</Text>}
            {id === "cost" && !!g.unpriced && !unknown(g) && (
              <Tooltip
                content={t("kaeso.usage.unpricedHint", "{requests}; the amount holds only what has a price.", {
                  requests: t("kaeso.usage.unpriced", "{count, plural, one {# request} other {# requests}} unknown", { count: g.unpriced }),
                })}
              >
                <Text variant="small" tone="secondary">
                  {t("kaeso.usage.unpricedShort", "+{count} unknown", { count: formatNumber(g.unpriced) })}
                </Text>
              </Tooltip>
            )}
          </span>
        ),
        { align: "end" as const },
      );
    }),
  ].map((c) => ({ ...c, enableResizing: false }));
  return (
    // The table brings the page's own gutter, so its lines run as far as those of every other page's.
    <div className="-mx-gutter">
      <DataTable
        aria-label={splitName(by)}
        data={rows}
        columns={columns}
        getRowId={rowId}
        sorting={[by_]}
        onSortingChange={setSorting}
        manualSorting
        stickyFirstColumn
        {...(onOpen ? { onRowClick: (g: SplitGroup) => onOpen(keyOf(g)), rowOpens: canOpen } : {})}
      />
      {note && <div className="mx-gutter">{note}</div>}
    </div>
  );
}

/** The board's groups with every column, for a spreadsheet, whose figures aren't rounded. */
export function boardCsv({
  groups,
  other,
  whole,
  by,
  nameOf,
  measure,
  counted,
  money,
  showCost,
  timed,
}: Omit<SplitListProps, "onOpen" | "opens" | "reaches">): string {
  const { value } = figuresOf(whole, measure, counted, money);
  const all = [...groups, ...(other ? [other.group] : [])];
  const ids = columnsOf(
    measure,
    by,
    showCost,
    timed,
    all.some((g) => mediaOf(g)),
  );
  // For accounting the dollars stand beside the organization's own currency, and what the cost leaves out.
  const dollars = ids.includes("cost") && money.code !== USD && all.some((g) => g.cost_usd != null);
  const open = ids.includes("cost") && all.some((g) => g.unpriced);
  const plain = (v: number | null) => (v === null || !Number.isFinite(v) ? null : Number(v.toPrecision(8)));
  const head = (id: ColumnId) =>
    id === "cost" ? t("kaeso.usage.costIn", "Cost ({currency})", { currency: money.code }) : (headOf(id).full ?? headOf(id).head);
  return csvText([
    [
      splitName(by),
      t("project.overview.id", "Id"),
      ...ids.map(head),
      ...(dollars ? [t("kaeso.usage.costIn", "Cost ({currency})", { currency: USD })] : []),
      ...(open ? [t("kaeso.analytics.unpriced", "Requests without a known price")] : []),
    ],
    ...all.map((g) => [
      g === other?.group ? other.label : nameOf(by, keyOf(g), g.name).label,
      g.key,
      ...ids.map((id) => (id === "cost" ? (unknown(g) ? null : g.sum.cost) : id === "media" ? mediaOf(g) : plain(value(g, id)))),
      ...(dollars ? [g.cost_usd] : []),
      ...(open ? [g.unpriced] : []),
    ]),
  ]);
}
