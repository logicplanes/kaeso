import {
  Children,
  cloneElement,
  createContext,
  forwardRef,
  isValidElement,
  useContext,
  useLayoutEffect,
  useRef,
  useState,
  type ReactElement,
  type ReactNode,
} from "react";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { observeResize } from "../../utils/observe-resize.js";
import { Badge } from "../badge/badge.js";
import { Delta } from "./delta.js";
import { Sparkline } from "../charts/sparkline.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { TruncatedText } from "../text/truncated.js";
import { useUiText } from "../../i18n/context.js";

/** @deprecated The next minor release removes it with `Stat`; a `Readout` has `KAESO_READOUT_VARIANTS`. */
export const KAESO_STAT_VARIANTS = {
  variant: {
    plain: { classes: "", description: "A number with its unit and change, in a row of numbers (default)" },
    tile: {
      classes: "rounded-group figure-plate",
      description: "A flat plate in a StatGroup: the number large at its head, its change, detail and optional trend, and what it counts at its foot",
    },
  },
  size: {
    md: { classes: "text-metric", description: "28/32 metric, medium and tight (default)" },
    sm: { classes: "text-title", description: "20/26 for dense rows" },
  },
} as const;
/** @deprecated The next minor release removes it with `Stat`; a `Readout` has `KAESO_READOUT_DEFAULT_VARIANTS`. */
export const KAESO_STAT_DEFAULT_VARIANTS = { variant: "plain", size: "md" } as const;

/** @deprecated The next minor release removes it with `Stat`; use `ReadoutProps`. */
export interface StatProps {
  value: ReactNode;
  variant?: keyof typeof KAESO_STAT_VARIANTS.variant | undefined;
  label?: ReactNode | undefined;
  unit?: ReactNode | undefined;
  delta?: { label: string; tone?: "success" | "danger" | "neutral" | undefined } | undefined;
  size?: keyof typeof KAESO_STAT_VARIANTS.size | undefined;
  change?: { value: number; unit?: "percent" | "points" | undefined; better?: "up" | "down" | "none" | undefined } | undefined;
  detail?: ReactNode | undefined;
  trend?: number[] | undefined;
  trendColor?: string | undefined;
  loading?: boolean | undefined;
  className?: string | undefined;
}

/** @deprecated The next minor release removes it; a `Readout` in a `DashboardCell` shows a figure with its change, `MetricTabs` several over the chart they pick. */
export const Stat = forwardRef<HTMLDivElement, StatProps>(function Stat(props, ref) {
  return props.variant === "tile" ? <StatTile ref={ref} {...props} /> : <PlainStat ref={ref} {...props} />;
});
Stat.displayName = "Stat";

const PlainStat = forwardRef<HTMLDivElement, StatProps>(function PlainStat({ value, unit, delta, size = "md", className }, ref) {
  return (
    <div ref={ref} className={cn("flex min-w-0 flex-wrap items-baseline gap-x-8 gap-y-4", className)}>
      <span className={cn("font-medium text-fg", figures(value), KAESO_STAT_VARIANTS.size[size].classes)}>{value}</span>
      {unit && <span className="text-body-lg font-regular text-fg-secondary">{unit}</span>}
      {delta && <Badge tone={delta.tone ?? "neutral"}>{delta.label}</Badge>}
    </div>
  );
});
PlainStat.displayName = "Stat";

const STAT_VALUE_STEPS = [
  { classes: "text-display", px: 40 },
  { classes: "text-metric", px: 28 },
  { classes: "text-title", px: 20 },
  { classes: "text-title-sm", px: 17 },
] as const;

const StatStepContext = createContext(0);

const StatTile = forwardRef<HTMLDivElement, StatProps>(function StatTile({ label, value, change, detail, trend, trendColor, loading, className }, ref) {
  const t = useUiText();
  const step = STAT_VALUE_STEPS[useContext(StatStepContext)] ?? STAT_VALUE_STEPS[0];
  return (
    <div
      ref={ref}
      role="listitem"
      aria-busy={loading || undefined}
      className={cn("flex min-w-0 flex-col px-20 pt-16 pb-16", KAESO_STAT_VARIANTS.variant.tile.classes, className)}
    >
      {label && <span className="order-last mt-auto flex min-w-0 pt-12 text-small font-medium text-pretty text-fg-secondary rule-t">{label}</span>}
      <span className="flex h-44 min-w-0 items-center">
        {loading ? (
          <span data-stat-value="" className={cn("flex max-w-full font-medium text-fg tabular", step.classes)}>
            <Skeleton shape="line" className="h-24 w-112" />
          </span>
        ) : (
          <TruncatedText data-stat-value={step.px} className={cn("max-w-full font-medium text-fg", figures(value), step.classes)}>
            {value}
          </TruncatedText>
        )}
      </span>
      {loading ? (
        <>
          <span className={cn("mt-4 flex h-20 items-center", !trend && "mb-16")}>
            <Skeleton shape="line" className="w-120" />
          </span>
          {trend && (
            <span className="mb-16 h-56 shrink-0 pt-16">
              <Skeleton className="h-full w-full" />
            </span>
          )}
        </>
      ) : (
        <span className={cn("mt-4 flex min-h-20 min-w-0 flex-wrap items-center gap-x-6 gap-y-2 text-small text-fg-tertiary", !trend && "mb-16")}>
          {change && Number.isFinite(change.value) && <Delta {...change} />}
          {detail && <span className="min-w-0">{detail}</span>}
        </span>
      )}
      {trend && !loading && (
        <span className="mb-16 h-56 shrink-0 pt-16">
          {trend.length > 1 && (
            <Sparkline
              values={trend}
              fluid
              {...(trendColor ? { color: trendColor } : {})}
              aria-label={typeof label === "string" ? t("statTile.trendPerDay", "{label} per day", { label }) : t("statTile.trend", "Trend")}
            />
          )}
        </span>
      )}
    </div>
  );
});
StatTile.displayName = "Stat";

const GRID_COLS: Record<number, string> = { 1: "grid-cols-1", 2: "grid-cols-2" };
const LG_GRID_COLS: Record<number, string> = { 3: "lg:grid-cols-3", 4: "lg:grid-cols-4" };
const COL_SPAN: Record<number, string> = { 2: "col-span-2" };
const LG_COL_SPAN: Record<number, string> = { 1: "lg:col-span-1", 2: "lg:col-span-2", 3: "lg:col-span-3", 4: "lg:col-span-4" };

const TILE_PADDING = 40;
const GAP = 8;
const SLACK = 1.03;

export function statGridLayout(n: number, wide: boolean): { cols: number; spans: number[] } {
  const cols = n <= 2 ? Math.max(n, 1) : wide ? Math.min(n, 4) : 2;
  const last = n - 1;
  const spans = Array.from({ length: n }, (_, i) => {
    if (i !== last || n < 3) return 1;
    if (n === 3) return wide ? 1 : 2;
    return wide ? ({ 1: 4, 2: 3, 3: 2 }[n % 4] ?? 1) : n % 2 === 1 ? 2 : 1;
  });
  return { cols, spans };
}

const MIN_TILE = 160;

export function statGridFit(needs: number[], width: number, wide: boolean): { step: number; single: boolean; two: boolean } {
  const base = STAT_VALUE_STEPS[0].px;
  const at = ({ cols, spans }: { cols: number; spans: number[] }) => {
    const col = (width - (cols - 1) * GAP) / cols;
    const rooms = spans.map((s) => col * s + (s - 1) * GAP - TILE_PADDING);
    return STAT_VALUE_STEPS.findIndex((st) => needs.every((need, i) => (need * st.px * SLACK) / base <= (rooms[i] ?? 0)));
  };
  const own = statGridLayout(needs.length, wide);
  const two = own.cols > 2 && (width - (own.cols - 1) * GAP) / own.cols < MIN_TILE;
  const step = at(two ? statGridLayout(needs.length, false) : own);
  if (step >= 0 || needs.length < 2) return { step: Math.max(step, 0), single: false, two };
  const single = at({ cols: 1, spans: needs.map(() => 1) });
  return { step: single >= 0 ? single : STAT_VALUE_STEPS.length - 1, single: true, two: false };
}

/** @deprecated The next minor release removes it with `StatGroup`. */
export const KAESO_STAT_GROUP_VARIANTS = {
  variant: {
    grid: {
      classes: "grid gap-8",
      description: "Tiles as flat plates 8px apart, fitting the columns and the size of every number to the room (default)",
    },
    row: { classes: "flex flex-wrap items-baseline gap-x-48 gap-y-16", description: "Plain numbers in a row that wraps" },
  },
} as const;
/** @deprecated The next minor release removes it with `StatGroup`. */
export const KAESO_STAT_GROUP_DEFAULT_VARIANTS = { variant: "grid" } as const;

/** @deprecated The next minor release removes it with `StatGroup`. */
export interface StatGroupProps {
  children: ReactNode;
  variant?: keyof typeof KAESO_STAT_GROUP_VARIANTS.variant | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
}

/** @deprecated The next minor release removes it; a `Dashboard` with a `DashboardCell` for each figure stands them side by side. */
export const StatGroup = forwardRef<HTMLDivElement, StatGroupProps>(function StatGroup({ variant = "grid", children, className, ...props }, ref) {
  if (variant === "row") {
    return (
      <div ref={ref} className={cn(KAESO_STAT_GROUP_VARIANTS.variant.row.classes, className)} {...props}>
        {children}
      </div>
    );
  }
  return (
    <StatGrid ref={ref} className={className} {...props}>
      {children}
    </StatGrid>
  );
});
StatGroup.displayName = "StatGroup";

const StatGrid = forwardRef<HTMLDivElement, { children: ReactNode; "aria-label"?: string | undefined; className?: string | undefined }>(function StatGrid(
  { children, className, ...props },
  ref,
) {
  const tiles = Children.toArray(children).filter(isValidElement) as ReactElement<{ className?: string | undefined }>[];
  const n = tiles.length;
  const grid = useRef<HTMLDivElement | null>(null);
  const [fit, setFit] = useState({ step: 0, single: false, two: false });
  const measure = useRef(() => {});
  const measuredAt = useRef(0);
  measure.current = () => {
    const el = grid.current;
    if (!el || !el.clientWidth) return;
    const values = [...el.querySelectorAll<HTMLElement>("[data-stat-value]")];
    const needs = values.map((v) =>
      v.dataset.statValue ? (v.scrollWidth * STAT_VALUE_STEPS[0].px) / (Number(v.dataset.statValue) || STAT_VALUE_STEPS[0].px) : 0,
    );
    const wide = typeof window.matchMedia === "function" && window.matchMedia("(min-width: 1024px)").matches;
    const fitted = statGridFit(needs, el.clientWidth, wide);
    const sameWidth = measuredAt.current === el.clientWidth;
    measuredAt.current = el.clientWidth;
    setFit((f) => {
      // At the same width, live values only ever step the size down, so a digit that comes and goes doesn't make every tile jump.
      const next = sameWidth && fitted.step < f.step ? { ...fitted, step: f.step } : fitted;
      return f.step === next.step && f.single === next.single && f.two === next.two ? f : next;
    });
  };
  useLayoutEffect(() => measure.current());
  useLayoutEffect(() => {
    const el = grid.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const stop = observeResize([el, ...el.querySelectorAll("[data-stat-value]")], () => measure.current());
    void document.fonts?.ready.then(() => measure.current());
    return stop;
  }, [n]);
  const narrow = statGridLayout(n, false);
  const wide = statGridLayout(n, true);
  const span = (i: number) => {
    const small = narrow.spans[i] ?? 1;
    const large = wide.spans[i] ?? 1;
    return cn(COL_SPAN[small], !fit.two && large !== small && LG_COL_SPAN[large]) || undefined;
  };
  return (
    <div
      ref={(e) => {
        grid.current = e;
        if (typeof ref === "function") ref(e);
        else if (ref) ref.current = e;
      }}
      role="list"
      className={cn(
        KAESO_STAT_GROUP_VARIANTS.variant.grid.classes,
        fit.single ? "grid-cols-1" : fit.two ? "grid-cols-2" : cn(GRID_COLS[narrow.cols], wide.cols !== narrow.cols && LG_GRID_COLS[wide.cols]),
        className,
      )}
      {...props}
    >
      <StatStepContext.Provider value={fit.step}>
        {tiles.map((t, i) => {
          const extra = fit.single ? undefined : span(i);
          return extra ? cloneElement(t, { className: cn(t.props.className, extra) }) : t;
        })}
      </StatStepContext.Provider>
    </div>
  );
});
StatGrid.displayName = "StatGroup";
