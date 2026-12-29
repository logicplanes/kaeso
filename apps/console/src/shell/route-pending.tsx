import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { useMatch } from "@tanstack/react-router";
import { sessionQuery } from "~/auth/session-queries";
import { t } from "~/i18n";
import { queryClient } from "~/query";
import { SessionPending } from "./pending";
import { PagePending } from "./route-pending-load";

const SHAPE_AFTER = 600;

/**
 * Once it is known who is signed in, the page has a second to come; then the console stands without it (patches/, router-core).
 * The shape beside the sidebar is fetched a little before that, so both stand at once. A page that comes sooner needs none.
 */
function useShapeInTime() {
  const known = useQuery({ ...sessionQuery, enabled: false }, queryClient).isSuccess;
  useEffect(() => {
    if (!known) return;
    const timer = setTimeout(() => void PagePending.preload(), SHAPE_AFTER);
    return () => clearTimeout(timer);
  }, [known]);
}

/** What stands in for a slow route: inside the console its page's frame, and before the console, as on a public page, a card. */
export function RoutePending() {
  useShapeInTime();
  // The router also shows this outside every match, while something above them all still waits.
  const route = useMatch({ strict: false, shouldThrow: false })?.routeId;
  if (route?.startsWith("/_app/")) return <PagePending />;
  // In a small window the shape of the page stands there already (index.html), which only a screen reader has to be told.
  if (document.documentElement.dataset["boot"] && window.matchMedia("(max-width: 959px)").matches)
    return (
      <p role="status" className="sr-only">
        {t("shell.opening", "Opening Kaeso…")}
      </p>
    );
  return <SessionPending />;
}
