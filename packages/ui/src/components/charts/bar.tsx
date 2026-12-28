import { forwardRef, useState } from "react";
import { scaleBand } from "d3-scale";
import { radius } from "@logicplanes/kaeso-tokens";
import { scaleLinear } from "./linear-scale.js";
import { cn } from "../../utils/cn.js";
import { useCompact } from "../../hooks/use-compact.js";
import { useUiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import {
  AXIS,
  axisText,
  axisLabelIndexes,
  type AxisDate,
  ChartFrame,
  ChartLive,
  ChartTooltip,
  labelWidth,
  Legend,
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
import { axisRoom, finite, fitLabel, hasPoints, valueAxis } from "./domain.js";
import { edgeColor } from "./marks.js";
import { wholeShares } from "./shares.js";

export const KAESO_BAR_CHART_VARIANTS = {
  layout: {
    grouped: { classes: "", description: "Bars side by side per category (default)" },
    stacked: { classes: "", description: "Bars stacked per category" },
    horizontal: { classes: "", description: "Horizontal bars for rankings" },
  },
} as const;
export const KAESO_BAR_CHART_DEFAULT_VARIANTS = { layout: "grouped" } as const;

export interface BarSeries {
  id: string;
  label: string;
  values: number[];
  color?: string | undefined;
}

export interface BarChartProps extends ChartState {
  categories: string[];
  series: BarSeries[];
  layout?: keyof typeof KAESO_BAR_CHART_VARIANTS.layout | undefined;
  height?: number | undefined;
  formatValue?: ((v: number) => string) | undefined;
  highlight?: number | undefined;
  /** The one bar the chart is about, such as the day chosen: the others stand in grey around it. */
  emphasized?: number | undefined;
  /** The words under the bars where they differ from the categories; an empty one leaves its bar without. */
  axisLabels?: string[] | undefined;
  dates?: readonly AxisDate[] | undefined;
  shares?: boolean | undefined;
  /** `inside` writes the values on their lines and lets the plot take the whole width: the default on a phone, `beside` elsewhere. Not for horizontal bars. */
  axis?: "beside" | "inside" | undefined;
  /** Shows the chart or its table as the page says, in place of the chart's own View as table. */
  view?: "chart" | "table" | undefined;
  hideLegend?: boolean | undefined;
  partial?: { first?: boolean | undefined; last?: boolean | undefined; ongoing?: boolean | undefined } | undefined;
  "aria-label": string;
  className?: string | undefined;
}

const GAP = 2;
const PAD = 8;
const CATEGORY_FONT = 13;
const CORNER = /* @__PURE__ */ parseFloat(radius.bar);

type Span = { from: number; to: number };
type Piece = Span & { cross: number; outer: boolean };

function stackSpans(values: number[], at: (n: number) => number, gap: number): (Span | null)[] {
  const spans: (Span | null)[] = values.map(() => null);
  for (const sign of [1, -1]) {
    let acc = 0;
    const idx = values.map((v, i) => (Number.isFinite(v) && v * sign > 0 ? i : -1)).filter((i) => i >= 0);
    const raw = idx.map((i) => {
      const a = at(acc);
      acc += values[i]!;
      return { i, a, b: at(acc) };
    });
    const len = raw.map((r, k) => Math.abs(r.b - r.a) - (k > 0 ? gap : 0));
    let debt = 0;
    len.forEach((l, k) => {
      if (l < 2) {
        debt += 2 - l;
        len[k] = 2;
      }
    });
    if (debt > 0) {
      const big = len.indexOf(Math.max(...len));
      if (big >= 0) len[big] = Math.max(2, len[big]! - debt);
    }
    const dir = raw.length ? Math.sign(raw[raw.length - 1]!.b - raw[0]!.a) || 1 : 1;
    let edge = raw[0]?.a ?? 0;
    raw.forEach((r, k) => {
      const start = k > 0 ? edge + dir * gap : edge;
      const end = start + dir * len[k]!;
      spans[r.i] = { from: start, to: end };
      edge = end;
    });
  }
  return spans;
}

type Round = "top" | "bottom" | "left" | "right" | "none";

function barPath(x: number, y: number, w: number, h: number, r: number, round: Round) {
  if (w <= 0 || h <= 0) return "";
  const rr = Math.min(r, round === "left" || round === "right" ? h / 2 : w / 2, round === "left" || round === "right" ? w : h);
  if (rr <= 0 || round === "none") return `M${x} ${y}h${w}v${h}h${-w}z`;
  const X = x + w;
  const Y = y + h;
  switch (round) {
    case "top":
      return `M${x} ${Y}V${y + rr}Q${x} ${y} ${x + rr} ${y}H${X - rr}Q${X} ${y} ${X} ${y + rr}V${Y}z`;
    case "bottom":
      return `M${x} ${y}V${Y - rr}Q${x} ${Y} ${x + rr} ${Y}H${X - rr}Q${X} ${Y} ${X} ${Y - rr}V${y}z`;
    case "right":
      return `M${x} ${y}H${X - rr}Q${X} ${y} ${X} ${y + rr}V${Y - rr}Q${X} ${Y} ${X - rr} ${Y}H${x}z`;
    case "left":
      return `M${X} ${y}H${x + rr}Q${x} ${y} ${x} ${y + rr}V${Y - rr}Q${x} ${Y} ${x + rr} ${Y}H${X}z`;
  }
}

export const BarChart = forwardRef<HTMLDivElement, BarChartProps>(function BarChart(
  {
    categories,
    series,
    layout = "grouped",
    height = 240,
    formatValue,
    highlight,
    emphasized,
    axisLabels,
    dates,
    shares = true,
    axis: axisAt,
    view,
    hideLegend,
    partial,
    className,
    "aria-label": ariaLabel,
    ...state
  },
  ref,
) {
  const t = useUiText();
  const formatters = useFormatters();
  const { formatNumber, formatTokens } = formatters;
  const format = formatValue ?? ((v: number) => formatNumber(v));
  const write = (v: number) => (Number.isFinite(v) ? format(v) : "–");
  const [box, size] = useSize<HTMLDivElement>();
  const [hover, setHover] = useState<{ i: number; y: number } | null>(null);
  const pointer = useChartPointer(() => setHover(null));
  const [focus, setFocus] = useState<string | null>(null);
  const [hidden, setHidden] = useState<Set<string>>(new Set());
  const horizontal = layout === "horizontal";
  const stacked = layout === "stacked";
  const phone = useCompact();
  const inside = (axisAt ?? (phone ? "inside" : "beside")) === "inside" && !horizontal;
  const top = inside ? INSIDE_TOP : PLOT.top;
  const shown = series.filter((s) => !hidden.has(s.id));
  const flat = shown.flatMap((s) => categories.map((_, ci) => s.values[ci] ?? NaN));
  const allHidden = series.length > 0 && shown.length === 0;
  const empty = state.empty ?? (allHidden || categories.length === 0 || !hasPoints(flat));
  const sums = (sign: number) =>
    categories.map((_, ci) => shown.reduce((a, s) => a + (Number.isFinite(s.values[ci]) && (s.values[ci] ?? 0) * sign > 0 ? s.values[ci]! : 0), 0));
  const lengths = stacked ? [...sums(1), ...sums(-1)] : flat;
  const axisLabel = tickLabel(formatValue ?? formatTokens);
  // Across there is no axis, every bar has its value beside it: the longest takes the whole room.
  const {
    lo: niceLo,
    hi: niceHi,
    ticks: lines,
  } = horizontal
    ? { lo: Math.min(0, ...finite(lengths)), hi: Math.max(0, ...finite(lengths)), ticks: [] }
    : valueAxis(lengths, axisLabel, height - top - PLOT.bottom);
  const drawn = useTweened([...flat.map((v) => (Number.isFinite(v) ? v : 0)), niceLo, niceHi], !!state.loading);
  const lo = drawn[drawn.length - 2] ?? niceLo;
  const hi = drawn[drawn.length - 1] ?? niceHi;
  const vals = shown.map((_, si) => categories.map((_, ci) => drawn[si * categories.length + ci] ?? 0));
  const palette = seriesColors(
    series.filter((s) => !s.color).map((s) => s.id),
    false,
    series.flatMap((s) => (s.color ? [s.color] : [])),
  );
  const color = (s: BarSeries, ci?: number) =>
    emphasized !== undefined && ci !== undefined && ci !== emphasized ? "var(--k-text-disabled)" : (s.color ?? palette.get(s.id)!);
  // Written among the bars, a value would stand on them: only the outer lines, over the highest and under the lowest, keep theirs.
  const ticks = empty || horizontal ? [] : inside ? [...new Set([lines[0]!, 0, lines.at(-1)!])] : lines;
  const total = (ci: number) => {
    const known = finite(shown.map((s) => s.values[ci] ?? NaN));
    return known.length ? known.reduce((a, n) => a + n, 0) : NaN;
  };
  const valueLabel = (ci: number, si = 0) => write(stacked ? total(ci) : (shown[si]?.values[ci] ?? NaN));
  const widestCategory = Math.max(0, ...categories.map((c) => labelWidth(c))) * (CATEGORY_FONT / AXIS.label.fontSize);
  const cap = size.width ? size.width * 0.4 : Infinity;
  const M = horizontal
    ? {
        top: 0,
        right: axisRoom(
          categories.flatMap((_, ci) => (stacked ? [valueLabel(ci)] : shown.map((_, si) => valueLabel(ci, si)))),
          { gap: 10, min: 40, max: cap },
        ),
        bottom: 0,
        left: Math.ceil(Math.min(160, cap, Math.max(48, widestCategory + 12 + 4))),
      }
    : { top, right: inside ? 0 : axisRoom(ticks.map(axisLabel), { max: cap }), bottom: PLOT.bottom, left: 0 };
  const w = Math.max(0, size.width - M.left - M.right);
  const h = Math.max(0, height - M.top - M.bottom);
  // By place, not by name: two categories may have the same one.
  const places = categories.map((_, ci) => ci);
  const band = scaleBand<number>()
    .domain(places)
    .range(horizontal ? [0, h] : [0, w])
    .paddingInner(0.24)
    .paddingOuter(0.12);
  const scale = scaleLinear([lo, hi === lo ? lo + 1 : hi], horizontal ? [0, w] : [h, 0]);
  const v = (n: number) => {
    const p = scale(n);
    return horizontal ? Math.max(0, Math.min(w, p)) : Math.max(0, Math.min(h, p));
  };
  const zero = Math.round(v(0));
  const across = stacked ? 1 : Math.max(1, shown.length);
  const between = band.bandwidth() < across * 12 ? 1 : 4;
  const barW = Math.max(1, Math.min(horizontal || across > 1 ? 20 : 32, Math.floor((band.bandwidth() - (across - 1) * between) / across)));
  const groupW = across * barW + (across - 1) * between;
  const centerOf = (ci: number) => Math.round(band(ci) ?? 0) + band.bandwidth() / 2;
  const labelled = new Set(
    horizontal
      ? []
      : axisLabelIndexes(
          categories.map((c, ci) => axisLabels?.[ci] ?? c),
          band.step(),
          { start: M.left + centerOf(0), end: w - centerOf(categories.length - 1) + M.right },
          dates,
        ),
  );
  const lastCategory = categories.length - 1;
  const isPartial = (ci: number) => (!!(partial?.last || partial?.ongoing) && ci === lastCategory) || (!!partial?.first && ci === 0);
  const heading = (ci: number) => {
    const name = categories[ci] ?? "";
    if (partial?.ongoing && ci === lastCategory) return t("chart.soFar", "{heading}, so far", { heading: name });
    return isPartial(ci) ? t("chart.partial", "{heading}, partial", { heading: name }) : name;
  };
  const table = {
    columns: [t("barChart.category", "Category"), ...series.map((s) => s.label)],
    rows: categories.map((_, ci) => [heading(ci), ...series.map((s) => write(s.values[ci] ?? NaN))]),
  };
  const quiet = !!state.loading || empty || !!state.error;
  const keys = useChartKeys(quiet ? 0 : categories.length, horizontal ? { vertical: true, start: 0 } : {});
  const active = quiet ? null : (hover?.i ?? keys.index ?? (highlight !== undefined && highlight < categories.length ? highlight : null));
  /** Every bar from where it begins to where it ends along the values; the outermost of a stack has the round corners. */
  const pieces = categories.map((_, ci): (Piece | null)[] => {
    const own = vals.map((sv) => sv[ci] ?? 0);
    const start = Math.round(centerOf(ci) - groupW / 2);
    const spans = stacked
      ? stackSpans(own, v, GAP)
      : own.map((value) => {
          if (!value) return null;
          return { from: zero, to: value > 0 === horizontal ? Math.max(zero + 2, v(value)) : Math.min(zero - 2, v(value)) };
        });
    const last = (dir: number) => spans.findLastIndex((sp) => sp && Math.sign(sp.to - sp.from) === dir);
    return spans.map(
      (sp, si) => sp && { ...sp, cross: start + (stacked ? 0 : si * (barW + between)), outer: !stacked || si === last(Math.sign(sp.to - sp.from)) },
    );
  });
  const reach = (ci: number) => [zero, ...(pieces[ci] ?? []).flatMap((p) => (p ? [p.from, p.to] : []))];
  const barEnd = (ci: number) => Math.max(...reach(ci));
  const barTop = (ci: number) => Math.min(...reach(ci));
  const anchor = (ci: number) => {
    if (horizontal) {
      const rowTop = M.top + Math.round(centerOf(ci) - groupW / 2 - PAD);
      const widestValue = Math.max(0, ...(stacked ? [valueLabel(ci)] : shown.map((_, si) => valueLabel(ci, si))).map(labelWidth));
      return { x: M.left + Math.round(barEnd(ci) + 10 + widestValue), y: rowTop + 24 };
    }
    const lit = Math.min(band.step(), groupW + PAD * 2);
    const center = M.left + centerOf(ci);
    return {
      x: Math.round(center + lit / 2) - 8,
      xLeft: Math.round(center - lit / 2) + 8,
      y: hover && hover.i === ci ? hover.y : M.top + Math.round(barTop(ci)),
    };
  };
  const rowsFor = (ci: number) => {
    const own = shown.map((s) => s.values[ci] ?? NaN);
    const parts = own.map((n) => (Number.isFinite(n) ? Math.abs(n) : 0));
    const share = shares && shown.length > 1 && parts.some(Boolean) ? wholeShares(parts, formatters) : [];
    return shown.map((s, si) => ({
      id: s.id,
      label: s.label,
      color: color(s, ci),
      value: write(own[si]!),
      ...(share.length && Number.isFinite(own[si]) ? { share: share[si] } : {}),
    }));
  };
  const toggle = (id: string) => {
    const next = new Set(hidden);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    setHidden(next);
  };
  /** Inside its own edges, or a line around it would make it wider than the bars beside it. */
  const shape = ({ from, to, cross, outer }: Piece, line = 0) => {
    const along = Math.min(from, to) + line / 2;
    const length = Math.abs(to - from) - line;
    const corner = CORNER - line / 2;
    return horizontal
      ? barPath(along, cross + line / 2, length, barW - line, corner, !outer ? "none" : to > from ? "right" : "left")
      : barPath(cross + line / 2, along, barW - line, length, corner, !outer ? "none" : to < from ? "top" : "bottom");
  };
  /** What a period still counting has so far: a stack as one, up and down from the baseline, which closes it. */
  const outlines = (ci: number): Piece[] => {
    if (!isPartial(ci)) return [];
    if (!stacked) return pieces[ci]!.filter((p) => p !== null);
    const cross = Math.round(centerOf(ci) - groupW / 2);
    return [barTop(ci), barEnd(ci)].flatMap((to) => (to === zero ? [] : [{ from: zero, to, cross, outer: true }]));
  };
  /** A row whose name and value are both written in full has nothing left to tell. */
  const told = (ci: number) => horizontal && shown.length === 1 && !isPartial(ci) && fitLabel(categories[ci]!, M.left - 16, CATEGORY_FONT) === categories[ci];
  const sum = (ci: number) => (stacked && shares && shown.length > 1 ? write(total(ci)) : undefined);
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
              items={series.map((s) => ({ id: s.id, label: s.label, color: color(s) }))}
              hidden={hidden}
              onToggle={toggle}
              onHover={setFocus}
              unfinished={
                !partial?.first && !partial?.last && !partial?.ongoing
                  ? undefined
                  : partial.ongoing
                    ? t("chart.counting", "Still counting")
                    : t("chart.cut", "Not a whole period")
              }
            />
          ) : undefined
        }
      >
        <div ref={box} role="group" aria-label={ariaLabel} {...keys.props} className={cn("absolute inset-0 rounded-cell focus-ring", CHART_TOUCH)}>
          {size.width > 0 && (
            <svg width={size.width} height={height} viewBox={`0 0 ${size.width} ${height}`} className="block overflow-visible" role="presentation">
              <g transform={`translate(${M.left},${M.top})`}>
                {!horizontal &&
                  ticks.map((tick) => (
                    <g key={tick} transform={`translate(0,${Math.round(v(tick)) + 0.5})`}>
                      {tick !== 0 && <line x2={w} {...AXIS.grid} />}
                      {!inside && (
                        <text x={w + 12} dy="0.32em" {...AXIS.label}>
                          {axisLabel(tick)}
                        </text>
                      )}
                    </g>
                  ))}
                {!empty &&
                  categories.map((c, ci) => {
                    const center = centerOf(ci);
                    const lit = horizontal ? groupW + PAD * 2 : Math.min(band.step(), groupW + PAD * 2);
                    const edge = Math.round(center - lit / 2);
                    return (
                      <g key={ci}>
                        <rect
                          aria-hidden
                          className="opacity-motion"
                          opacity={active === ci ? 1 : 0}
                          fill="currentColor"
                          fillOpacity={0.08}
                          rx={parseFloat(radius.well)}
                          {...(horizontal ? { x: -M.left, y: edge, width: size.width, height: lit } : { x: edge, y: 0, width: lit, height: h })}
                        />
                        {shown.map((s, si) => {
                          const piece = pieces[ci]?.[si];
                          if (!piece || !Number.isFinite(s.values[ci] ?? NaN)) return null;
                          const line = isPartial(ci) || barW < 4 ? undefined : edgeColor(color(s, ci));
                          return (
                            <path
                              key={s.id}
                              d={shape(piece, line ? 1 : 0)}
                              fill={color(s, ci)}
                              stroke={line}
                              className="opacity-motion"
                              opacity={focus && focus !== s.id ? 0.3 : 1}
                              {...(isPartial(ci) ? { fillOpacity: 0.32, "data-partial": "" } : {})}
                            />
                          );
                        })}
                        {outlines(ci).map((p, i) => (
                          <path key={i} d={shape(p, 1).replace("z", "")} fill="none" stroke="currentColor" strokeDasharray="3 3" data-outline="" />
                        ))}
                        {horizontal && (
                          <>
                            <text x={-12} y={center} dy="0.32em" textAnchor="end" fill="currentColor" fontSize={CATEGORY_FONT} fontWeight={500}>
                              {fitLabel(c, M.left - 16, CATEGORY_FONT)}
                            </text>
                            {(stacked ? [0] : shown.map((_, si) => si)).map((si) => {
                              const below = (stacked ? total(ci) : (shown[si]?.values[ci] ?? NaN)) < 0;
                              const end = stacked ? (below ? barTop(ci) : barEnd(ci)) : (pieces[ci]?.[si]?.to ?? zero);
                              return (
                                <text
                                  key={si}
                                  x={Math.round(end) + (below ? -10 : 10)}
                                  y={stacked ? center : Math.round(center - groupW / 2 + si * (barW + between) + barW / 2)}
                                  dy="0.32em"
                                  textAnchor={below ? "end" : "start"}
                                  {...AXIS.label}
                                >
                                  {valueLabel(ci, si)}
                                </text>
                              );
                            })}
                          </>
                        )}
                      </g>
                    );
                  })}
                {inside &&
                  ticks.map(
                    (tick) =>
                      tick !== 0 && (
                        <text key={tick} y={Math.round(v(tick)) - 6} {...AXIS.label}>
                          {axisLabel(tick)}
                        </text>
                      ),
                  )}
                {!horizontal &&
                  categories.map((c, ci) =>
                    labelled.has(ci) ? (
                      <text key={ci} x={centerOf(ci)} y={h + 20} textAnchor="middle" {...axisText(axisLabels?.[ci] ?? c)}>
                        {axisLabels?.[ci] ?? c}
                      </text>
                    ) : null,
                  )}
                {horizontal ? (
                  !empty && lo < 0 && <line x1={zero + 0.5} x2={zero + 0.5} y2={h} {...AXIS.baseline} />
                ) : (
                  <line x2={w} y1={zero + 0.5} y2={zero + 0.5} {...AXIS.baseline} />
                )}
                {!empty &&
                  places.map((ci) => {
                    const from = Math.round(centerOf(ci) - band.step() / 2);
                    return (
                      <rect
                        key={ci}
                        {...(horizontal ? { x: -M.left, y: from, width: size.width, height: band.step() } : { x: from, y: -M.top, width: band.step(), height })}
                        fill="transparent"
                        {...pointer((e) => {
                          if (quiet) return;
                          const r = (e.currentTarget.ownerSVGElement ?? e.currentTarget).getBoundingClientRect();
                          setHover({ i: ci, y: Math.round(e.clientY - r.top) });
                        })}
                      />
                    );
                  })}
              </g>
            </svg>
          )}
          {active !== null && size.width > 0 && !told(active) && (
            <ChartTooltip
              {...anchor(active)}
              width={size.width}
              visible
              over={!horizontal}
              heading={heading(active)}
              total={sum(active)}
              rows={rowsFor(active)}
            />
          )}
          <ChartLive>
            {keys.index !== null && !quiet
              ? liveLine(
                  heading(keys.index),
                  [...rowsFor(keys.index), ...(sum(keys.index) === undefined ? [] : [{ label: t("chart.total", "Total"), value: sum(keys.index) }])],
                  t,
                )
              : null}
          </ChartLive>
        </div>
      </ChartFrame>
    </div>
  );
});
BarChart.displayName = "BarChart";
