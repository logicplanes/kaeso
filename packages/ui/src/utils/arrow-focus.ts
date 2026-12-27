import type { KeyboardEvent } from "react";

const CANDIDATES = 'button, input, select, textarea, a[href], [tabindex], [contenteditable]:not([contenteditable="false"])';

function focusables(container: HTMLElement): HTMLElement[] {
  return [...container.querySelectorAll<HTMLElement>(CANDIDATES)].filter(
    (el) =>
      !el.matches(":disabled") &&
      (el.getAttribute("tabindex") !== "-1" || el.dataset.roving !== undefined) &&
      !el.closest("[inert], [hidden], [aria-hidden='true']") &&
      (typeof el.checkVisibility !== "function" || el.checkVisibility()),
  );
}

// Groups that move their own focus with the arrow keys and keep their own tab stop, such as a Segmented.
const OWN_ARROWS = "[role=radiogroup], [role=tablist]";

/** The controls a roving row moves between, leaving out those inside a group that roves by itself. */
export function rowItems(container: HTMLElement): HTMLElement[] {
  return focusables(container).filter((el) => {
    const group = el.closest(OWN_ARROWS);
    return !group || !container.contains(group);
  });
}

/**
 * What keeps its own tab stop in a roving row: a field one types in, with the button in it. Its arrow keys belong to the caret
 * once something is typed, so Tab has to lead on from it.
 */
export const ownStop = (el: HTMLElement): boolean => el.matches("input, textarea, .material-field *");

/** Left and Right go to the next of `items` that takes the focus, around the ends. */
export function arrowFocus(e: KeyboardEvent<HTMLElement>, items: readonly HTMLElement[]) {
  if (e.defaultPrevented || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
  const target = e.target as HTMLElement;
  if (target.tagName === "INPUT" && (target as HTMLInputElement).value) return;
  const i = items.indexOf(target);
  if (i < 0) return;
  e.preventDefault();
  const step = e.key === "ArrowRight" ? 1 : -1;
  for (let n = 1; n < items.length; n++) {
    const next = items[(((i + step * n) % items.length) + items.length) % items.length];
    next?.focus();
    if (next && document.activeElement === next) return;
  }
}
