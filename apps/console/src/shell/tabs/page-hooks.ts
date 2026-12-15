// Kept apart from ./context, which every page's title reads, so they load only with the pages that use them.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTab } from "./context";

/**
 * Runs `cleanup` once the component is gone. A tab behind another keeps its page, so its effects are cleaned up then
 * without the page going: the cleanup waits until the tab closes or the page leaves it, and a stream it would stop keeps going.
 */
export function useUnmount(cleanup: () => void): void {
  const tab = useTab();
  const [key] = useState(() => ({}));
  const latest = useRef(cleanup);
  useLayoutEffect(() => {
    latest.current = cleanup;
  });
  useEffect(() => {
    tab?.release(key);
    return () => {
      if (tab && !tab.shown()) tab.keep(key, () => latest.current());
      else latest.current();
    };
  }, [tab, key]);
}

/** Tells the window's tab that the page is working, such as while the playground answers, so the tab shows a spinner. */
export function usePageBusy(busy: boolean): void {
  const tab = useTab();
  const [key] = useState(() => ({}));
  // Reported while rendering, not from an effect: a tab behind another renders its page but runs none of its effects.
  tab?.working(key, busy);
  useUnmount(() => tab?.working(key, false));
}
