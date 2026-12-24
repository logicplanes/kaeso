import { useMatch } from "@tanstack/react-router";
import { lazyPending } from "./lazy-pending";
import { SessionPending } from "./pending";

export const PagePending = lazyPending(() => import("./page-pending").then((m) => m.PagePending));

/** What stands in for a slow route: inside the console its page's frame, and before the console, as on a public page, a card. */
export function RoutePending() {
  // The router also shows this outside every match, while something above them all still waits.
  const route = useMatch({ strict: false, shouldThrow: false })?.routeId;
  return route?.startsWith("/_app/") ? <PagePending /> : <SessionPending />;
}
