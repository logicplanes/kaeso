import { lazyReady } from "~/shell/lazy-ready";
import type { PromptsSearch } from "./prompts-page";

// The route's own chunk is all that imports this module, so the list of files every page loads first names that one
// small chunk and not the page's whole tree (scripts/budget.mjs). The page's code starts loading as soon as the chunk
// runs, which intent preloading does while the pointer rests on a link to it.
export const PromptsPage = lazyReady<{ org: string; project: string; search: PromptsSearch }>(() => import("./prompts-page").then((m) => m.PromptsPage));
void Promise.allSettled([PromptsPage.preload()]);

export const promptsSearch = (s: Record<string, unknown>): PromptsSearch => ({
  ...(typeof s.prompt === "string" ? { prompt: s.prompt } : {}),
  ...(s.scope === "archived" || s.scope === "all" ? { scope: s.scope } : {}),
  ...(s.add === true || s.add === "true" ? { add: true } : {}),
});
