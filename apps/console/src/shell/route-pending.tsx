import { useMatch } from "@tanstack/react-router";
import { t } from "~/i18n";
import { lazyPending } from "./lazy-pending";
import { SessionPending } from "./pending";

export const PagePending = lazyPending(() => import("./page-pending").then((m) => m.PagePending));

/** What stands in for a slow route: inside the console its page's frame, and before the console, as on a public page, a card. */
export function RoutePending() {
  // The router also shows this outside every match, while something above them all still waits.
  const route = useMatch({ strict: false, shouldThrow: false })?.routeId;
  if (route?.startsWith("/_app/")) return <PagePending />;
  // In a small window the shape of the page stands there already (index.html), which only a screen reader has to be told.
  if (document.documentElement.dataset["boot"] && window.matchMedia("(max-width: 1023px)").matches)
    return (
      <p role="status" className="sr-only">
        {t("shell.opening", "Opening Kaeso…")}
      </p>
    );
  return <SessionPending />;
}
