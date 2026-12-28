import { forwardRef, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { observeResize } from "../../utils/observe-resize.js";
import { edgeColor } from "./marks.js";

export function useSize<T extends HTMLElement>(): [(el: T | null) => void, { width: number; height: number }] {
  const [el, setEl] = useState<T | null>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    if (!el) return;
    const set = () => setSize({ width: Math.round(el.clientWidth), height: Math.round(el.clientHeight) });
    set();
    return observeResize([el], set);
  }, [el]);
  return [setEl, size];
}

export interface SwatchProps {
  color: string;
  shape?: "square" | "line" | undefined;
  off?: boolean | undefined;
  /** A row of dots in place of the line, for a comparison. */
  dotted?: boolean | undefined;
}

/** The dash of a comparison's line: round dots, so it never reads as the dashed end of a period still running. */
export const DOTS = { strokeWidth: 2, strokeDasharray: "0.1 4.9", strokeLinecap: "round" } as const;

export const Swatch = forwardRef<HTMLSpanElement, SwatchProps>(function Swatch({ color, shape = "square", off, dotted }, ref) {
  const edge = edgeColor(color);
  if (dotted)
    return (
      <span ref={ref} aria-hidden className="shrink-0">
        <svg width="12" height="2" className="block overflow-visible">
          <line x1="1" x2="12" y1="1" y2="1" stroke={color} {...DOTS} />
        </svg>
      </span>
    );
  return (
    <span
      ref={ref}
      aria-hidden
      data-off={off ? "" : undefined}
      className={cn("shrink-0 data-mark transition-control", shape === "line" ? "h-2 w-12 rounded-pill" : "size-10 rounded-bar")}
      style={
        off
          ? shape === "line"
            ? { outline: `1px solid ${edge ?? color}`, outlineOffset: 1 }
            : { boxShadow: `inset 0 0 0 1px ${edge ?? color}` }
          : { background: color, ...(edge && shape === "square" ? { boxShadow: `inset 0 0 0 1px ${edge}` } : {}) }
      }
    />
  );
});
Swatch.displayName = "Swatch";

export interface TooltipRow {
  id: string;
  label: ReactNode;
  color: string;
  value: ReactNode;
  share?: ReactNode | undefined;
  dotted?: boolean | undefined;
}

/** How far it may reach over the plot, and how much of the plot's top it then takes. */
const OVER = { above: 96, into: 16 };

/** In a chart no higher than this it would hide the points beside the one it speaks of, whole. */
const LOW = 160;

/** The room of the axis' numbers at the left: a tooltip covers them whole or not at all. */
const AXIS = 44;

/** What stays free between a chart and the tooltip that covers nothing of it. */
const CLEAR = 8;

/** What stays free between a tooltip wider than its chart and the window's edge. */
const EDGE = 8;

/** The upper edge of what is in sight around it: that of the nearest thing that cuts what reaches out of it, such as a list that scrolls. */
function topInSight(el: Element): number {
  for (let e = el.parentElement; e && e !== document.body; e = e.parentElement)
    if (/auto|scroll|hidden|clip/.test(getComputedStyle(e).overflowY)) return Math.max(0, e.getBoundingClientRect().top);
  return 0;
}

export interface ChartTooltipProps {
  x: number;
  xLeft?: number | undefined;
  y: number;
  width: number;
  /** What the rows add up to, at the heading's end. */
  total?: ReactNode | undefined;
  /** Left out where a row says it all, such as a part of a whole. */
  heading?: ReactNode | undefined;
  rows: TooltipRow[];
  visible: boolean;
  /** `none` where the chart has one series, so its colour tells nothing apart. */
  shape?: "square" | "line" | "none" | undefined;
  /** In a chart too narrow for a side of every point, or too low, it stands over the plot instead of on the points; `clear` always does and covers nothing of it, or stands under it where a list or the window ends above. */
  over?: boolean | "clear" | undefined;
}

export const ChartTooltip = forwardRef<HTMLDivElement, ChartTooltipProps>(function ChartTooltip(
  { x, xLeft = x, y, width, heading, total, rows, visible, shape = "square", over },
  ref,
) {
  const el = useRef<HTMLDivElement | null>(null);
  const root = useMemo(() => mergeRefs(el, ref), [ref]);
  const [own, setOwn] = useState({ w: 0, h: 0, room: Infinity, from: 0, under: false });
  useLayoutEffect(() => {
    const node = el.current;
    const chart = node?.offsetParent;
    const h = node?.offsetHeight ?? 0;
    const next = {
      w: node?.offsetWidth ?? 0,
      h,
      room: chart?.clientHeight ?? Infinity,
      from: Math.round(chart?.getBoundingClientRect().left ?? 0),
      under: !!chart && over === "clear" && chart.getBoundingClientRect().top - CLEAR - h < topInSight(chart),
    };
    if (next.w !== own.w || next.h !== own.h || next.room !== own.room || next.from !== own.from || next.under !== own.under) setOwn(next);
  }, [own, heading, rows, visible, over]);
  // Ahead of the point first, over what the chart fades, and behind it only where the edge leaves no room.
  const flip = own.w ? x + 16 + own.w > width : x > width / 2;
  const wanted = flip ? xLeft - 16 - own.w : x + 16;
  const clear = over === "clear";
  const above = !!over && own.w > 0 && (clear || own.room <= LOW || width < 2 * (own.w + 16));
  const beside = own.w ? Math.round(Math.max(0, Math.min(flip && wanted < AXIS ? 0 : wanted, width - own.w))) : undefined;
  // One wider than its chart ends where the chart does and stays there, off the words before it.
  const centred = own.w > width ? Math.max(EDGE - own.from, width - own.w) : Math.max(0, Math.min((x + xLeft - own.w) / 2, width - own.w));
  const left = above ? Math.round(centred) : beside;
  const top = clear
    ? own.under
      ? own.room + CLEAR
      : -CLEAR - own.h
    : above
      ? Math.max(-OVER.above, OVER.into - own.h)
      : Math.round(Math.max(0, Math.min(y - 24, own.room - own.h)));
  return (
    <div
      ref={root}
      role="presentation"
      aria-hidden
      className={cn(
        "pointer-events-none absolute z-10 w-max max-w-360 rounded-tooltip layer-tone bg-raised p-10 text-small shadow-raised opacity-motion",
        shape !== "none" && "min-w-160 @chart-legend:min-w-200",
        visible && own.w ? "opacity-100" : "opacity-0",
      )}
      style={{
        ...(left !== undefined ? { left } : flip ? { right: Math.round(width - xLeft + 16) } : { left: Math.round(x + 16) }),
        top,
      }}
    >
      {heading !== undefined && (
        <div className={cn("mb-8 flex justify-between gap-16 pb-6 text-caption font-medium text-fg hairline-b", figures(heading))}>
          {heading}
          {total !== undefined && <span className={cn("tabular", rows.some((r) => r.share !== undefined) && "pr-48")}>{total}</span>}
        </div>
      )}
      <div className="flex flex-col gap-4">
        {rows.map((r) => (
          <div key={r.id} className="flex items-center gap-8">
            {shape !== "none" && <Swatch color={r.color} shape={shape} dotted={r.dotted} />}
            <span className="min-w-0 flex-1 truncate pr-12 text-fg-secondary">{r.label}</span>
            <span className="font-medium text-fg tabular">{r.value}</span>
            {r.share !== undefined && <span className="w-40 text-right text-fg-secondary tabular">{r.share}</span>}
          </div>
        ))}
      </div>
    </div>
  );
});
ChartTooltip.displayName = "ChartTooltip";
