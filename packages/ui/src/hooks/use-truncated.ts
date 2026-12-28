import { useCallback, useLayoutEffect, useState, type RefObject } from "react";
import { observeResize } from "../utils/observe-resize.js";

// Text on one line is cut at its end only: what reaches out below it is a link's room for a finger, not more text.
export const isCut = (el: Element) =>
  el.scrollWidth > el.clientWidth + 1 || (el.scrollHeight > el.clientHeight + 1 && getComputedStyle(el).whiteSpace !== "nowrap");

export function useTruncated<T extends HTMLElement>(ref: RefObject<T | null>, enabled = true): boolean {
  const [truncated, setTruncated] = useState(false);
  const measure = useCallback(() => {
    const el = ref.current;
    if (el) setTruncated(isCut(el));
  }, [ref]);
  useLayoutEffect(() => {
    if (!enabled) return;
    measure();
    const el = ref.current;
    if (!el) return;
    return observeResize([el], measure);
  }, [enabled, measure, ref]);
  return truncated;
}
