import type { DesktopTabs } from "../desktop";
import { connectBridge, startingState } from "./bridge";
import { copyLink, TabsApp } from "./host";
import { createTabsStore } from "./store";

export function startWindowTabs(tabs: DesktopTabs, post: (message: Record<string, unknown>) => void) {
  const { pathname, search, hash } = window.location;
  const store = createTabsStore(startingState(tabs.saved, pathname + search + hash));
  connectBridge(store, post, { copyLink });
  return { router: store.active().router, routers: store.routers, view: <TabsApp store={store} /> };
}
