import { forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import { formatTimeZone } from "../../format/index.js";
import { useUtcWhileHydrating } from "../../hooks/use-utc-while-hydrating.js";
import { Skeleton } from "../skeleton/skeleton.js";

export const KAESO_WATERFALL_VARIANTS = {
  scale: {
    elapsed: { classes: "", description: "Ticks count the time since the first span started (default)" },
    clock: { classes: "", description: "Ticks show the time of day, for spans that run over hours" },
  },
} as const;
export const KAESO_WATERFALL_DEFAULT_VARIANTS = { scale: "elapsed" } as const;

export interface WaterfallRow {
  id: string;
  label: ReactNode;
  /** The label as plain text, for the row's accessible name when `label` isn't a string. */
  textValue?: string | undefined;
  /** Short words after the label, such as an agent's type or how many requests failed. */
  badges?: ReactNode | undefined;
  /** A second line under the label, such as the span's requests and tokens. */
  detail?: ReactNode | undefined;
  /** When the span started, in milliseconds since the epoch. */
  start: number;
  /** When the span ended, in milliseconds since the epoch; `start` or later. */
  end: number;
  /** Draws the bar faint, for work that came in pieces rather than as one run from `start` to `end`. */
  quiet?: boolean | undefined;
  value?: ReactNode | undefined;
  /** The span's share of the whole, from 0 to 1, written as a percentage beside its value. */
  share?: number | undefined;
  /** How deep the span sits under the rows above it: 0 for a top-level span. */
  depth?: number | undefined;
}

export interface WaterfallProps {
  rows: WaterfallRow[];
  "aria-label": string;
  scale?: keyof typeof KAESO_WATERFALL_VARIANTS.scale | undefined;
  from?: number | undefined;
  to?: number | undefined;
  selected?: string | undefined;
  onOpen?: ((id: string) => void) | undefined;
  loading?: boolean | undefined;
  loadingRows?: number | undefined;
  empty?: ReactNode | undefined;
  "data-force"?: string | undefined;
  className?: string | undefined;
}

const SECOND = 1000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;
const STEPS = [
  1,
  2,
  5,
  10,
  20,
  50,
  100,
  200,
  500,
  SECOND,
  2 * SECOND,
  5 * SECOND,
  10 * SECOND,
  15 * SECOND,
  30 * SECOND,
  MINUTE,
  2 * MINUTE,
  5 * MINUTE,
  10 * MINUTE,
  15 * MINUTE,
  30 * MINUTE,
  HOUR,
  2 * HOUR,
  3 * HOUR,
  6 * HOUR,
  12 * HOUR,
  24 * HOUR,
];
const MOST_TICKS = 4;

/** The tick step that splits `span` into at most four parts, on a step people read at a glance: 1, 2 or 5 of a unit. */
export function waterfallStep(span: number): number {
  return STEPS.find((s) => span / s <= MOST_TICKS) ?? Math.ceil(span / MOST_TICKS / (24 * HOUR)) * 24 * HOUR;
}

/** For each row, at every depth from 1 to its own, whether a later sibling at that depth still follows: the guide lines a tree draws. */
export function waterfallGuides(depths: readonly number[]): boolean[][] {
  return depths.map((d, i) =>
    Array.from({ length: d }, (_, k) => {
      const level = k + 1;
      for (let j = i + 1; j < depths.length; j++) {
        const next = depths[j] ?? 0;
        if (next < level) return false;
        if (next === level) return true;
      }
      return false;
    }),
  );
}

const ROW = "col-span-full grid grid-cols-subgrid items-center gap-x-16 max-sm:grid-cols-row-actions max-sm:gap-x-12 max-sm:gap-y-6";
const SKELETON_WIDTHS = ["w-140", "w-112", "w-160", "w-96"];
const BAR_LEFTS = [0, 0.15, 0.4, 0.7];

export const Waterfall = forwardRef<HTMLDivElement, WaterfallProps>(function Waterfall(
  {
    rows,
    "aria-label": ariaLabel,
    scale = KAESO_WATERFALL_DEFAULT_VARIANTS.scale,
    from,
    to,
    selected,
    onOpen,
    loading,
    loadingRows = 3,
    empty,
    "data-force": force,
    className,
  },
  ref,
) {
  const t = useUiText();
  const f = useFormatters();
  const utcWhileHydrating = useUtcWhileHydrating();
  const frame = cn("grid grid-cols-waterfall max-sm:grid-cols-row-actions", className);
  if (loading)
    return (
      <div ref={ref} aria-label={ariaLabel} aria-busy role="group" className={frame}>
        {Array.from({ length: loadingRows }, (_, i) => (
          <div key={i} className={cn(ROW, "min-h-56 px-12 py-8")}>
            <span className="flex flex-col gap-6">
              <Skeleton shape="line" className={SKELETON_WIDTHS[i % SKELETON_WIDTHS.length]} />
              <Skeleton shape="line" className="w-160 max-w-full" />
            </span>
            <span className="relative h-8 max-sm:col-span-full max-sm:row-start-2">
              <Skeleton className="absolute inset-y-0 w-1/4 rounded-bar" style={{ left: `${(BAR_LEFTS[i % BAR_LEFTS.length] ?? 0) * 100}%` }} />
            </span>
            <Skeleton shape="word" className="w-40 max-sm:hidden" />
            <Skeleton shape="word" className="w-32 max-sm:hidden" />
            <Skeleton shape="word" className="w-64 max-sm:row-start-1" />
          </div>
        ))}
      </div>
    );
  if (rows.length === 0)
    return (
      <div ref={ref} role="group" aria-label={ariaLabel} className={cn("flex min-h-56 items-center px-12 text-small text-fg-secondary", className)}>
        {empty}
      </div>
    );
  const start = from ?? Math.min(...rows.map((r) => r.start));
  const end = Math.max(to ?? -Infinity, ...rows.map((r) => Math.max(r.end, r.start)));
  const span = Math.max(end - start, 1);
  const step = waterfallStep(span);
  const first = scale === "clock" ? Math.ceil(start / step) * step : start;
  const ticks: number[] = [];
  for (let at = first; at <= end + 1; at += step) ticks.push(at);
  const at = (ms: number) => Math.min(100, Math.max(0, ((ms - start) / span) * 100));
  const zone = formatTimeZone() ?? (utcWhileHydrating ? "UTC" : undefined);
  const clock = f.dateFormatter({
    hour: "2-digit",
    minute: "2-digit",
    ...(step < MINUTE ? { second: "2-digit" } : {}),
    hourCycle: "h23",
    ...(zone ? { timeZone: zone } : {}),
  });
  const offset = (ms: number) => (ms === 0 ? t("format.seconds", "{s} s", { s: f.formatNumber(0) }) : f.formatDuration(ms));
  const tickLabel = (tick: number) => (scale === "clock" ? clock(new Date(tick)) : offset(tick - start));
  const guides = waterfallGuides(rows.map((r) => Math.max(0, r.depth ?? 0)));
  return (
    <div ref={ref} role="group" aria-label={ariaLabel} className={frame}>
      <div aria-hidden className={cn(ROW, "h-28 px-12 max-sm:hidden")}>
        <span />
        <span className="relative h-full">
          {ticks.map((tick, i) => {
            const x = at(tick);
            const edge = i === 0 && x === 0 ? "translate-x-0" : x >= 100 ? "-translate-x-full" : "-translate-x-1/2";
            return (
              <span
                key={tick}
                className={cn("absolute top-1/2 -translate-y-1/2 text-small whitespace-nowrap text-fg-tertiary tabular", edge)}
                style={{ left: `${x}%` }}
              >
                {tickLabel(tick)}
              </span>
            );
          })}
        </span>
        <span />
        <span />
        <span />
      </div>
      <ol className="col-span-full grid grid-cols-subgrid">
        {rows.map((row, i) => {
          const depth = Math.max(0, row.depth ?? 0);
          const lines = guides[i] ?? [];
          const left = at(row.start);
          const width = Math.max(at(Math.max(row.end, row.start)) - left, 0);
          const chosen = selected === row.id;
          const dim = selected !== undefined && !chosen;
          const duration = Math.max(row.end - row.start, 0);
          const body = (
            <>
              <span className="flex min-w-0 items-stretch self-stretch">
                {Array.from({ length: depth }, (_, k) => {
                  const own = k === depth - 1;
                  const more = lines[k] ?? false;
                  return (
                    <span key={k} aria-hidden className="relative w-16 shrink-0">
                      {(own || more) && (
                        <span className={cn("absolute left-6 w-1 bg-line-strong forced-line max-sm:hidden", own && !more ? "top-0 h-1/2" : "inset-y-0")} />
                      )}
                      {own && <span className="absolute top-1/2 left-6 h-1 w-8 bg-line-strong forced-line max-sm:hidden" />}
                    </span>
                  );
                })}
                <span className="flex min-w-0 flex-1 flex-col justify-center gap-2 py-8">
                  <span className="flex min-w-0 items-center gap-8">
                    <span className="min-w-0 truncate text-body font-medium text-fg">{row.label}</span>
                    {row.badges && <span className="flex shrink-0 items-center gap-6">{row.badges}</span>}
                  </span>
                  {row.detail && <span className="min-w-0 truncate text-small text-fg-secondary">{row.detail}</span>}
                </span>
              </span>
              <span className="relative self-stretch max-sm:col-span-full max-sm:row-start-2 max-sm:mb-8 max-sm:h-4 max-sm:self-auto">
                {ticks.map((tick) => (
                  <span key={tick} aria-hidden className="absolute inset-y-0 w-1 bg-line-subtle forced-line max-sm:hidden" style={{ left: `${at(tick)}%` }} />
                ))}
                <span
                  aria-hidden
                  className={cn(
                    "absolute top-1/2 h-8 min-w-2 -translate-y-1/2 rounded-bar transition-control data-mark max-sm:h-4",
                    chosen
                      ? "bg-fg"
                      : dim
                        ? "bg-fill-3"
                        : row.quiet
                          ? "bg-fill-3 group-hover/row:bg-fg-tertiary"
                          : "bg-fg-tertiary group-hover/row:bg-fg-secondary",
                  )}
                  style={{ left: `${Math.min(left, 99.5)}%`, width: `${width}%` }}
                />
                <span className="sr-only">
                  {t("waterfall.span", "Started after {offset}, took {duration}", { offset: offset(row.start - start), duration: f.formatDuration(duration) })}
                </span>
              </span>
              <span aria-hidden className="text-right text-small text-fg-tertiary tabular max-sm:hidden">
                {f.formatDuration(duration, { decimals: 1 })}
              </span>
              <span className="text-right text-small text-fg-tertiary tabular max-sm:hidden">{row.share !== undefined && f.formatPercent(row.share, 0)}</span>
              <span className="text-right text-body font-medium text-fg tabular max-sm:col-start-2 max-sm:row-start-1">{row.value}</span>
            </>
          );
          const box = cn(ROW, "relative min-h-56 rounded-cell px-12 text-left", chosen ? "bg-fill-2" : "");
          return (
            <li key={row.id} className="col-span-full grid grid-cols-subgrid">
              {onOpen ? (
                <button
                  type="button"
                  aria-pressed={chosen}
                  onClick={() => onOpen(row.id)}
                  {...(force && i === 0 ? { "data-force": force } : {})}
                  className={cn(
                    box,
                    "group/row cursor-pointer transition-control focus-ring-inset",
                    chosen ? "hover:bg-fill-3 active:bg-fill-3" : "hover:bg-fill-1 active:bg-fill-2",
                  )}
                >
                  {body}
                </button>
              ) : (
                <div className={cn(box, "group/row")}>{body}</div>
              )}
            </li>
          );
        })}
      </ol>
    </div>
  );
});
Waterfall.displayName = "Waterfall";
