import { lazyReady } from "~/shell/lazy-ready";

// Split from the page for its bundle budget (scripts/budget.mjs). The parts that would move the page draw with it when
// the route's preload brought their code first.
export const ReleaseBanner = lazyReady(() => import("./release-banner").then((m) => m.ReleaseBanner));
export const TodayBoard = lazyReady(() => import("~/kaeso/today/today-board").then((m) => m.TodayBoard));

// A part that fails to load here tries again when the page draws it.
export function preloadOrgOverview(): void {
  void Promise.allSettled([ReleaseBanner.preload(), TodayBoard.preload()]);
}

// Its page's code is here long before its loader runs on a first visit, so the parts are asked for with it.
preloadOrgOverview();
