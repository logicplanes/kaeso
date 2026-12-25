import { lazy } from "react";
import { lazyReady } from "~/shell/lazy-ready";

// Split from the page for its bundle budget (scripts/budget.mjs). The parts that would move the page draw with it when
// the route's preload brought their code first; the glance keeps its room meanwhile.
export const ReleaseBanner = lazyReady(() => import("./release-banner").then((m) => m.ReleaseBanner));
// The route waits for the retiring-models warning's data, so it draws above the figures in the page's first frame; in the
// page's own code it would take 3 kB of the first load.
export const RetiringProjects = lazyReady(() => import("./retiring-projects").then((m) => m.RetiringProjects));
export const CostByProject = lazyReady(() => import("./cost-by-project").then((m) => m.CostByProject));
export const HomeFigures = lazyReady(() => import("~/kaeso/overview/home-figures").then((m) => m.HomeFigures));
const glance = () => import("./org-glance");
export const OrgStep = lazy(() => import("~/kaeso/overview/first-step").then((m) => ({ default: m.OrgStep })));
export const OrgGlance = lazy(() => glance().then((m) => ({ default: m.OrgGlance })));

// A part that fails to load here tries again when the page draws it.
export function preloadOrgOverview(): void {
  void Promise.allSettled([ReleaseBanner.preload(), RetiringProjects.preload(), CostByProject.preload(), HomeFigures.preload(), glance()]);
}

// Its page's code is here long before its loader runs on a first visit, so the parts are asked for with it.
preloadOrgOverview();
