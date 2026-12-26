import { lazyReady } from "~/shell/lazy-ready";

// The route's own chunk is all that imports this module, so the list of files every page loads first names that one
// small chunk and not the page's whole tree (scripts/budget.mjs). The page's code starts loading as soon as the chunk
// runs, which intent preloading does while the pointer rests on a link to it.
export const EvalsViews = lazyReady<{ org: string; project: string; search: Record<string, unknown> }>(() => import("./views").then((m) => m.EvalsViews));
void Promise.allSettled([EvalsViews.preload()]);
