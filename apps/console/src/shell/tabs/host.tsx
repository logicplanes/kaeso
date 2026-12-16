import { Activity, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore, type RefObject } from "react";
import { createPortal } from "react-dom";
import { RouterContextProvider, RouterProvider, useRouterState } from "@tanstack/react-router";
import { WindowTabs } from "@logicplanes/kaeso-ui";
import { locale, t } from "~/i18n";
import { ShellFrame } from "../app-shell";
import { desktopShell } from "../desktop";
import { pageLabel } from "../page-icon";
import { toast } from "../toast";
import { TabContext } from "./context";
import * as model from "./model";
import type { TabRuntime, TabsStore } from "./store";

const EVENT = "kaeso:shell";

function readLeading(): number {
  const value = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--k-shell-leading"));
  return Number.isFinite(value) ? value : 0;
}

function watchShell(change: () => void) {
  window.addEventListener(EVENT, change);
  return () => window.removeEventListener(EVENT, change);
}

/** Where the window's own buttons end, which the tabs keep clear of while the sidebar is collapsed. */
function useLeading(): number {
  return useSyncExternalStore(watchShell, readLeading);
}

export function copyLink(url: string) {
  void navigator.clipboard.writeText(url).then(() => toast(t("shell.tabs.linkCopied", "Link copied")));
}

// A page is framed once its tab's console layout has loaded, as in a browser: before that its session is unknown, and the
// frame's own queries would fail for a person who isn't signed in instead of the layout sending them to sign in.
function useFramed(rt: TabRuntime): boolean {
  return useRouterState({ router: rt.router, select: (s) => s.matches.some((match) => match.routeId === "/_app" && match.status === "success") });
}

/**
 * The pages of a window's tabs under one frame. The frame (sidebar, palette, dialogs) renders once and follows the tab in
 * front; each tab keeps its own router and history, and up to eight keep their pages rendered, hidden behind the one in
 * front, so switching shows a page as it was left: its filters, its scroll, a request on its way, an answer streaming in.
 */
export function TabsApp({ store }: { store: TabsStore }) {
  const state = useSyncExternalStore(store.subscribe, store.get);
  const active = store.runtime(state.current);
  const framed = useFramed(active);
  const [frameShown, setFrameShown] = useState(framed);
  if (framed && !frameShown) setFrameShown(true);
  const frameSlot = useRef<HTMLDivElement>(null);
  const bareSlot = useRef<HTMLDivElement>(null);
  const leading = useLeading();

  const current = state.current;
  useLayoutEffect(() => store.dispatch((s) => model.titledIn(s, locale())), [store]);
  useLayoutEffect(() => store.restoreScroll(current), [store, current]);
  useEffect(() => store.collect());
  // The window's address is the page in front, so a reload opens it and the app knows the page it shows.
  const href = store.href(state.current);
  useEffect(() => {
    const { pathname, search, hash } = window.location;
    if (pathname + search + hash !== href) window.history.replaceState(window.history.state, "", href);
  }, [href]);

  const pages = state.mounted
    .map((id) => store.runtime(id))
    .filter((rt) => rt.ready)
    .map((rt) => <TabPage key={rt.id} runtime={rt} shown={rt.id === current} frameSlot={frameSlot} bareSlot={bareSlot} />);

  // The bare slot comes first, so it is in place before the pages' layout effects move a page outside the frame into it.
  return (
    <>
      <div ref={bareSlot} className="contents" />
      <RouterContextProvider router={active.router}>
        {frameShown ? (
          <div className="contents" hidden={!framed}>
            <ShellFrame band={<Strip store={store} state={state} />} bandStart={leading}>
              <div ref={frameSlot} className="contents" />
              {pages}
            </ShellFrame>
          </div>
        ) : (
          pages
        )}
      </RouterContextProvider>
    </>
  );
}

interface TabPageProps {
  runtime: TabRuntime;
  shown: boolean;
  frameSlot: RefObject<HTMLDivElement | null>;
  bareSlot: RefObject<HTMLDivElement | null>;
}

function TabPage({ runtime, shown, frameSlot, bareSlot }: TabPageProps) {
  const framed = useFramed(runtime);
  useLayoutEffect(() => {
    const slot = (framed ? frameSlot.current : null) ?? bareSlot.current;
    if (slot && runtime.container.parentNode !== slot) slot.append(runtime.container);
  }, [framed, runtime, frameSlot, bareSlot]);
  // The same element on every render, so a switch only shows or hides the page and never renders it again.
  const page = useMemo(
    () => (
      <TabContext value={runtime.handle}>
        <RouterProvider router={runtime.router} />
      </TabContext>
    ),
    [runtime],
  );
  return createPortal(<Activity mode={shown ? "visible" : "hidden"}>{page}</Activity>, runtime.container, runtime.id);
}

// A tab whose page isn't rendered keeps the title its page gave it; after a change of language it takes the navigation's
// name for its page, if it has one, until the page renders again.
function shownTitle(tab: model.Tab, rendered: boolean): string {
  const stale = !rendered && tab.locale !== undefined && tab.locale !== locale();
  return (stale ? pageLabel(new URL(model.tabHref(tab), "http://tab.example").pathname) : undefined) ?? (tab.title || t("shell.tabs.untitled", "Kaeso"));
}

function Strip({ store, state }: { store: TabsStore; state: model.TabsState }) {
  const tabs = state.tabs.map((tab) => ({
    id: tab.id,
    title: shownTitle(tab, state.mounted.includes(tab.id)),
    icon: tab.icon,
    busy: tab.busy,
  }));
  return (
    <WindowTabs
      tabs={tabs}
      current={state.current}
      onSelect={(id) => store.dispatch((s) => model.select(s, id))}
      onClose={(id) => (state.tabs.length > 1 ? store.dispatch((s) => model.close(s, id)) : desktopShell()?.post({ type: "close-window" }))}
      onNew={() => store.open("/", { atEnd: true })}
      onMove={(id, to) => store.dispatch((s) => model.move(s, id, to))}
      onCloseOthers={(id) => store.dispatch((s) => model.closeOthers(s, id))}
      onDuplicate={(id) => store.dispatch((s) => model.duplicate(s, id))}
      onCopyLink={(id) => copyLink(new URL(store.href(id), window.location.origin).href)}
    />
  );
}
