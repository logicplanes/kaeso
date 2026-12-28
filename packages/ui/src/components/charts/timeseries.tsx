import type * as React from "react";
import { forwardRef, useId, useMemo, useState, type ReactNode } from "react";
import { scaleLinear } from "./linear-scale.js";
import { area as d3area, curveMonotoneX, line as d3line, stack as d3stack, stackOffsetDiverging, type SeriesPoint } from "d3-shape";
import { bisector, max as d3max, min as d3min } from "d3-array";
import { cn } from "../../utils/cn.js";
import { dateFormatter, formatTimeZone } from "../../format/index.js";
import { useUtcWhileHydrating } from "../../hooks/use-utc-while-hydrating.js";
import { useCompact } from "../../hooks/use-compact.js";
import { useRaised } from "../../utils/inset.js";
import { useLocale, useUiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import {
  AXIS,
  axisLabelIndexes,
  ChartFrame,
  ChartLive,
  ChartTooltip,
  Legend,
  placeTimeLabels,
  liveLine,
  seriesColors,
  tickLabel,
  useChartKeys,
  useChartPointer,
  CHART_TOUCH,
  INSIDE_TOP,
  PLOT,
  useSize,
  useTweened,
  type ChartState,
} from "./core.js";
import { DOTS } from "./tooltip.js";
import { axisRoom, hasPoints, valueAxis } from "./domain.js";
import { wallClock, wallDay, zoneTicks, type WallClock } from "./time-axis.js";

export const KAESO_TIMESERIES_CHART_VARIANTS = {
  kind: {
    line: { classes: "", description: "2px lines, hover dots only (default)" },
    area: { classes: "", description: "Lines with a 10% fill (16% in dark mode)" },
    stacked: { classes: "", description: "Stacked areas" },
  },
} as const;
export const KAESO_TIMESERIES_CHART_DEFAULT_VARIANTS = { kind: "line" } as const;

export interface TimePoint {
  t: Date | number | string;
  v: number;
}
export interface TimeSeries {
  id: string;
  label: string;
  points: TimePoint[];
  color?: string | undefined;
  /** Drawn as a thin dotted line without an area, for a comparison such as the previous period. */
  dashed?: boolean | undefined;
}

export interface TimeseriesChartProps extends ChartState {
  series: TimeSeries[];
  kind?: keyof typeof KAESO_TIMESERIES_CHART_VARIANTS.kind | undefined;
  height?: number | undefined;
  formatValue?: ((v: number) => string) | undefined;
  /** Writes the values along the axis, shorter than `formatValue` where numbers are long; as `formatValue` by default. */
  formatAxis?: ((v: number) => string) | undefined;
  threshold?: { value: number; label: string } | undefined;
  hideLegend?: boolean | undefined;
  highlight?: number | undefined;
  formatTime?: ((t: Date) => string) | undefined;
  formatTick?: ((t: Date) => string) | undefined;
  tickAt?: "time" | "points" | undefined;
  timeZone?: string | undefined;
  shares?: boolean | undefined;
  /** `inside` writes the values on their lines and lets the plot take the whole width: the default on a phone, `beside` elsewhere. */
  axis?: "beside" | "inside" | undefined;
  /** Shows the chart or its table as the page says, in place of the chart's own View as table. */
  view?: "chart" | "table" | undefined;
  partial?: { first?: boolean | undefined; last?: boolean | undefined; ongoing?: boolean | undefined } | undefined;
  "aria-label": string;
  className?: string | undefined;
}

function timeFormat(locale: string, options: Intl.DateTimeFormatOptions, timeZone: string | undefined): (d: Date) => string {
  return dateFormatter({ ...options, ...(timeZone ? { timeZone } : {}) }, locale);
}
const CLOCK = { hour: "2-digit", minute: "2-digit", hourCycle: "h23" } as const;
const DAY = { month: "short", day: "numeric" } as const;
const H = 3_600_000;

function tickFormat(locale: string, span: number, timeZone: string | undefined, clock: WallClock) {
  if (span <= 48 * H) return timeFormat(locale, CLOCK, timeZone);
  if (span <= 90 * 24 * H) return timeFormat(locale, DAY, timeZone);
  const month = timeFormat(locale, { month: "short" }, timeZone);
  return (d: Date) => {
    const wall = new Date(clock(d));
    return wall.getUTCMonth() === 0 ? String(wall.getUTCFullYear()) : month(d);
  };
}

const INSIDE_DATES = 3;
// A line stops this far before the letters written on it.
const CLEAR = { fill: "black", stroke: "black", strokeWidth: 6, strokeLinejoin: "round" } as const;

/** Three or four points at even steps back from the newest. */
function fewDates(count: number): number[] {
  const step = Math.max(1, Math.ceil((count - 1) / INSIDE_DATES));
  return Array.from({ length: Math.floor((count - 1) / step) + 1 }, (_, i) => count - 1 - i * step).reverse();
}

type PlacedLabel = { key: number; x: number; anchor: "start" | "middle" | "end"; label: string };

const DAY_MS = 86_400_000;

function timeLabels(
  t0: Date,
  t1: Date,
  w: number,
  right: number,
  at: (d: Date) => number,
  label: (d: Date) => string,
  clock: WallClock,
  days: boolean,
): PlacedLabel[] {
  let fallback: PlacedLabel[] = [];
  for (let count = Math.max(2, Math.min(10, Math.floor(w / 64))); count >= 1; count--) {
    const ticks = zoneTicks(t0, t1, count, clock)
      .filter((d) => !days || clock(d) % DAY_MS === 0)
      .filter((d, i, all) => i === 0 || label(d) !== label(all[i - 1]!));
    const placed = placeTimeLabels(
      ticks.map((d) => ({ key: d.getTime(), at: Math.round(at(d)), label: label(d) })),
      right,
    );
    if (placed.length === ticks.length && placed.length >= 2) return placed;
    if (placed.length > fallback.length) fallback = placed;
  }
  if (fallback.length < 2 && t1.getTime() > t0.getTime()) {
    const ends = placeTimeLabels(
      [t0, t1].map((d) => ({ key: d.getTime(), at: Math.round(at(d)), label: label(d) })),
      right,
    );
    if (ends.length === 2) return ends;
  }
  return fallback;
}

export const TimeseriesChart = forwardRef<HTMLDivElement, TimeseriesChartProps>(function TimeseriesChart(
  {
    series,
    kind = "line",
    height = 240,
    formatValue,
    formatAxis,
    threshold,
    hideLegend,
    highlight,
    formatTime,
    formatTick,
    tickAt = "time",
    timeZone,
    shares = true,
    axis: axisAt,
    view,
    partial,
    className,
    "aria-label": ariaLabel,
    ...state
  },
  ref,
) {
  const t = useUiText();
  const { formatNumber, formatPercent, formatTokens } = useFormatters();
  const locale = useLocale();
  const phone = useCompact();
  const ground = useRaised() && !phone ? "var(--k-bg-raised)" : "var(--k-bg-panel)";
  const utcWhileHydrating = useUtcWhileHydrating();
  const format = formatValue ?? ((v: number) => formatNumber(v));
  const [box, size] = useSize<HTMLDivElement>();
  const gid = useId().replace(/:/g, "");
  const axisLabel = tickLabel(formatAxis ?? formatValue ?? formatTokens);
  const [hidden, setHidden] = useState<Set<string>>(new Set());
  const [focus, setFocus] = useState<string | null>(null);
  const [hover, setHover] = useState<{ i: number; y: number } | null>(null);
  const visible = series.filter((s) => !hidden.has(s.id));
  const times = useMemo(() => (series[0]?.points ?? []).map((p) => new Date(p.t)), [series]);
  const flatValues = visible.flatMap((s) => s.points.map((p) => p.v));
  const allHidden = series.length > 0 && visible.length === 0;
  const empty = state.empty ?? (allHidden || times.length === 0 || !hasPoints(flatValues));
  const stacked = kind === "stacked";
  const inside = (axisAt ?? (phone ? "inside" : "beside")) === "inside";
  const top = inside ? INSIDE_TOP : PLOT.top;
  const stackSums = (sign: number) =>
    times.map((_, ti) => visible.reduce((a, s) => a + (Number.isFinite(s.points[ti]?.v) && (s.points[ti]?.v ?? 0) * sign > 0 ? s.points[ti]!.v : 0), 0));
  const {
    lo: niceLo,
    hi: niceHi,
    ticks,
  } = valueAxis(
    [...(stacked ? [...stackSums(1), ...stackSums(-1)] : flatValues), ...(threshold ? [threshold.value] : [])],
    axisLabel,
    height - top - PLOT.bottom,
  );
  const yTicks = empty ? [] : ticks;
  const drawn = useTweened([...flatValues.map((v) => (Number.isFinite(v) ? v : 0)), niceLo, niceHi], !!state.loading);
  const lo = drawn[drawn.length - 2] ?? niceLo;
  const hi = drawn[drawn.length - 1] ?? niceHi;
  const inView = (v: number) => v >= Math.min(lo, hi) - 1e-9 && v <= Math.max(lo, hi) + 1e-9;
  const M = { top, right: inside ? 0 : axisRoom(yTicks.map(axisLabel), { max: size.width ? size.width * 0.4 : Infinity }), bottom: PLOT.bottom, left: 0 };
  const w = Math.max(0, size.width - M.left - M.right);
  const h = Math.max(0, height - M.top - M.bottom);
  const offsets = visible.map((_, si) => visible.slice(0, si).reduce((a, s) => a + s.points.length, 0));
  const values = visible.map((s, si) => s.points.map((p, pi) => (Number.isFinite(p.v) ? (drawn[offsets[si]! + pi] ?? 0) : NaN)));
  const yScale = scaleLinear([lo, hi === lo ? lo + 1 : hi], [h, 0]);
  const y = (v: number) => yScale(v);
  const zero = Math.round(Math.max(0, Math.min(h, y(0))));
  const t0 = d3min(times) ?? new Date(0);
  const t1 = d3max(times) ?? t0;
  const ordinal = tickAt === "points" && times.length > 0;
  // The first and last points stand on the plot's edges, so the line spans the whole width; a lone point stands in its middle.
  const lone = times.length === 1;
  const slot = ordinal ? w / Math.max(1, times.length - 1) : 0;
  const x = scaleLinear().domain([t0.getTime(), t1.getTime()]).range([0, w]);
  const at = (i: number) => (ordinal ? (lone ? w / 2 : i * slot) : x(times[i] ?? t0));
  const stackData = stacked
    ? d3stack<number[]>()
        .keys(visible.map((_, i) => String(i)))
        .offset(stackOffsetDiverging)(times.map((_, ti) => visible.map((_, si) => (Number.isFinite(values[si]?.[ti]) ? values[si]![ti]! : 0))))
    : null;
  const zone = timeZone ?? formatTimeZone() ?? (utcWhileHydrating ? "UTC" : undefined);
  const clock = wallClock(zone);
  const span = (times[times.length - 1]?.getTime() ?? 0) - (times[0]?.getTime() ?? 0);
  const fmt = formatTick ?? (times.length === 1 ? timeFormat(locale, DAY, zone) : tickFormat(locale, span, zone, clock));
  const xLabels: PlacedLabel[] =
    inside && ordinal && !lone
      ? placeTimeLabels(
          fewDates(times.length).map((i) => ({ key: times[i]!.getTime(), at: Math.round(at(i)), label: fmt(times[i]!) })),
          w,
        )
      : tickAt === "points" || times.length === 1
        ? axisLabelIndexes(
            times.map(fmt),
            ordinal ? slot : w,
            ordinal && !lone ? { start: 0, end: M.right } : { start: w / 2, end: w / 2 + M.right },
            times.map((d) => wallDay(d, clock)),
          ).map((i) => ({ key: times[i]!.getTime(), x: Math.round(at(i)), anchor: "middle", label: fmt(times[i]!) }))
        : times.length
          ? timeLabels(t0, t1, w, w + M.right, (d) => x(d.getTime()), fmt, clock, !formatTick && span > 48 * H)
          : [];
  const step = (times[1]?.getTime() ?? 0) - (times[0]?.getTime() ?? 0);
  const pointFormat =
    formatTime ??
    timeFormat(
      locale,
      step && step < 86_400_000 ? { weekday: "short", ...DAY, ...CLOCK } : span <= 90 * 86_400_000 ? { weekday: "short", ...DAY } : { ...DAY, year: "numeric" },
      zone,
    );
  const last = times.length - 1;
  const headingFormat = (i: number) => {
    const heading = pointFormat(times[i]!);
    if (partial?.ongoing && i === last) return t("chart.soFar", "{heading}, so far", { heading });
    if ((partial?.last && i === last) || (partial?.first && i === 0)) return t("chart.partial", "{heading}, partial", { heading });
    return heading;
  };
  const dashedFirst = !!partial?.first && last >= 1;
  const dashedLast = !!(partial?.last || partial?.ongoing) && last >= 1;
  const cutStart = dashedFirst ? Math.round(at(1)) : -M.left;
  const cutEnd = dashedLast ? Math.round(at(last - 1)) : w + M.right;
  const cleared = !empty && (inside || threshold) ? { mask: `url(#${gid}-clear)` } : {};
  const partialLine = (stroke: React.SVGProps<SVGPathElement>) => {
    if (!dashedFirst && !dashedLast) return <path {...stroke} {...cleared} />;
    return (
      <g {...cleared}>
        <path {...stroke} clipPath={`url(#${gid}-whole)`} />
        <path {...stroke} clipPath={`url(#${gid}-partial)`} strokeDasharray="4 4" data-partial="" />
      </g>
    );
  };
  const lineGen = d3line<number>()
    .defined(Number.isFinite)
    .x((_, i) => Math.round(at(i)))
    .y((v) => y(v))
    .curve(curveMonotoneX);
  const areaGen = d3area<number>()
    .defined(Number.isFinite)
    .x((_, i) => Math.round(at(i)))
    .y0(zero)
    .y1((v) => y(v))
    .curve(curveMonotoneX);
  const stackArea = d3area<SeriesPoint<number[]>>()
    .x((_, i) => Math.round(at(i)))
    .y0((d) => y(d[0]))
    .y1((d) => y(d[1]))
    .curve(curveMonotoneX);
  const stackTop = d3line<SeriesPoint<number[]>>()
    .x((_, i) => Math.round(at(i)))
    .y((d) => y(d[0] < 0 && d[1] <= 0 ? d[0] : d[1]))
    .curve(curveMonotoneX);
  const lonely = (vs: number[]) =>
    vs.flatMap((v, i) => (Number.isFinite(v) && !Number.isFinite(vs[i - 1] ?? NaN) && !Number.isFinite(vs[i + 1] ?? NaN) ? [i] : []));
  const palette = useMemo(
    () =>
      seriesColors(
        series.filter((s) => !s.color).map((s) => s.id),
        false,
        series.flatMap((s) => (s.color ? [s.color] : [])),
      ),
    [series],
  );
  const shape = kind === "line" || series.some((s) => s.dashed) ? "line" : "square";
  const color = (s: TimeSeries) => s.color ?? palette.get(s.id)!;
  const bis = bisector((d: Date) => d.getTime()).center;
  const pointer = useChartPointer(() => setHover(null));
  const onMove = (e: React.PointerEvent<SVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const px = e.clientX - r.left;
    const i = ordinal ? Math.max(0, Math.min(times.length - 1, Math.round(px / slot))) : bis(times, x.invert(px));
    setHover({ i, y: Math.round(e.clientY - r.top + M.top) });
  };

  // Built once per dataset, not on each frame of a tween: it formats every point of every series.
  const table = useMemo(
    () => ({
      columns: [t("timeseriesChart.time", "Time"), ...series.map((s) => s.label)],
      rows: times.map((_, i) => [headingFormat(i), ...series.map((s) => (Number.isFinite(s.points[i]?.v) ? format(s.points[i]!.v) : "–"))]),
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [series, times, formatTime, formatValue, locale, zone, partial?.first, partial?.last, partial?.ongoing],
  );

  const blank = !!state.loading || empty;
  const keys = useChartKeys(blank || state.error ? 0 : times.length);
  const active = blank || !!state.error ? null : (hover?.i ?? keys.index ?? (highlight !== undefined && highlight < times.length ? highlight : null));
  const pointed = active !== null && (hover !== null || keys.index !== null);
  const activeX = active === null ? 0 : Math.round(at(active)) + M.left;
  const clampY = (v: number) => Math.max(0, Math.min(h, v));
  const activeY =
    active === null
      ? 0
      : hover && hover.i === active
        ? hover.y
        : M.top +
          Math.round(
            clampY(
              stacked
                ? Math.min(zero, ...(stackData ?? []).map((layer) => y(layer[active]?.[1] ?? 0)))
                : Math.min(...values.map((sv) => (Number.isFinite(sv[active]) ? y(sv[active]!) : h))),
            ),
          );
  const rowsFor = (i: number) =>
    visible.map((s) => {
      const v = s.points[i]?.v ?? NaN;
      const total = visible.reduce((acc, ss) => acc + Math.abs(Number.isFinite(ss.points[i]?.v) ? ss.points[i]!.v : 0), 0);
      return {
        id: s.id,
        label: s.label,
        color: color(s),
        dotted: s.dashed,
        value: Number.isFinite(v) ? format(v) : "–",
        ...(shares && visible.length > 1 && total && Number.isFinite(v) ? { share: formatPercent(Math.round((Math.abs(v) / total) * 100) / 100, 0) } : {}),
      } as { id: string; label: ReactNode; color: string; value: ReactNode; share?: ReactNode | undefined; dotted?: boolean | undefined };
    });

  const limitY = threshold && !empty ? Math.round(y(threshold.value)) : -1;
  const limitAt = limitY >= 0 && limitY <= h ? limitY : null;

  return (
    <div ref={ref} className={cn("min-w-0", className)}>
      <ChartFrame
        label={ariaLabel}
        height={height}
        table={table}
        view={view}
        state={{
          ...state,
          empty,
          ...(allHidden && !state.empty ? { emptyText: t("chart.allHidden", "Every series is hidden. Choose one in the legend to show it.") } : {}),
        }}
        legend={
          !hideLegend && series.length > 1 ? (
            <Legend
              items={series.map((s) => ({ id: s.id, label: s.label, color: color(s), dotted: s.dashed }))}
              hidden={hidden}
              shape={shape}
              onToggle={(id) => {
                const n = new Set(hidden);
                if (n.has(id)) n.delete(id);
                else n.add(id);
                setHidden(n);
              }}
              onHover={setFocus}
            />
          ) : undefined
        }
      >
        <div ref={box} role="group" aria-label={ariaLabel} {...keys.props} className={cn("absolute inset-0 rounded-cell focus-ring", CHART_TOUCH)}>
          {size.width > 0 && (
            <svg width={size.width} height={height} viewBox={`0 0 ${size.width} ${height}`} className="block overflow-visible" role="presentation">
              <defs>
                <clipPath id={`${gid}-plot`}>
                  <rect x={-M.left - 4} y={-4} width={w + M.left + 8} height={h + 8} />
                </clipPath>
                {pointed && (
                  <mask id={`${gid}-read`} maskUnits="userSpaceOnUse" x={-M.left - 4} y={-M.top} width={size.width + 8} height={height}>
                    <rect x={-M.left - 4} y={-M.top} width={activeX + 4} height={height} fill="white" />
                    <rect x={activeX - M.left} y={-M.top} width={Math.max(0, size.width - activeX + 4)} height={height} fill="white" fillOpacity={0.35} />
                  </mask>
                )}
                {"mask" in cleared && (
                  <mask id={`${gid}-clear`} maskUnits="userSpaceOnUse" x={-4} y={-M.top} width={size.width + 8} height={height}>
                    <rect x={-4} y={-M.top} width={size.width + 8} height={height} fill="white" />
                    <use href={`#${gid}-written`} {...CLEAR} />
                  </mask>
                )}
                {(dashedFirst || dashedLast) && (
                  <>
                    <clipPath id={`${gid}-whole`}>
                      <rect x={cutStart} y={-M.top} width={Math.max(0, cutEnd - cutStart)} height={height} />
                    </clipPath>
                    <clipPath id={`${gid}-partial`}>
                      {dashedFirst && <rect x={-M.left} y={-M.top} width={cutStart + M.left} height={height} />}
                      {dashedLast && <rect x={cutEnd} y={-M.top} width={w + M.right - cutEnd} height={height} />}
                    </clipPath>
                  </>
                )}
                {visible.map((s, si) => (
                  <linearGradient key={si} id={`${gid}-s${si}`} x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stopColor={color(s)} className="chart-fill-top chart-color-motion" />
                    <stop offset="100%" stopColor={color(s)} stopOpacity={0} className="chart-color-motion" />
                  </linearGradient>
                ))}
              </defs>
              <g transform={`translate(${M.left},${M.top})`}>
                {yTicks.map((tick) => (
                  <g key={tick} transform={`translate(0,${Math.round(y(tick)) + 0.5})`} opacity={inView(tick) ? 1 : 0} className="opacity-motion">
                    {tick !== 0 && <line x2={w} {...AXIS.grid} />}
                    {!inside && (
                      <text x={w + 12} dy="0.32em" {...AXIS.label}>
                        {axisLabel(tick)}
                      </text>
                    )}
                  </g>
                ))}
                <line x2={w} y1={zero + 0.5} y2={zero + 0.5} {...AXIS.baseline} />
                {xLabels.map((l) => (
                  <text key={l.key} x={l.x} y={h + 20} textAnchor={l.anchor} {...AXIS.label}>
                    {l.label}
                  </text>
                ))}
                <g clipPath={`url(#${gid}-plot)`} {...(pointed ? { mask: `url(#${gid}-read)` } : {})}>
                  {empty
                    ? null
                    : stacked && stackData
                      ? stackData.map((layer, li) => {
                          const s = visible[li]!;
                          return (
                            <g key={s.id} opacity={focus && focus !== s.id ? 0.3 : 1} className="opacity-motion">
                              <path d={stackArea(layer) ?? ""} fill={color(s)} className="chart-stack-fill" />
                              {partialLine({
                                d: stackTop(layer) ?? "",
                                fill: "none",
                                stroke: color(s),
                                strokeWidth: 1.5,
                                strokeLinejoin: "round",
                                strokeLinecap: "round",
                              })}
                            </g>
                          );
                        })
                      : visible.map((s, si) => (
                          <g key={si} opacity={focus && focus !== s.id ? 0.3 : 1} className="opacity-motion chart-color-motion">
                            {kind === "area" && !s.dashed && <path d={areaGen(values[si] ?? []) ?? ""} fill={`url(#${gid}-s${si})`} />}
                            {s.dashed ? (
                              <path d={lineGen(values[si] ?? []) ?? ""} fill="none" stroke={color(s)} {...DOTS} {...cleared} data-compare="" />
                            ) : (
                              partialLine({
                                d: lineGen(values[si] ?? []) ?? "",
                                fill: "none",
                                stroke: color(s),
                                strokeWidth: 2,
                                strokeLinejoin: "round",
                                strokeLinecap: "round",
                              })
                            )}
                            {lonely(values[si] ?? []).map((i) => (
                              <circle key={i} data-point="" cx={Math.round(at(i))} cy={y(values[si]![i]!)} r={2.5} fill={color(s)} />
                            ))}
                          </g>
                        ))}
                </g>
                {limitAt !== null && <line x2={w} y1={limitAt + 0.5} y2={limitAt + 0.5} stroke="currentColor" strokeWidth={1} data-threshold="" />}
                {"mask" in cleared && (
                  <g fill="currentColor">
                    <g id={`${gid}-written`}>
                      {inside &&
                        yTicks.map(
                          (tick) =>
                            tick !== 0 && (
                              <text
                                key={tick}
                                y={Math.round(y(tick)) - 6}
                                opacity={inView(tick) ? 1 : 0}
                                className="opacity-motion"
                                {...AXIS.label}
                                fill="inherit"
                              >
                                {axisLabel(tick)}
                              </text>
                            ),
                        )}
                      {threshold && limitAt !== null && (
                        <text x={inside ? w : 0} y={limitAt - 6} textAnchor={inside ? "end" : "start"} {...AXIS.label} fill="inherit">
                          {threshold.label}
                        </text>
                      )}
                    </g>
                  </g>
                )}
                {active === null && !stacked && !blank && (
                  <g aria-hidden data-latest="">
                    {visible.map((s, si) => {
                      const end = (values[si] ?? []).findLastIndex(Number.isFinite);
                      if (s.dashed || end < 1) return null;
                      const spot = { cx: Math.round(at(end)), cy: clampY(y(values[si]![end]!)) };
                      return (
                        <g key={s.id} opacity={focus && focus !== s.id ? 0.3 : 1} className="opacity-motion">
                          <circle {...spot} r={4} fill={color(s)} stroke={ground} strokeWidth={2} />
                        </g>
                      );
                    })}
                  </g>
                )}
                {active !== null && (
                  <g aria-hidden>
                    <line x1={activeX - M.left + 0.5} x2={activeX - M.left + 0.5} y2={h} {...AXIS.grid} stroke="var(--k-line-strong)" />
                    {!stacked &&
                      // The comparison first, so where two points meet, the period one reads stands on top.
                      [...visible.entries()]
                        .sort(([, a], [, b]) => Number(!!b.dashed) - Number(!!a.dashed))
                        .map(([si, s]) =>
                          Number.isFinite(values[si]?.[active]) ? (
                            <circle
                              key={s.id}
                              cx={activeX - M.left}
                              cy={clampY(y(values[si]![active]!))}
                              r={s.dashed ? 3.5 : 4.5}
                              fill={color(s)}
                              stroke={ground}
                              strokeWidth={2}
                            />
                          ) : null,
                        )}
                  </g>
                )}
                <rect width={w} height={h} fill="transparent" {...pointer(onMove)} />
              </g>
            </svg>
          )}
          {active !== null && times[active] && (
            <ChartTooltip x={activeX} y={activeY} width={size.width} visible over heading={headingFormat(active)} rows={rowsFor(active)} shape={shape} />
          )}
          <ChartLive>
            {keys.index !== null && active !== null && times[keys.index] ? liveLine(headingFormat(keys.index), rowsFor(keys.index), t) : null}
          </ChartLive>
        </div>
      </ChartFrame>
    </div>
  );
});
TimeseriesChart.displayName = "TimeseriesChart";
