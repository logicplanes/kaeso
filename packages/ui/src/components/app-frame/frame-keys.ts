import type { RefObject } from "react";

const SCROLLS = new Set([" ", "PageDown", "PageUp", "End", "Home", "ArrowDown", "ArrowUp"]);

// A key scrolls what holds the focus, and this page scrolls in its body instead of the window: with nothing focused, on the panel
// after "Skip to content" or on the link just clicked in the navigation, it would scroll nothing.
export function scrollWithKeys(card: RefObject<HTMLElement | null>, lendFocus: (el: HTMLElement) => void) {
  // Until the next key: from then on a link has the focus because the keyboard brought it there. Chrome calls it
  // `:focus-visible` with that key already.
  let clicked: Element | null = null;
  const onClick = (e: MouseEvent) => {
    clicked = e.detail > 0 ? (e.target as Element).closest("[data-sidebar-root] a[href]") : null;
  };
  const onKeyDown = (e: KeyboardEvent) => {
    const link = clicked;
    clicked = null;
    if (!SCROLLS.has(e.key) || e.defaultPrevented) return;
    const at = document.activeElement;
    if (at && at !== document.body && at !== card.current && at !== link) return;
    const body = card.current?.querySelector<HTMLElement>("[data-frame-body]");
    if (body && !document.querySelector("[data-backdrop]")) lendFocus(body);
  };
  document.addEventListener("click", onClick, true);
  document.addEventListener("keydown", onKeyDown);
  return () => {
    document.removeEventListener("click", onClick, true);
    document.removeEventListener("keydown", onKeyDown);
  };
}
