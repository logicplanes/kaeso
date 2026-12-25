import { lazy } from "react";
import { lazyReady } from "~/shell/lazy-ready";

// Split from the page for its bundle budget (scripts/budget.mjs). The parts that would move the page draw with it when
// the route's preload brought their code first; the glance keeps its room meanwhile.
export const ShareCard = lazyReady(() => import("./share-card").then((m) => m.ShareCard));
export const Limit = lazyReady(() => import("~/kaeso/overview/limit").then((m) => m.Limit));
export const HomeFigures = lazyReady(() => import("~/kaeso/overview/home-figures").then((m) => m.HomeFigures));
const glance = () => import("./overview-glance");
export const ProjectStep = lazy(() => import("~/kaeso/overview/first-step").then((m) => ({ default: m.ProjectStep })));
export const ProjectGlance = lazy(() => glance().then((m) => ({ default: m.ProjectGlance })));

// A part that fails to load here tries again when the page draws it.
export function preloadProjectOverview(): void {
  void Promise.allSettled([ShareCard.preload(), Limit.preload(), HomeFigures.preload(), glance()]);
}

// Its page's code is here long before its loader runs on a first visit, so the parts are asked for with it.
preloadProjectOverview();
