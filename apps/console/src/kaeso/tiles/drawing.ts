import { useCallback, useLayoutEffect, useState } from "react";

export const LINE = "var(--tile-line)";
export const AREA = "var(--tile-area)";
export const FULL = "var(--tile-full)";
export const ON_FULL = "var(--tile-on-full)";

/** The colours everything under it draws in, as a class: blue, or red for what is worse the more there is. */
export const colorsOf = (worse: boolean) => (worse ? "tiles-red" : "tiles-blue");

/** An axis label's size, in the plot's own colour, which forced colours replace. */
export const LABEL = { fill: "currentColor", fontSize: 12, fontWeight: 500, style: { fontVariantNumeric: "tabular-nums" as const } };

/** Class names, without those that don't hold. */
export const names = (...some: (string | false | undefined)[]) => some.filter(Boolean).join(" ");

/**
 * The room an element has, measured before the first frame and again whenever it changes. Where the page lays the element out in
 * another way by itself, `layout` says which one it is: the room there is then known before it is drawn, not a frame later.
 */
export function useRoom<E extends HTMLElement>(layout?: unknown): [(el: E | null) => void, { width: number; height: number }] {
  const [el, setEl] = useState<E | null>(null);
  const [room, setRoom] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    if (!el) return;
    const read = () =>
      setRoom((was) => (was.width === el.clientWidth && was.height === el.clientHeight ? was : { width: el.clientWidth, height: el.clientHeight }));
    read();
    const watch = new ResizeObserver(read);
    watch.observe(el);
    return () => watch.disconnect();
  }, [el, layout]);
  return [useCallback((next: E | null) => setEl(next), []), room];
}
