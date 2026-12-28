import type { AnyRouter } from "@tanstack/react-router";

/** What scrolls on the page people see. While a page loads, the one before it may still be in the document, hidden and without a place. */
export const pageBody = () => [...document.querySelectorAll<HTMLElement>("main [data-frame-body]")].find((body) => body.checkVisibility?.() ?? true) ?? null;
export const entryKey = (state: { __TSR_key?: string }) => String(state.__TSR_key);

/** Where the pages people left were scrolled, by the key of their entry in the history. */
export const places = new Map<string, number>();

// The page being left, until the next one has loaded. For the router people are still on it then, though the shape of the next
// one may stand in its place: what is read off the screen is no longer where it was, and going back to it is no change of the path.
let left: { key: string; body: HTMLElement } | undefined;
let anew = false;
let noted: AnyRouter | undefined;

/** Whether the page that has just loaded was drawn anew, or another entry of the history was reached, though its path is the one people were leaving. */
export const drawnAnew = () => anew;

/** Notes the places from the first page on: whoever leaves it at once has read there too. The shell's listeners, which come later, take them again. */
export function notePlaces(router: AnyRouter) {
  if (noted === router) return;
  noted = router;
  router.subscribe("onBeforeNavigate", ({ fromLocation, hrefChanged, pathChanged }) => {
    const body = pageBody();
    if (!fromLocation || !hrefChanged || !body) return;
    const key = entryKey(fromLocation.state);
    if (left?.key === key && left.body !== body) return;
    places.delete(key);
    places.set(key, body.scrollTop);
    left = pathChanged ? { key, body } : undefined;
  });
  router.subscribe("onRendered", ({ toLocation }) => {
    const key = entryKey(toLocation.state);
    anew = !!left && (left.key !== key || left.body !== pageBody());
    // People never left it after all, so nothing is to be taken again.
    if (left?.key === key && !anew) places.delete(key);
    left = undefined;
  });
}
