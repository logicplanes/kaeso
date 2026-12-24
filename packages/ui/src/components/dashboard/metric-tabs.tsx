import { forwardRef, lazy, Suspense, useRef, type KeyboardEvent, type ReactNode } from "react";
import { useIndicator } from "../../hooks/use-indicator.js";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { Delta } from "../stat/delta.js";
import type { Change } from "./dashboard.js";
import { SwapValue, textOf } from "./swap-value.js";

// Only the vertical tabs draw trends, so a page with the horizontal ones never loads the chart code for them.
const Sparkline = lazy(() => import("../charts/sparkline.js").then((m) => ({ default: m.Sparkline })));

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
  const root = useRef<HTMLDivElement | null>(null);
  const ind = useIndicator(root, '[aria-selected="true"]', `${value}|${items.length}`);
  if (!vertical) {
    const chosen = items.find((item) => item.id === value);
    return (
      <div ref={ref} className={cn("@container relative col-span-full -mb-1 flex min-w-0 flex-col bg-raised px-20 pt-16 pb-4", className)}>
        <div
          role="tablist"
          aria-label={ariaLabel}
          aria-orientation="horizontal"
          className="-mx-12 flex min-w-0 gap-2 overflow-x-auto overflow-y-hidden overscroll-x-contain tap-room scrollbar-none"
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
                  "relative flex h-32 shrink-0 cursor-pointer items-center rounded-pill px-12 tap-target text-small font-medium whitespace-nowrap transition-control focus-ring-inset",
                  selected ? "bg-fill-2 text-fg" : "text-fg-secondary hover:bg-fill-1 hover:text-fg active:bg-fill-2",
                )}
              >
                {item.label}
              </button>
            );
          })}
        </div>
        {/* One line whose height never changes, so picking a metric or its numbers arriving moves nothing below. */}
        <div data-metric-headline="" aria-live="polite" aria-busy={loading || undefined} className="mt-12 flex h-44 min-w-0 items-center">
          {loading ? (
            <Skeleton shape="line" className="h-24 w-112" />
          ) : (
            <span className="flex min-w-0 items-baseline gap-12">
              <SwapValue text={textOf(chosen?.value)} className={cn("shrink-0 text-display font-medium text-fg", figures(chosen?.value))}>
                {chosen?.value}
              </SwapValue>
              {(chosen?.change || chosen?.detail) && (
                <span className="flex min-w-0 items-baseline gap-6 text-small text-fg-tertiary">
                  {chosen.change && <Delta value={chosen.change.value} better={chosen.change.better ?? "up"} />}
                  {chosen.detail && <span className="truncate">{chosen.detail}</span>}
                </span>
              )}
            </span>
          )}
        </div>
      </div>
    );
  }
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
      className={cn("relative grid grid-cols-2 gap-1 bg-line xl:flex xl:flex-col", className)}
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
              "relative flex min-w-0 flex-1 cursor-pointer flex-col items-stretch justify-center bg-raised px-20 pt-14 pb-16 text-left transition-control focus-ring-inset",
              !selected && "hover:bg-raised-hover",
            )}
          >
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
                  <Suspense fallback={<span className="h-28" />}>
                    <Sparkline
                      values={item.trend}
                      fluid
                      height={28}
                      aria-label={item.trendLabel ?? ""}
                      {...(item.trendColor ? { color: item.trendColor } : {})}
                    />
                  </Suspense>
                )}
              </span>
            )}
          </button>
        );
      })}
      <span
        aria-hidden
        className={cn("pointer-events-none absolute top-0 left-0 bg-fg", ind.animate && "indicator-motion", !ind.ready && "opacity-0")}
        style={{ transform: `translate(${ind.x}px, ${ind.y}px)`, width: 2, height: ind.h }}
      />
    </div>
  );
});
MetricTabs.displayName = "MetricTabs";
