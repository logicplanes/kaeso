import { useMatch } from "@tanstack/react-router";
import { lazyPending } from "./lazy-pending";
import { SessionPending } from "./pending";

export const PagePending = lazyPending(() => import("./page-pending").then((m) => m.PagePending));

/** What stands in for a slow route: inside the console its page's frame, and before the console, as on a public page, a card. */
export function RoutePending() {
  const route = useMatch({ strict: false }).routeId;
  return route?.startsWith("/_app/") ? <PagePending /> : <SessionPending />;
}
