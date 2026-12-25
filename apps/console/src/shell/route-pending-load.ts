import { lazyPending } from "./lazy-pending";

/** What the router shows for a slow page. It fetches this only when it first needs it, so the sidebar does before, once a page stands. */
export const RoutePending = lazyPending(() => import("./route-pending").then((m) => m.RoutePending));
