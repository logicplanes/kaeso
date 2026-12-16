import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { observeResize } from "../utils/observe-resize.js";

export function useIndicator(
  container: RefObject<HTMLElement | null>,
  selector: string,
  layout: string,
): { x: number; y: number; w: number; h: number; ready: boolean; animate: boolean } {
  const [box, setBox] = useState({ x: 0, y: 0, w: 0, h: 0, ready: false });
  const [animate, setAnimate] = useState(false);
  useEffect(() => {
    if (!box.ready || animate) return;
    let raf = 0;
    let live = true;
    void (document.fonts?.ready ?? Promise.resolve()).then(() => {
      if (live) raf = requestAnimationFrame(() => (raf = requestAnimationFrame(() => setAnimate(true))));
    });
    return () => {
      live = false;
      cancelAnimationFrame(raf);
    };
  }, [box.ready, animate]);
  const measuredFor = useRef<string | null>(null);
  useLayoutEffect(() => {
    const root = container.current;
    if (!root) return;
    const measure = () => {
      const el = root.querySelector<HTMLElement>(selector);
      if (!el) return setBox((b) => ({ ...b, ready: false }));
      setBox({ x: Math.round(el.offsetLeft), y: Math.round(el.offsetTop), w: Math.round(el.offsetWidth), h: Math.round(el.offsetHeight), ready: true });
    };
    // Shown again after an <Activity> hid it with the same choice, the indicator stays where it was and the observer checks
    // it a frame later, instead of laying the page out in the middle of React's commit.
    const key = `${selector}|${layout}`;
    const fresh = measuredFor.current !== key;
    measuredFor.current = key;
    if (fresh) measure();
    if (typeof ResizeObserver === "undefined") return;
    let live = true;
    const stop = observeResize([root, ...root.querySelectorAll(":scope > *")], measure);
    if (fresh)
      void document.fonts?.ready.then(() => {
        if (live) measure();
      });
    return () => {
      live = false;
      stop();
    };
  }, [container, selector, layout]);
  return { ...box, animate };
}
