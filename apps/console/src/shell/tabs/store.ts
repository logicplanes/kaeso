import { createMemoryHistory, type RouterHistory } from "@tanstack/react-router";
import { locale } from "~/i18n";
import { createAppRouter, type AppRouter } from "~/router";
import { pageIcon } from "../page-icon";
import type { TabHandle } from "./context";
import * as model from "./model";

export interface TabRuntime {
  id: string;
  router: AppRouter;
  history: RouterHistory;
  /** Where React draws the tab's page; it moves between the frame and the window as the page needs the frame or not. */
  container: HTMLDivElement;
  handle: TabHandle;
  /** False until a tab opened behind another has loaded, so its page renders once, with its data, while hidden. */
  ready: boolean;
  kept: Map<object, () => void>;
  working: Map<object, boolean>;
  stop: () => void;
}

export type TabsStore = ReturnType<typeof createTabsStore>;

const SCROLLER = "[data-frame-body]";

/** Whether the page at `pathname` sits in the app's frame, beside the sidebar, or fills the window, as sign-in does. */
export function isFramed(router: AppRouter, pathname: string): boolean {
  return router.getMatchedRoutes(pathname)[0].some((route) => route.id === "/_app");
}

const nothing = () => undefined;

export function createTabsStore(initial: model.TabsState) {
  let state = initial;
  const listeners = new Set<() => void>();
  const runtimes = new Map<string, TabRuntime>();
  const titles = new Map<string, string>();
  let pending: (() => void)[] = [];

  const scroller = (id: string) => runtimes.get(id)?.container.querySelector<HTMLElement>(SCROLLER) ?? null;

  function emit() {
    const tab = state.tabs.find((t) => t.id === state.current);
    const title = titles.get(state.current) ?? (tab?.title ? `${tab.title} · Kaeso` : "");
    if (title && document.title !== title) document.title = title;
    for (const listener of listeners) listener();
  }

  function set(next: model.TabsState) {
    if (next === state) return;
    const leaving = state.current;
    if (next.current !== leaving && next.tabs.some((t) => t.id === leaving)) {
      const body = scroller(leaving);
      if (body) next = model.scrolled(next, leaving, Math.round(body.scrollTop));
    }
    state = next;
    for (const id of state.mounted) runtime(id);
    emit();
  }

  // A page reports while React renders it; the store takes the report once that render is over.
  function later(change: () => void) {
    pending.push(change);
    if (pending.length > 1) return;
    queueMicrotask(() => {
      const due = pending;
      pending = [];
      for (const run of due) run();
    });
  }

  function runtime(id: string): TabRuntime {
    const existing = runtimes.get(id);
    if (existing) return existing;
    const tab = state.tabs.find((t) => t.id === id);
    if (!tab) throw new Error(`no tab ${id}`);
    const history = createMemoryHistory({ initialEntries: tab.entries.map((e) => e.href), initialIndex: tab.index });
    // createMemoryHistory takes an initialIndex of 0 for none and starts at the last entry.
    if (tab.index === 0 && tab.entries.length > 1) history.go(-(tab.entries.length - 1));
    const router = createAppRouter({ history });
    const container = document.createElement("div");
    container.style.display = "contents";
    container.dataset["tab"] = id;
    const kept = new Map<object, () => void>();
    const working = new Map<object, boolean>();
    const handle: TabHandle = {
      id,
      shown: () => state.current === id,
      pathname: () => router.state.location.pathname,
      report: (title, documentTitle) =>
        later(() => {
          if (!runtimes.has(id)) return;
          const changed = titles.get(id) !== documentTitle;
          titles.set(id, documentTitle);
          const next = model.reported(state, id, { title, icon: pageIcon(router.state.location.pathname), locale: locale() });
          if (next !== state) set(next);
          else if (changed) emit();
        }),
      working: (key, busy) => {
        if (busy) working.set(key, true);
        else working.delete(key);
        later(() => set(model.busy(state, id, working.size > 0)));
      },
      keep: (key, cleanup) => kept.set(key, cleanup),
      release: (key) => kept.delete(key),
    };
    const unsubscribe = history.subscribe(({ location, action }) => {
      const move: model.HistoryMove =
        action.type === "PUSH" || action.type === "REPLACE" ? { type: action.type, href: location.href } : { type: "MOVE", index: location.state.__TSR_index };
      set(model.navigated(state, id, move));
    });
    const made: TabRuntime = {
      id,
      router,
      history,
      container,
      handle,
      ready: id === state.current,
      kept,
      working,
      stop: () => {
        unsubscribe();
        for (const cleanup of kept.values()) cleanup();
        kept.clear();
        container.remove();
        history.destroy();
      },
    };
    runtimes.set(id, made);
    if (!made.ready)
      void router.load().finally(() => {
        made.ready = true;
        emit();
      });
    return made;
  }

  function dispatch(change: (s: model.TabsState) => model.TabsState) {
    set(change(state));
  }

  for (const id of state.mounted) runtime(id);

  return {
    get: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    runtime,
    active: () => runtime(state.current),
    /** The routers of the tabs whose pages are rendered, in front or hidden. */
    routers: () => state.mounted.map((id) => runtime(id).router),
    dispatch,
    href: (id: string) => {
      const tab = state.tabs.find((t) => t.id === id);
      return tab ? model.tabHref(tab) : "/";
    },
    open(href: string, { inFront = true, title = "", after }: { inFront?: boolean; title?: string; after?: string } = {}) {
      const tab = model.makeTab(href, { title, icon: pageIcon(new URL(href, "http://tab.example").pathname) });
      dispatch((s) => model.open(s, tab, { inFront, ...(after ? { after } : {}) }));
      return tab.id;
    },
    /** Lets go of the pages of tabs that are closed or no longer kept rendered, once React has taken them out. */
    collect() {
      for (const [id, rt] of runtimes) {
        if (state.mounted.includes(id)) continue;
        rt.stop();
        runtimes.delete(id);
        if (!state.tabs.some((t) => t.id === id)) titles.delete(id);
      }
    },
    /** Scrolls the tab in front back to where it was left, waiting for a page that renders again to grow tall enough. */
    restoreScroll(id: string): () => void {
      const tab = state.tabs.find((t) => t.id === id);
      const top = tab?.scroll ?? 0;
      const container = runtimes.get(id)?.container;
      if (!container || top <= 0) return nothing;
      const apply = () => {
        const body = container.querySelector<HTMLElement>(SCROLLER);
        if (!body || body.scrollHeight - body.clientHeight < top) return false;
        body.scrollTop = top;
        return true;
      };
      if (apply()) return nothing;
      const watch = new MutationObserver(() => {
        if (apply()) stop();
      });
      const timer = setTimeout(() => stop(), 3000);
      const stop = () => {
        watch.disconnect();
        clearTimeout(timer);
      };
      watch.observe(container, { childList: true, subtree: true, attributes: true, attributeFilter: ["style", "class"] });
      return stop;
    },
    /** The current page's scroll, kept as it changes so a relaunch or a page rendered again comes back to it. */
    scrolled(top: number) {
      dispatch((s) => model.scrolled(s, s.current, Math.round(top)));
    },
  };
}
