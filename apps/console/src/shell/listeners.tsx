import { Suspense, lazy, useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useRouter } from "@tanstack/react-router";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { SignInWhenSessionEnds } from "~/auth/session-end";
import { useSession } from "~/auth/session";
import { useWhatsNewAsked } from "./whats-new-request";
import { ConnectionToast } from "./connection-banner";
import { ShortcutsHost } from "./shortcuts";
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
      <LocaleSync />
      <UsageReportNoticeHost />
      <FeedbackHost />
    </>
  );
}
