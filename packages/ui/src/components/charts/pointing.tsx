import type * as React from "react";
import { forwardRef, useEffect, useRef, useState, type ReactNode } from "react";

export function chartKeyIndex(
  key: string,
  index: number | null,
  count: number,
  { vertical = false, start = count - 1 }: { vertical?: boolean | undefined; start?: number | undefined } = {},
): number | null | undefined {
  if (count <= 0) return undefined;
  const back = vertical ? "ArrowUp" : "ArrowLeft";
  const forward = vertical ? "ArrowDown" : "ArrowRight";
  if (key === back) return index === null ? start : Math.max(0, index - 1);
  if (key === forward) return index === null ? start : Math.min(count - 1, index + 1);
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  if (key === "Escape") return index === null ? undefined : null;
  return undefined;
}

export function useChartKeys(count: number, options: { vertical?: boolean | undefined; start?: number | undefined } = {}) {
  const [index, setIndex] = useState<number | null>(null);
  const start = options.start ?? count - 1;
  const props = {
    tabIndex: count > 0 ? 0 : -1,
    onFocus: (e: React.FocusEvent<HTMLElement>) => {
      if (e.target !== e.currentTarget) return;
      let keyboard = true;
      try {
        keyboard = e.currentTarget.matches(":focus-visible");
      } catch {}
      if (keyboard && !document.documentElement.hasAttribute("data-k-pointer")) setIndex(Math.max(0, start));
    },
    onBlur: () => setIndex(null),
    onKeyDown: (e: React.KeyboardEvent<HTMLElement>) => {
      const next = chartKeyIndex(e.key, index, count, { vertical: !!options.vertical, start });
      if (next === undefined) return;
      e.preventDefault();
      if (next === null) e.stopPropagation();
      setIndex(next);
    },
  };
  return { index: index !== null && index < count ? index : null, props };
}

type HitEvent<E = SVGElement> = React.PointerEvent<E>;
const chartOf = (el: SVGElement | HTMLElement) => ("ownerSVGElement" in el ? el.ownerSVGElement : null) ?? el;

/**
 * The touch action a chart's hit area takes: the page still scrolls up and down and zooms, and a finger that slides
 * sideways moves the chart's point instead.
 */
export const CHART_TOUCH = "touch-pan-y touch-pinch-zoom";

/**
 * Pointer handlers for a chart's hit areas. A mouse, or a pen held above the screen, shows a point while it hovers. A finger
 * or a pressed pen has no hover: its tap shows the point until a tap outside the chart, a sideways slide moves it, and a
 * touch that turns into a scroll shows nothing.
 */
export function useChartPointer(hide: () => void) {
  const [tapped, setTapped] = useState<Element | null>(null);
  const hideRef = useRef(hide);
  hideRef.current = hide;
  const start = useRef<{ x: number; y: number; sliding: boolean } | null>(null);
  useEffect(() => {
    if (!tapped) return;
    const away = (e: PointerEvent) => {
      if (e.target instanceof Node && tapped.contains(e.target)) return;
      setTapped(null);
      hideRef.current();
    };
    document.addEventListener("pointerdown", away, true);
    return () => document.removeEventListener("pointerdown", away, true);
  }, [tapped]);
  const pressed = (e: HitEvent<Element>) => e.pointerType === "touch" || (e.pointerType === "pen" && e.buttons > 0);
  return <E extends SVGElement | HTMLElement = SVGElement>(show: (e: HitEvent<E>) => void) => ({
    onPointerDown: (e: HitEvent<E>) => {
      if (!pressed(e)) return;
      // A touch stays with the hit area it began on; let it go, so a slide across a bar chart reaches the next bar.
      if (e.currentTarget.hasPointerCapture?.(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
      start.current = { x: e.clientX, y: e.clientY, sliding: false };
    },
    onPointerMove: (e: HitEvent<E>) => {
      const from = start.current;
      if (!from) {
        if (!pressed(e)) show(e);
        return;
      }
      if (!from.sliding && Math.abs(e.clientX - from.x) <= Math.abs(e.clientY - from.y)) return;
      from.sliding = true;
      setTapped(chartOf(e.currentTarget));
      show(e);
    },
    onPointerUp: (e: HitEvent<E>) => {
      if (!start.current) return;
      start.current = null;
      setTapped(chartOf(e.currentTarget));
      show(e);
    },
    onPointerLeave: (e: HitEvent<E>) => {
      if (!start.current && !tapped && !pressed(e) && e.pointerType !== "touch") hide();
    },
    onPointerCancel: () => {
      start.current = null;
      setTapped(null);
      hide();
    },
  });
}

interface ChartLiveProps {
  children?: ReactNode | undefined;
}

export const ChartLive = forwardRef<HTMLSpanElement, ChartLiveProps>(function ChartLive({ children }, ref) {
  return (
    <span ref={ref} className="sr-only" aria-live="polite" aria-atomic>
      {children}
    </span>
  );
});
ChartLive.displayName = "ChartLive";
