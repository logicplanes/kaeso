import { useEffect } from "react";

let windows = 0;

/** Counts a window in which something was entered, for `reloadPage`. */
export function useEntered(entered: boolean): void {
  useEffect(() => {
    if (!entered) return;
    windows++;
    return () => void windows--;
  }, [entered]);
}

const ask = (e: Event) => e.preventDefault();

/** Loads the page anew; with something entered in an open window the browser asks first, as it does for a page's own form. */
export function reloadPage(): void {
  if (windows > 0) window.addEventListener("beforeunload", ask, { once: true });
  window.location.reload();
}
