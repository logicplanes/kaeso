/** How far a list fades at an edge that has more behind it: what a key reaches stays clear of that. */
export const FADE = 44;

// Well over a row, which is 34px for a pointer and 44px for a finger: cut between two rows, the last one still fades.
const reach = () => (window.matchMedia?.("(pointer: coarse)").matches ? 72 : FADE);

function set(el: HTMLElement, name: string, px: number) {
  const next = px > 0 ? `${Math.min(reach(), Math.ceil(px))}px` : "";
  if (el.style.getPropertyValue(name) !== next) el.style.setProperty(name, next);
}

/** Tells the stylesheet's `scroll-more` how much of a list lies above and below what is seen of it. */
export function markEdges(el: HTMLElement) {
  set(el, "--scroll-area-overflow-y-start", el.scrollTop);
  // A few pixels are a rounded height or the underline of a last link, not more to see.
  const below = el.scrollHeight - el.clientHeight - el.scrollTop;
  set(el, "--scroll-area-overflow-y-end", below > 4 ? below : 0);
}

/** Where the fades lie: over the list's own padding, and under the head a phone's sheet keeps in sight. */
export function placeEdges(el: HTMLElement) {
  const { paddingTop, paddingBottom } = getComputedStyle(el);
  const head = el.querySelector<HTMLElement>(":scope > [data-layer-handle]")?.offsetHeight ?? 0;
  el.style.setProperty("--k-more-top", `${head}px`);
  el.style.setProperty("--k-more-start", `${head - (parseFloat(paddingTop) || 0)}px`);
  el.style.setProperty("--k-more-end", `${-(parseFloat(paddingBottom) || 0)}px`);
}

/** The ref of a list that scrolls in a popup: it fades at an edge as long as there is more behind it. */
export function scrollEdges(el: HTMLElement | null): (() => void) | undefined {
  if (!el) return undefined;
  const update = () => markEdges(el);
  placeEdges(el);
  update();
  el.addEventListener("scroll", update, { passive: true });
  const size = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(update);
  size?.observe(el);
  // What is typed leaves other rows in a list of the same size.
  const rows = new MutationObserver(update);
  rows.observe(el, { childList: true, subtree: true });
  return () => {
    el.removeEventListener("scroll", update);
    size?.disconnect();
    rows.disconnect();
  };
}
