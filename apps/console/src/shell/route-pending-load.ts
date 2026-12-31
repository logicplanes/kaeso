import { lazyPending } from "./lazy-pending";

/** A page's name and shape: what `RoutePending` shows inside the console, and what stands beside another project's name (shown-place.tsx). */
export const PagePending = lazyPending(() => import("./page-pending").then((m) => m.PagePending));

const Pending = lazyPending(() => import("./route-pending").then((m) => m.RoutePending));

let drawable = false;

/**
 * Nothing when a slow page's shape can be drawn, else what settles once it can, and fails where its code can't be fetched. Until
 * then the router leaves the last page where it is (patches/, router-core): taken away for a shape whose code isn't there yet, it
 * would leave an empty place.
 */
const until = () => (drawable ? undefined : Promise.all([Pending.load(), PagePending.load()]).then(() => void (drawable = true)));

/** What the router shows for a slow page. It fetches this only when it first needs it, so the sidebar does before, once a page stands. */
export const RoutePending = Object.assign(Pending, { until });
