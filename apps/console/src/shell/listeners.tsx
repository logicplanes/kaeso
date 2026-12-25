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

// In a window with tabs the pages behind the one in front take no room.
const pageBody = () => [...document.querySelectorAll<HTMLElement>("main [data-frame-body]")].find((el) => el.checkVisibility?.() ?? true);
/** How long a list may take to come back before its place is given up. */
const PLACE_MS = 6000;

// Back and forward return to the place in the list a person left, also where its rows come from the network again: the
// place is taken once the page is tall enough for it, unless the person has moved on by then.
function BackScroll() {
  const router = useRouter();
  useEffect(() => {
    const places = new Map<string, number>();
    const keyOf = (state: { __TSR_key?: string; key?: string }) => state.__TSR_key ?? state.key ?? "";
    let traversal = false;
    let stop = () => {};
    const leave = router.subscribe("onBeforeNavigate", ({ fromLocation, hrefChanged }) => {
      stop();
      const body = pageBody();
      if (fromLocation && hrefChanged && body) places.set(keyOf(fromLocation.state), body.scrollTop);
    });
    const arrive = router.subscribe("onRendered", ({ toLocation, pathChanged }) => {
      const place = traversal && pathChanged ? places.get(keyOf(toLocation.state)) : undefined;
      if (place) stop = takePlace(place);
    });
    const actions = router.history.subscribe(({ action }) => {
      traversal = action.type !== "PUSH" && action.type !== "REPLACE";
    });
    return () => (stop(), leave(), arrive(), actions());
  }, [router]);
  return null;
}

function takePlace(place: number): () => void {
  const until = performance.now() + PLACE_MS;
  const moved = new AbortController();
  let frame = 0;
  const stop = () => (cancelAnimationFrame(frame), moved.abort());
  for (const type of ["pointerdown", "wheel", "keydown"]) window.addEventListener(type, stop, { signal: moved.signal, capture: true, passive: true });
  let held = 0;
  const step = () => {
    const body = pageBody();
    if (body) {
      // A page still too short for it goes as far as it can, which also has a long list ask for its next rows.
      if (Math.abs(body.scrollTop - place) > 1) body.scrollTop = place;
      else held += 1;
    }
    // Rows that load above may still move it once it's there, so it is held for a few frames.
    if (held > 10 || performance.now() > until) stop();
    else frame = requestAnimationFrame(step);
  };
  step();
  return stop;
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
  // Opened from the home screen or a link, the first page has none before it, so back would leave the console with a layer
  // still open. Once a layer opens there, the browser gets one more entry for the same page. The router doesn't hear of
  // it: it would load the page again, and on a slow line show its loading shape in place of what was just opened.
  useEffect(() => {
    if (!phone) return;
    const state = () => (window.history.state ?? {}) as { __TSR_index?: number; held?: boolean };
    let held = state().held === true;
    const opened = () =>
      setTimeout(() => {
        if (state().held || (state().__TSR_index ?? 0) > 0 || !hasTopLayer()) return;
        held = true;
        History.prototype.pushState.call(window.history, { ...state(), held }, "", window.location.href);
      }, 80);
    const popped = (e: PopStateEvent) => {
      const from = held;
      held = state().held === true;
      if (!from || held || (state().__TSR_index ?? 0) > 0) return;
      e.stopImmediatePropagation();
      // With nothing left to close, the person wants to leave, and the first entry would only show the same page again.
      if (!closeTopLayer()) window.history.back();
    };
    document.addEventListener("click", opened, true);
    window.addEventListener("popstate", popped, true);
    return () => {
      document.removeEventListener("click", opened, true);
      window.removeEventListener("popstate", popped, true);
    };
  }, [phone]);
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
