import { moveFocus } from "./move-focus.js";

const nameOf = (el: Element) => el.getAttribute("aria-label") ?? el.textContent;

/** The button that does what one that has left the page did: an empty list's action stands on the line over the list once it has a row. */
export const standIn = (gone: Element) =>
  [...document.querySelectorAll<HTMLElement>("button, a")].find((el) => nameOf(el) === nameOf(gone) && !el.closest("[role=dialog]"));

/** Once the page is drawn again: if this has left it, and the focus with it, the focus goes on to what stands in for it. */
export function followFocus(held: Element, app: Element | null): void {
  requestAnimationFrame(() => {
    if (!held.isConnected && app?.isConnected && document.activeElement === document.body) moveFocus(standIn(held));
  });
}
