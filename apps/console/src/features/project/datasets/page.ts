import { lazyReady } from "~/shell/lazy-ready";
import type { DatasetsSearch } from "./datasets-page";

// The route's own chunk is all that imports this module, so the list of files every page loads first names that one
// small chunk and not the page's whole tree (scripts/budget.mjs). The page's code starts loading as soon as the chunk
// runs, which intent preloading does while the pointer rests on a link to it.
export const DatasetsPage = lazyReady<{ org: string; project: string; search: DatasetsSearch }>(() => import("./datasets-page").then((m) => m.DatasetsPage));
void DatasetsPage.preload();

export const datasetsSearch = (s: Record<string, unknown>): DatasetsSearch => ({
  ...(typeof s.dataset === "string" ? { dataset: s.dataset } : {}),
  ...(s.scope === "archived" || s.scope === "all" ? { scope: s.scope } : {}),
  ...(s.add === true || s.add === "true" ? { add: true } : {}),
});
