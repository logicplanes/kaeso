import { lazyReady } from "~/shell/lazy-ready";

// Split from the page for its bundle budget (scripts/budget.mjs). The parts that would move the page draw with it when
// the route's preload brought their code first.
export const ShareCard = lazyReady(() => import("./share-card").then((m) => m.ShareCard));
export const TodayBoard = lazyReady(() => import("~/kaeso/today/today-board").then((m) => m.TodayBoard));

// A part that fails to load here tries again when the page draws it.
export function preloadProjectOverview(): void {
  void Promise.allSettled([ShareCard.preload(), TodayBoard.preload()]);
}

// Its page's code is here long before its loader runs on a first visit, so the parts are asked for with it.
preloadProjectOverview();
