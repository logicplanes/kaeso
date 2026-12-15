import { useCallback, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { observeResize } from "../utils/observe-resize.js";

export const isCut = (el: Element) => el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1;

export function useTruncated<T extends HTMLElement>(ref: RefObject<T | null>, enabled = true): boolean {
  const [truncated, setTruncated] = useState(false);
  const measured = useRef(false);
  const measure = useCallback(() => {
    const el = ref.current;
    if (el) setTruncated(isCut(el));
  }, [ref]);
  useLayoutEffect(() => {
    if (!enabled) {
      measured.current = false;
      return;
    }
    // Shown again after an <Activity> hid it, the element keeps what it measured and the observer checks it a frame later:
    // measuring now would lay the whole page out in the middle of React's commit, once for every button on it.
    if (!measured.current) measure();
    measured.current = true;
    const el = ref.current;
    if (!el) return;
    return observeResize([el], measure);
  }, [enabled, measure, ref]);
  return truncated;
}
