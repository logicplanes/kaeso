import { createContext, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";

/** What a page in a window's tab reaches of its tab; null outside tabs, as in a browser. */
export interface TabHandle {
  id: string;
  /** Whether the tab is in front; read while an effect is cleaned up, to tell a page only hidden from one that is gone. */
  shown(): boolean;
  pathname(): string;
  report(title: string, documentTitle: string): void;
  working(key: object, busy: boolean): void;
  keep(key: object, cleanup: () => void): void;
  release(key: object): void;
}

export const TabContext = createContext<TabHandle | null>(null);

export function useTab(): TabHandle | null {
  return useContext(TabContext);
}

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
