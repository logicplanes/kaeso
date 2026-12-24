import { Suspense, lazy, useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useRouter } from "@tanstack/react-router";
import { closeTopLayer, hasTopLayer } from "@logicplanes/kaeso-ui/utils";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { SignInWhenSessionEnds } from "~/auth/session-end";
import { useSession } from "~/auth/session";
import { useWhatsNewAsked } from "./whats-new-request";
import { ConnectionToast } from "./connection-banner";
import { ShortcutsHost } from "./shortcuts";
import { usePhone } from "./use-phone";
import { FeedbackHost } from "./feedback-host";
import { LocaleSync } from "~/i18n/sync";

export { openFeedback } from "./feedback-host";

function BackScroll() {
  const router = useRouter();
  useEffect(() => {
    let traversal = false;
    router.update({ ...router.options, scrollRestoration: () => traversal, scrollToTopSelectors: ["main > div"] });
    return router.history.subscribe(({ action }) => {
      traversal = action.type !== "PUSH" && action.type !== "REPLACE";
    });
  }, [router]);
  return null;
}

// On a phone the back gesture closes what lies on the page before it leaves the page, as in an app.
function BackClosesLayers() {
  const router = useRouter();
  const phone = usePhone();
  useEffect(() => {
    if (!phone) return;
    return router.history.block({
      blockerFn: ({ action }) => {
        if (action !== "BACK" || !hasTopLayer()) return false;
        // The browser stands on the page before by now, and the router leads it back. Only then may the layer close: one
        // that stands in the address, such as a key's sheet, takes itself out of the entry it is on.
        window.addEventListener("popstate", () => setTimeout(closeTopLayer), { once: true });
        return true;
      },
      enableBeforeUnload: false,
    });
  }, [router, phone]);
  return null;
}

const UsageReportNotice = lazy(() => import("./usage-report-notice"));

// Here rather than beside What's new, so the shell's first load doesn't carry it; it waits until What's new has nothing
// to show, so an upgraded install shows one dialog at a time.
function UsageReportNoticeHost() {
  const pending = useSession().usage_report_notice;
  const news = useQuery({ ...whatsNewQuery, enabled: pending });
  const asked = useWhatsNewAsked();
  const [askedBefore] = useState(asked);
  const [closed, setClosed] = useState(false);
  if (!pending || closed || !news.data || news.data.releases.length > 0 || asked > askedBefore) return null;
  return (
    <Suspense fallback={null}>
      <UsageReportNotice onClose={() => setClosed(true)} />
    </Suspense>
  );
}

export default function ShellListeners() {
  return (
    <>
      <SignInWhenSessionEnds />
      <ConnectionToast />
      <ShortcutsHost />
      <BackScroll />
      <BackClosesLayers />
      <LocaleSync />
      <UsageReportNoticeHost />
      <FeedbackHost />
    </>
  );
}
