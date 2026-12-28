import { forwardRef, lazy, Suspense, useContext, useLayoutEffect, useRef, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { useIndicator } from "../../hooks/use-indicator.js";
import { cn } from "../../utils/cn.js";
import { observeResize } from "../../utils/observe-resize.js";
import { figures } from "../../utils/figures.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { useLocale, useUiText } from "../../i18n/context.js";
import { changeLabel, Delta } from "../stat/delta.js";
import { Tooltip } from "../tooltip/tooltip.js";
import type { Change } from "./dashboard.js";
import { LeadAlone } from "./lead-alone.js";
import { SwapValue, textOf } from "./swap-value.js";

// Only the vertical tabs draw trends, so a page with the horizontal ones never loads the chart code for them.
// Without a network the figures stand alone.
type Trend = typeof import("../charts/sparkline.js").Sparkline;
const Sparkline = lazy(() =>
  import("../charts/sparkline.js").then(
    (m) => ({ default: m.Sparkline }),
    () => ({ default: (() => null) as unknown as Trend }),
  ),
);

export interface MetricTabItem {
  id: string;
  label: ReactNode;
  value: ReactNode;
  change?: Change | undefined;
  detail?: ReactNode | undefined;
  about?: string | undefined;
  trend?: number[] | undefined;
  trendColor?: string | undefined;
  trendLabel?: string | undefined;
}

// The room between a figure's column and its button, and between the button and the rule under it.
const UNDER = { left: 12, right: 12, bottom: -4 };

// The figures stand beside each other to be compared, so either all of them say how they changed or none does.
function useAllOrNone(row: RefObject<HTMLElement | null>, items: MetricTabItem[]) {
  useLayoutEffect(() => {
    const el = row.current;
    if (!el) return;
    // One without room beside its figure stands a line under it, out of sight.
    const fit = () =>
      el.toggleAttribute(
        "data-bare",
        [...el.querySelectorAll<HTMLElement>("[data-change]")].some((c) => c.offsetTop > (c.previousElementSibling as HTMLElement).offsetTop + 20),
      );
    fit();
    return observeResize([el], fit);
  }, [row, items]);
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
    /** @deprecated The next minor release removes it; `figures` stands every total in a row, two by two where it is narrow. */
    orientation?: "horizontal" | "vertical" | undefined;
    figures?: boolean | undefined;
    className?: string | undefined;
  }
>(function MetricTabs(
  { items, value, onValueChange, loading, "aria-label": ariaLabel, controls, orientation = "horizontal", figures: withFigures, className },
  ref,
) {
  const t = useUiText();
  const locale = useLocale();
  const vertical = orientation === "vertical";
  const alone = useContext(LeadAlone);
  const onKey = (e: KeyboardEvent<HTMLElement>, i: number) => {
    const next = vertical ? "ArrowDown" : "ArrowRight";
    const prev = vertical ? "ArrowUp" : "ArrowLeft";
    const step = e.key === next ? 1 : e.key === prev ? -1 : 0;
    const to = e.key === "Home" ? 0 : e.key === "End" ? items.length - 1 : step ? (i + step + items.length) % items.length : -1;
    if (to < 0) return;
    e.preventDefault();
    (e.currentTarget.parentElement!.children[to] as HTMLElement).focus();
    onValueChange(items[to]!.id);
  };
  const tab = (item: MetricTabItem, i: number) =>
    ({
      type: "button",
      role: "tab",
      "aria-selected": item.id === value,
      "aria-controls": controls,
      tabIndex: item.id === value ? 0 : -1,
      "aria-busy": loading || undefined,
      onClick: () => onValueChange(item.id),
      onKeyDown: (e: KeyboardEvent<HTMLElement>) => onKey(e, i),
    }) as const;
  const root = useRef<HTMLDivElement | null>(null);
  const ind = useIndicator(root, '[aria-selected="true"]', `${value}|${items.length}`);
  const row = useRef<HTMLDivElement | null>(null);
  useAllOrNone(row, items);
  const rows = Math.ceil(items.length / 2);
  if (withFigures)
    return (
      <div ref={ref} className={cn("@container relative isolate min-w-0", className)}>
        <div ref={root} className="relative -mx-12 px-12 foot:px-0">
          <div
            ref={row}
            role="tablist"
            aria-label={ariaLabel}
            aria-orientation="horizontal"
            // Two by two until the row has room for each figure with its change.
            className="grid min-w-0 grid-cols-2 data-bare:[&_[data-change]]:invisible @figures:auto-cols-fr @figures:grid-flow-col @figures:grid-cols-none"
          >
            {items.map((item, i) => {
              const selected = item.id === value;
              const strength = selected ? "text-fg" : "text-fg-secondary group-hover:text-fg";
              // The change stands here too: it gives way where its figure leaves it no room.
              const about =
                loading || !item.about
                  ? undefined
                  : item.change
                    ? t("metricTabs.change", "{change}: {about}", { change: changeLabel(item.change, t, locale), about: item.about })
                    : item.about;
              return (
                <Tooltip key={item.id} content={about} side="bottom" disabled={!about}>
                  <button
                    {...tab(item, i)}
                    className="group relative my-4 flex min-w-0 cursor-pointer flex-col items-start rounded-cell-lg px-12 py-10 text-left text-fg-tertiary transition-control focus-ring-inset active:text-fg"
                  >
                    {/* What stands beside the name is there whole or not at all. */}
                    <span className="flex h-18 max-w-full min-w-0 flex-wrap items-baseline gap-x-8 overflow-hidden text-small">
                      <span className={cn("max-w-full truncate font-medium transition-control", strength)}>{item.label}</span>
                      {!loading && item.detail && <span className="whitespace-nowrap text-fg-tertiary">{item.detail}</span>}
                    </span>
                    <span className="mt-2 flex h-32 max-w-full min-w-0 items-center overflow-hidden">
                      {loading ? (
                        <Skeleton shape="line" className="h-20 w-96" />
                      ) : (
                        // A change without room beside its figure wraps out of sight, and the others go with it (`useAllOrNone`); the figure
                        // itself is never cut short for it.
                        <span className="flex h-32 min-w-0 flex-wrap items-baseline gap-8">
                          <SwapValue
                            text={textOf(item.value)}
                            className={cn("truncate text-title font-medium transition-control @tabs-4:text-metric", strength, figures(item.value))}
                          >
                            {item.value}
                          </SwapValue>
                          {item.change && (
                            <span data-change="">
                              <Delta {...item.change} />
                            </span>
                          )}
                        </span>
                      )}
                    </span>
                    {/* Two by two the line would fly across the figures, so there each has its own, which fades by its colour. */}
                    <span
                      aria-hidden
                      data-line=""
                      className="absolute h-2 transition-control @figures:hidden"
                      style={{ ...UNDER, backgroundColor: selected ? "var(--k-ink)" : "transparent" }}
                    />
                    {/* Quiet under the pointer, in ink under a press. */}
                    {!selected && (
                      <span
                        aria-hidden
                        className="absolute h-1 bg-current opacity-0 transition-control group-hover:opacity-100 group-active:opacity-100"
                        style={UNDER}
                      />
                    )}
                  </button>
                </Tooltip>
              );
            })}
          </div>
          <span
            aria-hidden
            data-line=""
            className={cn("absolute bottom-0 left-0 h-2 bg-ink @max-figures:hidden", ind.animate && "indicator-motion", !ind.ready && "opacity-0")}
            style={{ transform: `translateX(${ind.x + 12}px)`, width: ind.w - 24 }}
          />
        </div>
        {/* One rule under each row, from edge to edge of the cell; the last is the card's own edge where nothing follows. A phone has no card. */}
        {Array.from({ length: rows }, (_, n) => (
          <span
            key={n}
            aria-hidden
            className={cn(
              "absolute inset-x-0 -z-10 -mx-8 h-1 bg-line forced-line foot:mx-0",
              n > 0 && "@figures:hidden",
              n === 0 && alone && "hidden foot:block",
            )}
            style={{ bottom: `${(n * 100) / rows}%` }}
          />
        ))}
      </div>
    );
  if (!vertical) {
    const chosen = items.find((item) => item.id === value);
    return (
      <div
        ref={ref}
        className={cn(
          "@container relative col-span-full -mb-1 flex min-w-0 flex-col bg-raised px-20 pt-16 pb-4 foot:-mb-20 foot:bg-transparent foot:p-0",
          className,
        )}
      >
        <div
          role="tablist"
          aria-label={ariaLabel}
          aria-orientation="horizontal"
          className="-mx-12 flex min-w-0 gap-2 foot:mx-0 overflow-x-auto overflow-y-hidden overscroll-x-contain tap-room scrollbar-none"
        >
          {items.map((item, i) => {
            const selected = item.id === value;
            return (
              <button
                key={item.id}
                {...tab(item, i)}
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
                  {chosen.change && <Delta {...chosen.change} />}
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
            {...tab(item, i)}
            className={cn(
              "relative flex min-w-0 flex-1 cursor-pointer flex-col items-stretch justify-center bg-raised px-20 pt-14 pb-16 text-left transition-control focus-ring-inset",
              !selected && "hover:bg-raised-hover",
            )}
          >
            <span className="flex h-18 w-full min-w-0 items-center justify-between gap-8">
              <span className={cn("truncate text-small font-medium transition-control", selected ? "text-fg" : "text-fg-secondary")}>{item.label}</span>
              {!loading && item.change && <Delta {...item.change} />}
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
