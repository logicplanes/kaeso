import { forwardRef, useId, useState } from "react";
import { area as d3area, curveMonotoneX, line as d3line } from "d3-shape";
import { max as d3max, min as d3min } from "d3-array";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";
import { CHART_TOUCH, ChartLive, useChartKeys, useChartPointer } from "./pointing.js";
import { ChartTooltip, useSize } from "./tooltip.js";

function linear(d0: number, d1: number, r0: number, r1: number): (v: number) => number {
  const span = d1 - d0;
  return (v) => {
    const t = span ? (v - d0) / span : Number.isNaN(span) ? NaN : 0.5;
    return r0 * (1 - t) + r1 * t;
  };
}

export const KAESO_SPARKLINE_VARIANTS = {
  size: { md: { classes: "w-80 h-24", description: "80×24 inline (default)" } },
} as const;
export const KAESO_SPARKLINE_DEFAULT_VARIANTS = { size: "md" } as const;

/** Up to this height it stands in a row of text: a thinner line alone, where a fill under it would only be a haze. */
const ROW = 32;

export const Sparkline = forwardRef<
  SVGSVGElement,
  {
    values: number[];
    color?: string | undefined;
    fluid?: boolean | undefined;
    height?: number | undefined;
    labels?: string[] | undefined;
    seriesLabel?: string | undefined;
    formatValue?: ((v: number) => string) | undefined;
    /** Starts the scale at zero, for a rate: its lowest value would make a mountain of 47% to 49%. */
    fromZero?: boolean | undefined;
    /** Marks the newest value as not whole: `ongoing` while it still counts, such as today, `last` where its time was cut short. */
    partial?: { last?: boolean | undefined; ongoing?: boolean | undefined } | undefined;
    "aria-label": string;
    className?: string | undefined;
  }
>(function Sparkline(
  { values, color = "var(--k-viz-1)", fluid, height, labels, seriesLabel, formatValue = String, fromZero, partial, className, "aria-label": ariaLabel },
  ref,
) {
  const t = useUiText();
  const gid = useId().replace(/:/g, "");
  const [box, size] = useSize<HTMLSpanElement>();
  const [hover, setHover] = useState<number | null>(null);
  const pointer = useChartPointer(() => setHover(null));
  const keys = useChartKeys(values.length);
  const at = hover !== null && hover < values.length ? hover : keys.index;
  const W = fluid ? 240 : 80;
  const H = fluid ? (height ?? ROW) : 24;
  const low = H <= ROW;
  const last = values.length - 1;
  const points = values.filter(Number.isFinite);
  // At full width it ends on the edges of what it stands under, and only the newest point's dot reaches over.
  const [start, end] = fluid ? [0, W] : [2, W - 4];
  const x = last > 0 ? linear(0, last, start, end) : () => end;
  const lo = d3min(fromZero ? [0, ...points] : points) ?? 0;
  const hi = d3max(points) ?? 0;
  const nothing = hi === 0 && lo === 0;
  const y = hi === lo ? () => H / 2 : linear(lo, hi, H - 3, 3);
  const line =
    d3line<number>()
      .defined(Number.isFinite)
      .x((_, i) => x(i))
      .y((v) => y(v))
      .curve(curveMonotoneX)(values) ?? "";
  const area = d3area<number>()
    .defined(Number.isFinite)
    .x((_, i) => x(i))
    .y0(H)
    .y1((v) => y(v))
    .curve(curveMonotoneX);
  const newest = values.findLastIndex(Number.isFinite);
  // The way to a value that isn't whole: the path's last piece, where there is a value on both of its ends.
  const cut = (partial?.last || partial?.ongoing) && Number.isFinite(values[last]) && Number.isFinite(values[last - 1]) ? line.search(/[CL][^CL]*$/) : -1;
  const stroke = {
    fill: "none",
    stroke: color,
    strokeWidth: low ? 1.5 : 2,
    strokeLinejoin: "round",
    strokeLinecap: "round",
    vectorEffect: "non-scaling-stroke",
  } as const;
  const dot = (i: number, width: number) => <path {...stroke} d={`M${x(i)} ${y(values[i]!)}h0`} strokeWidth={width} />;
  const known = at !== null && Number.isFinite(values[at]);
  const art = (
    <svg
      ref={ref}
      width={fluid ? "100%" : W}
      height={H}
      viewBox={`0 0 ${W} ${H}`}
      {...(fluid ? { preserveAspectRatio: "none" } : {})}
      {...(labels ? { "aria-hidden": true } : { role: "img", "aria-label": ariaLabel })}
      className={cn("block shrink-0 overflow-visible", className)}
    >
      {at !== null && (
        <line data-crosshair="" x1={x(at)} x2={x(at)} y1={0} y2={H} stroke="var(--k-line-strong)" strokeWidth={1} vectorEffect="non-scaling-stroke" />
      )}
      {nothing ? (
        <line {...stroke} x1={start} x2={end} y1={H / 2} y2={H / 2} stroke="var(--k-line-strong)" />
      ) : (
        <>
          {!low && points.length > 1 && (
            <>
              <defs>
                <linearGradient id={gid} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor={color} className="chart-fill-top" />
                  <stop offset="100%" stopColor={color} stopOpacity={0} />
                </linearGradient>
              </defs>
              <path d={area(values) ?? ""} fill={`url(#${gid})`} data-area="" />
            </>
          )}
          {points.length > 1 && <path {...stroke} d={cut < 0 ? line : line.slice(0, cut)} data-line="" />}
          {cut >= 0 && (
            <path {...stroke} d={`M${x(last - 1)},${y(values[last - 1]!)}${line.slice(cut)}`} strokeDasharray={low ? "2 3" : "4 4"} data-partial="" />
          )}
          {at === null && <g data-dot="">{dot(newest, low ? 5 : 7)}</g>}
        </>
      )}
      {known && dot(at, low ? 6 : 8)}
    </svg>
  );
  if (!labels) return art;
  const day = labels[at ?? last] ?? "";
  const heading =
    at !== last
      ? day
      : partial?.ongoing
        ? t("chart.soFar", "{heading}, so far", { heading: day })
        : partial?.last
          ? t("chart.partial", "{heading}, partial", { heading: day })
          : day;
  const value = known ? formatValue(values[at]!) : "–";
  return (
    <span
      ref={box}
      role="group"
      aria-label={ariaLabel}
      {...keys.props}
      {...pointer<HTMLSpanElement>((e) => {
        const r = e.currentTarget.getBoundingClientRect();
        const along = r.width ? ((e.clientX - r.left) / r.width) * W : start;
        if (values.length) setHover(Math.max(0, Math.min(last, Math.round(((along - start) / (end - start)) * last))));
      })}
      className={cn("relative block rounded-cell focus-ring", fluid ? "w-full" : "w-80", CHART_TOUCH)}
    >
      {art}
      {at !== null && (
        <ChartTooltip
          over="clear"
          visible
          x={(x(at) / W) * size.width}
          y={0}
          width={size.width}
          shape="none"
          {...(seriesLabel ? { heading } : {})}
          rows={[{ id: "v", label: seriesLabel ?? heading, color, value }]}
        />
      )}
      <ChartLive>{at !== null && t("chart.liveLine", "{heading}: {values}", { heading, values: value })}</ChartLive>
    </span>
  );
});
Sparkline.displayName = "Sparkline";
