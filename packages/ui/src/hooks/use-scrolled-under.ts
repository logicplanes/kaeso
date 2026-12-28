import { useCallback, useEffect, useRef, useState } from "react";
import { markEdges, placeEdges } from "./scroll-edges.js";

export function useScrolledUnder<T extends HTMLElement>() {
  const ref = useRef<T | null>(null);
  const [under, setUnder] = useState(false);
  const [scrolled, setScrolled] = useState(false);
  const check = useCallback(() => {
    const el = ref.current;
    if (!el || el.closest("[data-resizing]")) return;
    // A few pixels are the underline of a last link or a rounded edge, not more to read.
    setUnder(el.scrollHeight - el.scrollTop - el.clientHeight > 4);
    setScrolled(el.scrollTop > 0);
    markEdges(el);
  }, []);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    placeEdges(el);
    check();
    el.addEventListener("scroll", check, { passive: true });
    window.addEventListener("resize", check);
    // What loads after the layer has opened makes it longer without a scroll.
    const size = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(check);
    const watch = () => {
      size?.disconnect();
      for (const part of el.children) size?.observe(part);
    };
    const parts = new MutationObserver(watch);
    parts.observe(el, { childList: true });
    watch();
    return () => {
      parts.disconnect();
      size?.disconnect();
      el.removeEventListener("scroll", check);
      window.removeEventListener("resize", check);
    };
  }, [check]);
  return { ref, under, scrolled, check };
}
