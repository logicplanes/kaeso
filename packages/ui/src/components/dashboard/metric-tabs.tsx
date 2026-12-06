import { forwardRef, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { useIndicator } from "../../hooks/use-indicator.js";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { observeResize } from "../../utils/observe-resize.js";
import { Sparkline } from "../charts/sparkline.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { Delta } from "../stat/delta.js";
import type { Change } from "./dashboard.js";
import { SwapValue, textOf } from "./swap-value.js";

export interface MetricTabItem {
  id: string;
  label: ReactNode;
  value: ReactNode;
  change?: Change | undefined;
  detail?: ReactNode | undefined;
  trend?: number[] | undefined;
  trendColor?: string | undefined;
  trendLabel?: string | undefined;
}

// In one row once the dashboard around them gives every tab room, by its width, not the window's; two to a row below that.
const TAB_COLS: Record<number, string> = { 3: "@tabs-3:grid-cols-3", 4: "@tabs-4:grid-cols-4", 5: "@tabs-5:grid-cols-5", 6: "@tabs-6:grid-cols-6" };
const ODD_LAST: Record<number, string> = { 3: "@tabs-3:col-span-1", 5: "@tabs-5:col-span-1" };

// A note keeps its words together: beside the change when both fit, else whole on the second line ("vs. prior 30 days",
// never "vs." left at the end of the first). Only a note longer than a line of its own runs on after the change, and one as
// wide as the room too: both widths are rounded, and a note a fraction wider would wrap inside itself onto a third line.
function Note({ children }: { children: ReactNode }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [whole, setWhole] = useState(true);
  useLayoutEffect(() => {
    const el = ref.current;
    const room = el?.parentElement;
    if (!el || !room) return;
    const fit = () => {
      const { display, whiteSpace } = el.style;
      el.style.display = "inline-block";
      el.style.whiteSpace = "nowrap";
      const width = el.scrollWidth;
      el.style.display = display;
      el.style.whiteSpace = whiteSpace;
      setWhole(width < room.clientWidth);
    };
    fit();
    return observeResize([room], fit);
  }, [children]);
  return (
    <span ref={ref} className={cn(whole && "inline-block max-w-full")}>
      {children}
    </span>
  );
}

export const MetricTabs = forwardRef<
  HTMLDivElement,
  {
    items: MetricTabItem[];
    value: string;
    onValueChange: (id: string) => void;
    loading?: boolean | undefined;
    "aria-label": string;
    controls?: string | undefined;
    orientation?: "horizontal" | "vertical" | undefined;
    className?: string | undefined;
  }
>(function MetricTabs({ items, value, onValueChange, loading, "aria-label": ariaLabel, controls, orientation = "horizontal", className }, ref) {
  const vertical = orientation === "vertical";
  const tabs = useRef<(HTMLButtonElement | null)[]>([]);
  const onKey = (e: KeyboardEvent, i: number) => {
    const next = vertical ? "ArrowDown" : "ArrowRight";
    const prev = vertical ? "ArrowUp" : "ArrowLeft";
    const step = e.key === next ? 1 : e.key === prev ? -1 : 0;
    const to = e.key === "Home" ? 0 : e.key === "End" ? items.length - 1 : step ? (i + step + items.length) % items.length : -1;
    if (to < 0) return;
    e.preventDefault();
    tabs.current[to]?.focus();
    onValueChange(items[to]!.id);
  };
  const odd = items.length % 2 === 1;
  const root = useRef<HTMLDivElement | null>(null);
  const ind = useIndicator(root, '[aria-selected="true"]', `${value}|${items.length}`);
  return (
    <div
      ref={(el) => {
        root.current = el;
        if (typeof ref === "function") ref(el);
        else if (ref) ref.current = el;
      }}
      role="tablist"
      aria-label={ariaLabel}
      aria-orientation={orientation}
      className={cn(
        "relative gap-1 bg-line",
        !vertical && "grid",
        vertical ? "grid grid-cols-2 xl:flex xl:flex-col" : cn("col-span-full grid-cols-2", TAB_COLS[items.length]),
        className,
      )}
    >
      {items.map((item, i) => {
        const selected = item.id === value;
        return (
          <button
            key={item.id}
            ref={(el) => {
              tabs.current[i] = el;
            }}
            type="button"
            role="tab"
            aria-selected={selected}
            aria-controls={controls}
            tabIndex={selected ? 0 : -1}
            aria-busy={loading || undefined}
            onClick={() => onValueChange(item.id)}
            onKeyDown={(e) => onKey(e, i)}
            className={cn(
              "relative flex min-w-0 cursor-pointer flex-col bg-raised text-left transition-control focus-ring-inset",
              vertical ? "items-stretch justify-center px-20 pt-14 pb-16" : "items-start px-20 pt-16 pb-16",
              !selected && "hover:bg-raised-hover",
              vertical && "flex-1",
              !vertical && odd && i === items.length - 1 && cn("col-span-2", ODD_LAST[items.length]),
            )}
          >
            {vertical ? (
              <>
                <span className="flex h-18 w-full min-w-0 items-center justify-between gap-8">
                  <span className={cn("truncate text-small font-medium transition-control", selected ? "text-fg" : "text-fg-secondary")}>{item.label}</span>
                  {!loading && item.change && <Delta value={item.change.value} better={item.change.better ?? "up"} />}
                </span>
                <span className="mt-4 flex h-28 w-full min-w-0 items-center">
                  {loading ? (
                    <Skeleton shape="line" className="w-80" />
                  ) : (
                    <SwapValue text={textOf(item.value)} className={cn("truncate text-title font-medium text-fg", figures(item.value))}>
                      {item.value}
                    </SwapValue>
                  )}
                </span>
                <span className="mt-2 h-16 max-w-full truncate text-caption text-fg-tertiary">{!loading && item.detail}</span>
                {item.trend && (
                  <span className="mt-8 block h-28 w-full">
                    {!loading && item.trend.length > 1 && (
                      <Sparkline
                        values={item.trend}
                        fluid
                        height={28}
                        aria-label={item.trendLabel ?? ""}
                        {...(item.trendColor ? { color: item.trendColor } : {})}
                      />
                    )}
                  </span>
                )}
              </>
            ) : (
              <>
                <span className={cn("max-w-full truncate text-small font-medium transition-control", selected ? "text-fg" : "text-fg-secondary")}>
                  {item.label}
                </span>
                <span className="mt-6 flex h-34 w-full min-w-0 items-center">
                  {loading ? (
                    <Skeleton shape="line" className="h-20 w-96" />
                  ) : (
                    <SwapValue text={textOf(item.value)} className={cn("truncate text-metric font-medium text-fg", figures(item.value))}>
                      {item.value}
                    </SwapValue>
                  )}
                </span>
                {/* The change and its note run on as one text that always has two lines' room: wrapping freely, a tab grew
                    by a line or two once its numbers came, by language and width, and moved the chart below it. */}
                <span className="mt-2 line-clamp-2 h-36 w-full min-w-0 text-small text-fg-tertiary">
                  {loading ? (
                    <Skeleton shape="word" className="w-80" />
                  ) : (
                    <>
                      {item.change && <Delta value={item.change.value} better={item.change.better ?? "up"} className="mr-6" />}
                      {item.detail && <Note>{item.detail}</Note>}
                    </>
                  )}
                </span>
                {item.trend && (
                  <span className="mt-8 block h-40 w-full">
                    {!loading && item.trend.length > 1 && (
                      <Sparkline values={item.trend} fluid aria-label={item.trendLabel ?? ""} {...(item.trendColor ? { color: item.trendColor } : {})} />
                    )}
                  </span>
                )}
              </>
            )}
          </button>
        );
      })}
      <span
        aria-hidden
        className={cn("pointer-events-none absolute top-0 left-0 bg-fg", ind.animate && "indicator-motion", !ind.ready && "opacity-0")}
        style={
          vertical
            ? { transform: `translate(${ind.x}px, ${ind.y}px)`, width: 2, height: ind.h }
            : { transform: `translate(${ind.x}px, ${ind.y + ind.h - 2}px)`, width: ind.w, height: 2 }
        }
      />
    </div>
  );
});
MetricTabs.displayName = "MetricTabs";
