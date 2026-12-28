import { forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import { formatTimeZone } from "../../format/index.js";
import { useUtcWhileHydrating } from "../../hooks/use-utc-while-hydrating.js";
import { shareText } from "../charts/shares.js";
import { fromWall, wallClock, type WallClock } from "../charts/time-axis.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { TruncatedText } from "../text/truncated.js";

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
  /** @deprecated The next minor release removes it; leave it out, a row is named by the words it shows. */
  textValue?: string | undefined;
  /** Short words after the label, such as an agent's type or how many requests failed. */
  badges?: ReactNode | undefined;
  /** A second line under the label, such as the span's requests and tokens. */
  detail?: ReactNode | undefined;
  /** When the span started, in milliseconds since the epoch. */
  start: number;
  /** When the span ended, in milliseconds since the epoch; `start` or later. */
  end: number;
  /** Draws a thin line instead of a bar, for work that came in pieces rather than as one run from `start` to `end`. */
  quiet?: boolean | undefined;
  /** Draws the bar red: nothing the span did worked. For a part of it, say how many in `badges`. */
  failed?: boolean | undefined;
  /** `false` keeps this row plain in a waterfall whose rows open something. */
  opens?: boolean | undefined;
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

/** The instants on whole steps of the wall clock, so the hours are round in every time zone, and which of them begin a day. */
export function clockTicks(start: number, end: number, step: number, clock: WallClock): { at: number; midnight: boolean }[] {
  const ticks: { at: number; midnight: boolean }[] = [];
  const tick = (at: number, wall: number) => ticks.push({ at, midnight: wall % (24 * HOUR) === 0 });
  // Clocks change by quarters of an hour at least, so shorter steps go from instant to instant, and an hour that comes twice has its steps twice.
  if (step <= 15 * MINUTE) {
    const wall = clock(new Date(start));
    for (let at = start + Math.ceil(wall / step) * step - wall; at <= end; at += step) tick(at, clock(new Date(at)));
    return ticks;
  }
  const last = clock(new Date(end));
  for (let wall = Math.ceil(clock(new Date(start)) / step) * step; wall <= last; wall += step) {
    const at = fromWall(wall, clock);
    // An hour skipped when clocks spring forward has no instant; it would land on the next tick.
    if (clock(at) === wall) tick(at.getTime(), wall);
  }
  return ticks;
}

// A label this near to an end of the axis, in percent, stands beside its line instead of across it.
const EDGE = 6;
const ROW = "col-span-full grid grid-cols-subgrid";
const TRACK = "relative self-stretch @max-cell-lg:col-span-full @max-cell-lg:row-start-2 @max-cell-lg:mb-8 @max-cell-lg:h-6";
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
  const root = cn("@container", className);
  const grid = "grid grid-cols-waterfall gap-x-16";
  if (loading)
    return (
      <div ref={ref} aria-label={ariaLabel} aria-busy role="group" className={root}>
        <div className={cn(grid, "mt-28")}>
          {Array.from({ length: loadingRows }, (_, i) => (
            <div key={i} className={cn(ROW, "min-h-56 px-12")}>
              <span className="flex flex-col gap-2 py-8">
                <span className="flex h-20 items-center">
                  <Skeleton shape="line" className={SKELETON_WIDTHS[i % SKELETON_WIDTHS.length]} />
                </span>
                <span className="flex h-18 items-center">
                  <Skeleton shape="line" className="w-160 max-w-full" />
                </span>
              </span>
              <span className={cn(TRACK, "flex items-center")}>
                <Skeleton className="h-8 w-1/4 rounded-bar" style={{ marginInlineStart: `${(BAR_LEFTS[i % BAR_LEFTS.length] ?? 0) * 100}%` }} />
              </span>
              <span className="col-span-2 flex h-full items-center @max-cell-lg:col-span-1">
                <Skeleton shape="line" className="w-64" />
              </span>
            </div>
          ))}
        </div>
      </div>
    );
  if (rows.length === 0)
    return (
      <div ref={ref} role="group" aria-label={ariaLabel} className={cn("flex min-h-56 items-center px-12 text-body text-fg-secondary", className)}>
        {empty}
      </div>
    );
  const start = from ?? Math.min(...rows.map((r) => r.start));
  const end = Math.max(to ?? -Infinity, ...rows.map((r) => Math.max(r.end, r.start)));
  const span = Math.max(end - start, 1);
  const step = waterfallStep(span);
  const at = (ms: number) => Math.min(100, Math.max(0, ((ms - start) / span) * 100));
  const offset = (ms: number) => (ms === 0 ? t("format.seconds", "{s} s", { s: f.formatNumber(0) }) : f.formatDuration(ms));
  const zone = formatTimeZone() ?? (utcWhileHydrating ? "UTC" : undefined);
  const zoned = zone ? { timeZone: zone } : {};
  const time = f.dateFormatter({ hour: "2-digit", minute: "2-digit", ...(step < MINUTE ? { second: "2-digit" } : {}), hourCycle: "h23", ...zoned });
  const day = f.dateFormatter({ day: "numeric", month: "short", ...zoned });
  const ticks =
    scale === "clock"
      ? clockTicks(start, end, step, wallClock(zone)).map(({ at: ms, midnight }) => ({ ms, label: (midnight ? day : time)(new Date(ms)) }))
      : Array.from({ length: Math.floor((end - start + Math.min(1, step / 10)) / step) + 1 }, (_, i) => ({ ms: start + i * step, label: offset(i * step) }));
  const narrowed = rows.some((row) => row.id === selected);
  const guides = waterfallGuides(rows.map((r) => Math.max(0, r.depth ?? 0)));
  const took = (row: WaterfallRow) => Math.max(row.end - row.start, 0);
  // Tenths of a second only where every row has them, so the figures stand under each other.
  const tenths = rows.every((row) => took(row) < MINUTE) ? { decimals: 1 } : undefined;
  return (
    <div ref={ref} role="group" aria-label={ariaLabel} className={root}>
      <div className={grid}>
        <div aria-hidden className="relative col-start-2 row-start-1 @max-cell-lg:col-span-full @max-cell-lg:mx-12">
          {ticks.map(({ ms, label }, i) => {
            const x = at(ms);
            return (
              <span key={ms} className="absolute inset-y-0" style={{ insetInlineStart: `${x}%` }}>
                <span
                  className={cn(
                    "absolute top-6 text-caption whitespace-nowrap text-fg-secondary tabular",
                    x < EDGE ? "start-0" : x > 100 - EDGE ? "end-0" : "-translate-x-1/2",
                    ticks.length > 3 && i % 2 === 1 && "@max-cell-lg:hidden",
                  )}
                >
                  {label}
                </span>
                <span className="absolute top-28 bottom-0 w-1 bg-line-subtle @max-cell-lg:hidden" />
              </span>
            );
          })}
        </div>
        <ol className={cn(ROW, "row-start-1 mt-28")}>
          {rows.map((row, i) => {
            const depth = Math.max(0, row.depth ?? 0);
            const left = at(row.start);
            const chosen = selected === row.id;
            const body = (
              <>
                <span className="flex min-w-0">
                  {Array.from({ length: depth }, (_, k) => {
                    const own = k === depth - 1;
                    const more = guides[i]?.[k] ?? false;
                    return (
                      <span key={k} aria-hidden className="relative w-16 shrink-0">
                        {(own || more) && (
                          <span className={cn("absolute start-6 top-0 w-1 bg-line-strong forced-line @max-cell-lg:hidden", more ? "bottom-0" : "h-18")} />
                        )}
                        {own && <span className="absolute start-6 top-18 h-1 w-8 bg-line-strong forced-line @max-cell-lg:hidden" />}
                      </span>
                    );
                  })}
                  <span className="flex min-w-0 flex-1 flex-col justify-center gap-2 py-8">
                    <span className="flex h-20 min-w-0 items-center gap-8">
                      <TruncatedText className="min-w-0 text-body font-medium text-fg">{row.label}</TruncatedText>
                      {row.badges && <span className="flex shrink-0 items-center gap-6">{row.badges}</span>}
                    </span>
                    {row.detail && <TruncatedText className="min-w-0 text-small text-fg-secondary">{row.detail}</TruncatedText>}
                  </span>
                </span>
                <span className={TRACK}>
                  <span aria-hidden className="absolute inset-x-0 top-1/2 hidden h-1 bg-line @max-cell-lg:block" />
                  <span
                    aria-hidden
                    className={cn(
                      "absolute top-1/2 min-w-4 -translate-y-1/2 rounded-bar transition-control data-mark forced-line",
                      row.quiet ? "h-2" : "h-8 @max-cell-lg:h-6",
                      narrowed && !chosen ? "bg-fg-disabled" : row.failed ? "bg-danger" : "bg-viz-1",
                    )}
                    style={{ insetInlineStart: `min(${left}%, 100% - 4px)`, width: `${at(row.start + took(row)) - left}%` }}
                  />
                  <span className="sr-only">
                    {t("waterfall.span", "Started after {offset}, took {duration}", {
                      offset: offset(row.start - start),
                      duration: f.formatDuration(took(row)),
                    })}
                  </span>
                </span>
                <span className="col-span-2 grid grid-cols-subgrid content-center items-center gap-y-2 text-end text-small text-fg-secondary tabular @max-cell-lg:col-span-1">
                  <span className="@max-cell-lg:hidden">{row.share !== undefined && shareText(row.share, f)}</span>
                  <span className="text-body font-medium text-fg">{row.value}</span>
                  <span aria-hidden className="col-span-full">
                    {f.formatDuration(took(row), tenths)}
                  </span>
                </span>
              </>
            );
            const box = cn(ROW, "relative min-h-56 rounded-cell-lg px-12 text-start", chosen && "bg-fill-over-2");
            return (
              <li key={row.id} className={ROW}>
                {onOpen && row.opens !== false ? (
                  <button
                    type="button"
                    aria-pressed={chosen}
                    onClick={() => onOpen(row.id)}
                    {...(force && i === 0 ? { "data-force": force } : {})}
                    className={cn(box, "cursor-pointer transition-control focus-ring-inset active:bg-fill-over-2", !chosen && "hover:bg-fill-over-1")}
                  >
                    {body}
                  </button>
                ) : (
                  <div className={box}>{body}</div>
                )}
              </li>
            );
          })}
        </ol>
      </div>
    </div>
  );
});
Waterfall.displayName = "Waterfall";
