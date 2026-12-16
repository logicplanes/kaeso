import { pageIcon } from "../page-icon";
import * as model from "./model";
import type { TabsStore } from "./store";

const EVENT = "kaeso:shell";

/** One tab as the app keeps it: enough to draw its menus and to bring the tab back after a relaunch. */
export interface SavedTab {
  id: string;
  url: string;
  title: string;
  busy: boolean;
  scroll: number;
  entries: { url: string; title: string }[];
  index: number;
  /** The language of the title. */
  locale?: string;
}

export interface SavedTabs {
  current: string;
  tabs: SavedTab[];
}

export interface TabsMessage extends SavedTabs {
  type: "tabs";
  closed: number;
  visited: { url: string; title: string }[];
}

/** A path on this console, never another origin's address. */
export function ownPath(value: unknown): string | undefined {
  if (typeof value !== "string" || !value.startsWith("/") || value.startsWith("//") || value.includes("\\")) return undefined;
  return value;
}

export function message(state: model.TabsState): TabsMessage {
  return {
    type: "tabs",
    current: state.current,
    tabs: state.tabs.map((tab) => ({
      id: tab.id,
      url: model.tabHref(tab),
      title: tab.title,
      busy: tab.busy,
      scroll: tab.scroll,
      entries: tab.entries.map((e) => ({ url: e.href, title: e.title })),
      index: tab.index,
      ...(tab.locale ? { locale: tab.locale } : {}),
    })),
    closed: state.closed.length,
    visited: state.visited.map((v) => ({ url: v.href, title: v.title })),
  };
}

function savedTab(value: unknown): model.Tab | undefined {
  if (!value || typeof value !== "object") return undefined;
  const v = value as Record<string, unknown>;
  if (typeof v["id"] !== "string" || !/^[0-9a-f]{8,64}$/.test(v["id"])) return undefined;
  const entries = (Array.isArray(v["entries"]) ? v["entries"] : [])
    .map((e: unknown) => {
      const entry = e as Record<string, unknown> | null;
      const href = ownPath(entry?.["url"]);
      return href ? { href, title: typeof entry?.["title"] === "string" ? entry["title"] : "" } : undefined;
    })
    .filter((e): e is model.TabEntry => !!e)
    .slice(-50);
  const url = ownPath(v["url"]);
  if (!entries.length && url) entries.push({ href: url, title: "" });
  if (!entries.length) return undefined;
  const index = typeof v["index"] === "number" && Number.isInteger(v["index"]) ? Math.max(0, Math.min(v["index"], entries.length - 1)) : entries.length - 1;
  const title = typeof v["title"] === "string" ? v["title"] : "";
  const scroll = typeof v["scroll"] === "number" && Number.isFinite(v["scroll"]) ? Math.max(0, v["scroll"]) : 0;
  const locale = typeof v["locale"] === "string" && /^[A-Za-z]{2,8}(-[A-Za-z0-9]{1,8})*$/.test(v["locale"]) ? v["locale"] : undefined;
  const tab: model.Tab = { id: v["id"], title, ...(locale ? { locale } : {}), busy: false, scroll, entries, index };
  // The app keeps no icons; a tab brought back shows its page's before the page renders again.
  const icon = pageIcon(new URL(model.tabHref(tab), "http://tab.example").pathname);
  return icon ? { ...tab, icon } : tab;
}

/**
 * The window's tabs at start: those the app kept for it, the current one at the page the window opened, which differs from
 * the kept one after a sign-in elsewhere came back; a new window starts with one tab there.
 */
export function startingState(saved: unknown, here: string): model.TabsState {
  const s = saved && typeof saved === "object" ? (saved as Record<string, unknown>) : {};
  const tabs = (Array.isArray(s["tabs"]) ? s["tabs"] : []).map(savedTab).filter((t): t is model.Tab => !!t);
  const unique = tabs.filter((t, i) => tabs.findIndex((o) => o.id === t.id) === i);
  if (!unique.length) return model.initialState([model.makeTab(here)]);
  const state = model.initialState(unique, typeof s["current"] === "string" ? s["current"] : undefined);
  const current = state.tabs.find((t) => t.id === state.current);
  return !current || model.tabHref(current) === here ? state : model.navigated(state, current.id, { type: "PUSH", href: here });
}

export interface Bridge {
  stop: () => void;
}

/** Tells the app about every change to the window's tabs and takes its menus' and buttons' commands. */
export function connectBridge(store: TabsStore, post: (message: Record<string, unknown>) => void, { copyLink }: { copyLink: (url: string) => void }): Bridge {
  let last = "";
  let queued = false;
  const send = () => {
    queued = false;
    const next = message(store.get());
    const json = JSON.stringify(next);
    if (json === last) return;
    last = json;
    post(next as unknown as Record<string, unknown>);
  };
  const unsubscribe = store.subscribe(() => {
    if (queued) return;
    queued = true;
    queueMicrotask(send);
  });
  send();

  const commands = (event: Event) => {
    const detail: unknown = event instanceof CustomEvent ? event.detail : null;
    if (!detail || typeof detail !== "object") return;
    const d = detail as Record<string, unknown>;
    if (d["type"] === "tab") tabCommand(store, d, copyLink);
    if (d["type"] === "history") historyCommand(store, d);
  };
  window.addEventListener(EVENT, commands);

  // ⌘-click and a middle click open a console link in a tab behind this one, ⇧ in front, as in browsers.
  const link = (event: MouseEvent) => {
    const opens = (event.type === "click" && event.button === 0 && event.metaKey) || (event.type === "auxclick" && event.button === 1);
    if (!opens || !(event.target instanceof Element)) return;
    const anchor = event.target.closest<HTMLAnchorElement>("a[href]");
    if (!anchor || anchor.hasAttribute("download")) return;
    const url = new URL(anchor.href, window.location.href);
    if (url.origin !== window.location.origin) return;
    event.preventDefault();
    event.stopPropagation();
    store.open(url.pathname + url.search + url.hash, { inFront: event.shiftKey, title: anchor.textContent.trim() });
  };
  document.addEventListener("click", link, true);
  document.addEventListener("auxclick", link, true);

  let timer: ReturnType<typeof setTimeout> | undefined;
  const scrolled = (event: Event) => {
    const target = event.target;
    if (!(target instanceof HTMLElement) || !target.matches("[data-frame-body]")) return;
    if (!store.active().container.contains(target)) return;
    clearTimeout(timer);
    timer = setTimeout(() => store.scrolled(target.scrollTop), 300);
  };
  document.addEventListener("scroll", scrolled, true);

  return {
    stop: () => {
      unsubscribe();
      clearTimeout(timer);
      window.removeEventListener(EVENT, commands);
      document.removeEventListener("click", link, true);
      document.removeEventListener("auxclick", link, true);
      document.removeEventListener("scroll", scrolled, true);
    },
  };
}

function tabId(store: TabsStore, value: unknown): string {
  return typeof value === "string" && store.get().tabs.some((t) => t.id === value) ? value : store.get().current;
}

function tabCommand(store: TabsStore, d: Record<string, unknown>, copyLink: (url: string) => void) {
  const id = tabId(store, d["id"]);
  switch (d["action"]) {
    case "new":
      store.open(ownPath(d["url"]) ?? "/", { inFront: d["inFront"] !== false, atEnd: d["url"] === undefined });
      return;
    case "close":
      return store.dispatch((s) => model.close(s, id));
    case "close-others":
      return store.dispatch((s) => model.closeOthers(s, id));
    case "reopen":
      return store.dispatch(model.reopen);
    case "duplicate":
      return store.dispatch((s) => model.duplicate(s, id));
    case "next":
      return store.dispatch((s) => model.step(s, 1));
    case "previous":
      return store.dispatch((s) => model.step(s, -1));
    case "select":
      if (typeof d["number"] === "number") return store.dispatch((s) => model.selectNumber(s, d["number"] as number));
      return store.dispatch((s) => model.select(s, id));
    case "copy-link":
      return copyLink(new URL(store.href(id), window.location.origin).href);
  }
}

function historyCommand(store: TabsStore, d: Record<string, unknown>) {
  const { router, history } = store.active();
  switch (d["action"]) {
    case "back":
      return history.back();
    case "forward":
      return history.forward();
    case "go":
      if (typeof d["delta"] === "number" && Number.isInteger(d["delta"]) && d["delta"] !== 0) history.go(d["delta"]);
      return;
    case "open": {
      const href = ownPath(d["url"]);
      if (!href) return;
      const showing = store.get().tabs.find((t) => model.tabHref(t) === href);
      if (showing) return store.dispatch((s) => model.select(s, showing.id));
      void router.navigate({ href });
    }
  }
}
