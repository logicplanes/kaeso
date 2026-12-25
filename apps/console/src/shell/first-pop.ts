let first: ((e: PopStateEvent) => void) | undefined;

// Browsers call the window's listeners in the order they were added, so this one has to be there before the router's own,
// which is added with its history (router.tsx loads this file first).
window.addEventListener("popstate", (e) => first?.(e));

/** Hears of Back and Forward before the router does, and may keep them from it. */
export function onFirstPop(run: (e: PopStateEvent) => void): () => void {
  first = run;
  return () => {
    if (first === run) first = undefined;
  };
}
