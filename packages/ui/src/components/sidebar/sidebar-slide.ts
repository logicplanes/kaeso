import { holdResizes } from "../../utils/observe-resize.js";

export const reducedMotion = () => typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
const offsetX = (el: HTMLElement) => {
  const transform = getComputedStyle(el).transform;
  return !transform || transform === "none" || typeof DOMMatrixReadOnly === "undefined" ? 0 : new DOMMatrixReadOnly(transform).m41;
};
const ms = (v: string) => (parseFloat(v) || 0) * (/\ds\s*$/.test(v) ? 1000 : 1);

export const slideTiming = (el: HTMLElement, duration = "--k-duration-sheet") => {
  const style = getComputedStyle(el);
  return { duration: ms(style.getPropertyValue(duration)), easing: style.getPropertyValue("--k-ease-drawer").trim() || "ease-out" };
};

// `.sidebar-motion`, `[data-sidebar-root]` and `[data-collapsed]` are read by apps people have installed: they keep their names.
// The column changes size once and the sidebar and the page slide into place on the compositor: animating the
// column's width instead lays the whole page out again, and runs every resize observer in it, on every frame.
export function slideColumn(column: HTMLElement, panel: HTMLElement, from: number, to: number, hidden: boolean, panelWidth: number, duration?: string) {
  if (typeof panel.animate !== "function") return;
  const timing = slideTiming(column, duration);
  const frame = column.closest("[data-app-frame]");
  // A page inside another app frame (an embedded preview) already moves with the column that holds it.
  const pages = [...(frame ?? column.ownerDocument).querySelectorAll<HTMLElement>("[data-sidebar-follows]")].filter(
    (el) => el.closest("[data-app-frame]") === frame,
  );
  for (const page of pages) {
    const at = offsetX(page) + from - to;
    for (const running of page.getAnimations()) running.cancel();
    holdResizes(page.animate([{ transform: `translateX(${at}px)` }, { transform: "translateX(0)" }], timing).finished);
  }
  const running = panel.getAnimations();
  const at = running.length ? offsetX(panel) : hidden ? 0 : -panelWidth;
  for (const r of running) r.cancel();
  column.setAttribute("data-sliding", "");
  const slide = panel.animate([{ transform: `translateX(${at}px)` }, { transform: `translateX(${hidden ? -panelWidth : 0}px)` }], {
    ...timing,
    fill: "forwards",
  });
  slide.onfinish = () => {
    column.removeAttribute("data-sliding");
    slide.cancel();
  };
}
