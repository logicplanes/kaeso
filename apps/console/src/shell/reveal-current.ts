import { useEffect, useRef, type RefObject } from "react";

/**
 * For a long list of pages: brings the current page's row into view once, when it becomes the current one: a link, a reload or the
 * palette can open a page whose row is outside it. A list the person scrolls afterwards stays where they left it.
 */
export function useRevealCurrent(): RefObject<HTMLDivElement | null> {
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = list.current;
    if (!el) return;
    let shown: Element | null = null;
    const reveal = () => {
      const row = el.querySelector("[aria-current=page]");
      if (row === shown) return;
      shown = row;
      if (!row) return;
      const box = el.getBoundingClientRect();
      const at = row.getBoundingClientRect();
      if (at.top < box.top || at.bottom > box.bottom) el.scrollTop += at.top - box.top - (box.height - at.height) / 2;
    };
    reveal();
    // Rows come once the rights are known, and the current one changes with the page.
    const rows = new MutationObserver(reveal);
    rows.observe(el, { childList: true, subtree: true, attributes: true, attributeFilter: ["aria-current"] });
    return () => rows.disconnect();
  }, []);
  return list;
}
