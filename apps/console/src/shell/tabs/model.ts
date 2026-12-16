import type { IconData } from "@logicplanes/kaeso-ui";

/** One place in a tab's own history: where it was and what the page was called there. */
export interface TabEntry {
  href: string;
  title: string;
}

export interface Tab {
  id: string;
  title: string;
  /** The language of `title`, which a tab whose page isn't rendered keeps until its page renders again. */
  locale?: string | undefined;
  icon?: IconData | undefined;
  busy: boolean;
  /** How far the page was scrolled when the tab was last left. */
  scroll: number;
  /** The tab's own back and forward list; `index` is where the tab is in it. */
  entries: TabEntry[];
  index: number;
}

export interface VisitedPage {
  href: string;
  title: string;
  icon?: IconData | undefined;
}

export interface TabsState {
  tabs: Tab[];
  current: string;
  /** The tabs whose pages stay rendered, the one shown last at the end. */
  mounted: string[];
  /** Closed tabs, the last closed at the end, with the place each had. */
  closed: { tab: Tab; index: number }[];
  /** The pages opened in any tab, the latest first. */
  visited: VisitedPage[];
}

/** At most this many tabs keep their pages rendered; an older one renders again from the cache when it is chosen. */
export const MOUNTED = 8;
export const CLOSED = 20;
export const VISITED = 15;

export function newTabId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(12));
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

export function tabHref(tab: Tab): string {
  return tab.entries[tab.index]?.href ?? "/";
}

export function makeTab(href: string, { id = newTabId(), title = "", icon, scroll = 0 }: Partial<Pick<Tab, "id" | "title" | "icon" | "scroll">> = {}): Tab {
  return { id, title, ...(icon ? { icon } : {}), busy: false, scroll, entries: [{ href, title }], index: 0 };
}

export function initialState(tabs: Tab[], current?: string): TabsState {
  const first = tabs[0];
  if (!first) throw new Error("a window has at least one tab");
  const chosen = tabs.find((t) => t.id === current)?.id ?? first.id;
  return { tabs, current: chosen, mounted: [chosen], closed: [], visited: [] };
}

function show(mounted: string[], id: string): string[] {
  const next = [...mounted.filter((m) => m !== id), id];
  while (next.length > MOUNTED) next.splice(0, 1);
  return next;
}

/** Keeps a tab rendered without showing it, behind the most recent ones, so it loads while another is in front. */
function keepBehind(mounted: string[], id: string, current: string): string[] {
  const next = [id, ...mounted.filter((m) => m !== id)];
  while (next.length > MOUNTED) {
    next.splice(
      next.findIndex((m) => m !== current && m !== id),
      1,
    );
  }
  return next;
}

export function select(state: TabsState, id: string | undefined): TabsState {
  const tab = state.tabs.find((t) => t.id === id);
  if (!tab) return state;
  if (state.current === tab.id && state.mounted.at(-1) === tab.id) return state;
  return { ...state, current: tab.id, mounted: show(state.mounted, tab.id) };
}

/** A tab opens right after the one it came from, as a link's does in a browser; one of its own opens at the end, where + is. */
export function open(
  state: TabsState,
  tab: Tab,
  { after = state.current, inFront = true, atEnd = false }: { after?: string; inFront?: boolean; atEnd?: boolean } = {},
): TabsState {
  const at = atEnd ? -1 : state.tabs.findIndex((t) => t.id === after);
  const tabs = [...state.tabs];
  tabs.splice(at === -1 ? tabs.length : at + 1, 0, tab);
  const next = { ...state, tabs };
  return inFront ? select(next, tab.id) : { ...next, mounted: keepBehind(state.mounted, tab.id, state.current) };
}

/** Closing the tab in front shows the one after it, or the one before at the end, as browsers do. */
export function close(state: TabsState, id: string): TabsState {
  const index = state.tabs.findIndex((t) => t.id === id);
  const tab = state.tabs[index];
  if (!tab || state.tabs.length === 1) return state;
  const tabs = state.tabs.filter((t) => t.id !== id);
  const closed = [...state.closed, { tab: { ...tab, busy: false }, index }].slice(-CLOSED);
  const mounted = state.mounted.filter((m) => m !== id);
  const next = { ...state, tabs, closed, mounted };
  if (state.current !== id) return next;
  return select(next, tabs.map((t) => t.id)[Math.min(index, tabs.length - 1)]);
}

export function closeOthers(state: TabsState, id: string): TabsState {
  return state.tabs.filter((t) => t.id !== id).reduce((s, t) => close(s, t.id), select(state, id));
}

export function reopen(state: TabsState): TabsState {
  const last = state.closed.at(-1);
  if (!last) return state;
  const tabs = [...state.tabs];
  tabs.splice(Math.min(last.index, tabs.length), 0, last.tab);
  return select({ ...state, tabs, closed: state.closed.slice(0, -1) }, last.tab.id);
}

export function duplicate(state: TabsState, id: string): TabsState {
  const tab = state.tabs.find((t) => t.id === id);
  if (!tab) return state;
  return open(state, { ...tab, id: newTabId(), busy: false, entries: tab.entries.map((e) => ({ ...e })) }, { after: id, inFront: true });
}

/** Moves a tab to another place in the row, `to` counted in the row without it. */
export function move(state: TabsState, id: string, to: number): TabsState {
  const tab = state.tabs.find((t) => t.id === id);
  if (!tab) return state;
  const rest = state.tabs.filter((t) => t.id !== id);
  const at = Math.max(0, Math.min(to, rest.length));
  if (state.tabs[at] === tab) return state;
  rest.splice(at, 0, tab);
  return { ...state, tabs: rest };
}

/** ⌘1 to ⌘8 choose a tab by its place, ⌘9 the last one, as in browsers. */
export function selectNumber(state: TabsState, number: number): TabsState {
  const ids = state.tabs.map((t) => t.id);
  return select(state, number >= 9 ? ids.at(-1) : ids[number - 1]);
}

export function step(state: TabsState, by: 1 | -1): TabsState {
  const ids = state.tabs.map((t) => t.id);
  return select(state, ids[(ids.indexOf(state.current) + by + ids.length) % ids.length]);
}

export type HistoryMove = { type: "PUSH" | "REPLACE"; href: string } | { type: "MOVE"; index: number };

/** Follows the tab's own history as its router moves through it. */
export function navigated(state: TabsState, id: string, move: HistoryMove): TabsState {
  return update(state, id, (tab) => {
    if (move.type === "MOVE") {
      const index = Math.max(0, Math.min(move.index, tab.entries.length - 1));
      return index === tab.index ? tab : { ...tab, index, scroll: 0, title: tab.entries[index]?.title || tab.title };
    }
    if (move.type === "REPLACE") {
      if (tab.entries[tab.index]?.href === move.href) return tab;
      return { ...tab, entries: tab.entries.map((e, i) => (i === tab.index ? { ...e, href: move.href } : e)) };
    }
    const entries = [...tab.entries.slice(0, tab.index + 1), { href: move.href, title: "" }];
    return { ...tab, entries, index: entries.length - 1, scroll: 0 };
  });
}

export interface PageReport {
  title: string;
  icon?: IconData | undefined;
  locale?: string | undefined;
}

/** A page names itself once it has loaded; the tab and its place in the history take the name, and the visited pages list it. */
export function reported(state: TabsState, id: string, report: PageReport): TabsState {
  const tab = state.tabs.find((t) => t.id === id);
  if (!tab) return state;
  const href = tabHref(tab);
  const same = tab.title === report.title && tab.icon === report.icon && tab.locale === report.locale && tab.entries[tab.index]?.title === report.title;
  const next = same
    ? state
    : update(state, id, (t) => ({
        ...t,
        title: report.title,
        locale: report.locale,
        ...(report.icon ? { icon: report.icon } : { icon: undefined }),
        entries: t.entries.map((e, i) => (i === t.index ? { ...e, title: report.title } : e)),
      }));
  if (next.visited[0]?.href === href && next.visited[0]?.title === report.title) return next;
  const page: VisitedPage = { href, title: report.title, ...(report.icon ? { icon: report.icon } : {}) };
  return { ...next, visited: [page, ...next.visited.filter((v) => v.href !== href)].slice(0, VISITED) };
}

/** Tabs the app brought back have titles in the language the window opens in. */
export function titledIn(state: TabsState, locale: string): TabsState {
  if (state.tabs.every((t) => t.locale !== undefined)) return state;
  return { ...state, tabs: state.tabs.map((t) => (t.locale === undefined ? { ...t, locale } : t)) };
}

export function busy(state: TabsState, id: string, working: boolean): TabsState {
  return update(state, id, (tab) => (tab.busy === working ? tab : { ...tab, busy: working }));
}

export function scrolled(state: TabsState, id: string, scroll: number): TabsState {
  return update(state, id, (tab) => (tab.scroll === scroll ? tab : { ...tab, scroll }));
}

function update(state: TabsState, id: string, change: (tab: Tab) => Tab): TabsState {
  let changed = false;
  const tabs = state.tabs.map((t) => {
    if (t.id !== id) return t;
    const next = change(t);
    changed = next !== t;
    return next;
  });
  return changed ? { ...state, tabs } : state;
}
