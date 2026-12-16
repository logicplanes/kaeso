import { createContext, useContext } from "react";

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
