import { lazyPending } from "./lazy-pending";

/** What the router shows for a slow page. It fetches this only when it first needs it, so the sidebar does before, once a page stands. */
export const RoutePending = lazyPending(() => import("./route-pending").then((m) => m.RoutePending));

/** A page's name and shape: what `RoutePending` shows inside the console, and what stands beside another project's name (shown-place.tsx). */
export const PagePending = lazyPending(() => import("./page-pending").then((m) => m.PagePending));
