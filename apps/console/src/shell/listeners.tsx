import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useRouter } from "@tanstack/react-router";
import { CommandPalettePending } from "@logicplanes/kaeso-ui";
import { closeTopLayer, hasTopLayer } from "@logicplanes/kaeso-ui/utils";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { SignInWhenSessionEnds } from "~/auth/session-end";
import { useSession } from "~/auth/session";
import { useWhatsNewAsked } from "./whats-new-request";
import { ConnectionToast } from "./connection-banner";
import { onFirstPop } from "./first-pop";
import { waiting } from "./palette-store";
import { drawnAnew, entryKey, notePlaces, pageBody, places } from "./places";
import { ShortcutsHost } from "./shortcuts";
import { useBar } from "./use-phone";
import { FeedbackHost } from "./feedback-host";
import { LocaleSync } from "~/i18n/sync";
import { t } from "~/i18n";
import { Late, onPartMissing } from "~/shell/late";
import { lazyReady } from "./lazy-ready";
import { MISSING_PART, missingHint, missingTitle } from "./missing-part";
import { preloadMissing } from "./missing";
import { wasUpdated } from "./newer";
import { reloadPage } from "~/kaeso/entered";
import { toast } from "./toast";

export { openFeedback } from "./feedback-host";

waiting.Window = CommandPalettePending;

/** How long a list may take to come back before its place is given up. */
const PLACE_MS = 6000;

// Back and forward return to the place in the list a person left, also where its rows come from the network again: the
// place is taken once the page is tall enough for it, unless the person has moved on by then.
const PLACES = "kaeso:places";
const PLACES_KEPT = 60;
// A reload keeps the entries of the history and their keys, and so the places too: before those noted since.
const noted = [...places];
places.clear();
for (const [key, place] of [...savedPlaces(), ...noted]) {
  places.delete(key);
  places.set(key, place);
}

function savedPlaces(): [string, number][] {
  try {
    return JSON.parse(sessionStorage.getItem(PLACES) ?? "[]") as [string, number][];
  } catch {
    return [];
  }
}

function BackScroll() {
  const router = useRouter();
  useEffect(() => {
    notePlaces(router);
    // True until the history says otherwise: a move from before this was loaded wasn't heard, and only an entry left before has a place.
    let traversal = true;
    let stop = () => {};
    // The place that is being taken again. Whoever leaves before the list has grown as long as it was left it there, not halfway.
    let taking: { key: string; place: number } | undefined;
    const leave = router.subscribe("onBeforeNavigate", ({ fromLocation, hrefChanged }) => {
      if (taking && hrefChanged && fromLocation && entryKey(fromLocation.state) === taking.key) places.set(taking.key, taking.place);
      stop();
    });
    const arrived = (key: string) => {
      const place = places.get(key);
      places.delete(key);
      if (!place) return;
      taking = { key, place };
      stop = takePlace(place, () => (taking = undefined));
    };
    const arrive = router.subscribe("onRendered", ({ toLocation, pathChanged }) => {
      if (traversal && (pathChanged || drawnAnew())) arrived(entryKey(toLocation.state));
    });
    // Right after a reload, someone may have gone back before this was loaded. A page still on its way is heard of above.
    const { location, resolvedLocation } = router.state;
    if (resolvedLocation && entryKey(location.state) === entryKey(resolvedLocation.state) && !pageBody()?.scrollTop) arrived(entryKey(location.state));
    const actions = router.history.subscribe(({ action }) => {
      traversal = action.type !== "PUSH" && action.type !== "REPLACE";
    });
    const save = () => {
      try {
        sessionStorage.setItem(PLACES, JSON.stringify([...places].slice(-PLACES_KEPT)));
      } catch {
        // Without storage, a reload starts at the top.
      }
    };
    window.addEventListener("pagehide", save);
    return () => (stop(), leave(), arrive(), actions(), window.removeEventListener("pagehide", save));
  }, [router]);
  return null;
}

function takePlace(place: number, done: () => void): () => void {
  const until = performance.now() + PLACE_MS;
  const moved = new AbortController();
  let frame = 0;
  const stop = () => (cancelAnimationFrame(frame), moved.abort(), done());
  for (const type of ["pointerdown", "wheel", "keydown"]) window.addEventListener(type, stop, { signal: moved.signal, capture: true, passive: true });
  let held = 0;
  let calm = 0;
  let last = -1;
  const step = () => {
    const body = pageBody();
    if (body) {
      // A page still too short for it goes as far as it can, which also has a long list ask for its next rows.
      if (Math.abs(body.scrollTop - place) > 1) body.scrollTop = place;
      else held += 1;
      // One that has become shorter for good, with nothing on its way, is left alone at its end.
      calm = body.scrollTop === last && !body.querySelector('[aria-busy="true"], [role="status"]') ? calm + 1 : 0;
      last = body.scrollTop;
    }
    // Rows that load above may still move it once it's there, so it is held for a few frames.
    if (held > 10 || calm > 60 || performance.now() > until) stop();
    else frame = requestAnimationFrame(step);
  };
  step();
  return stop;
}

const hasWindow = () => !!document.querySelector("[data-phone-layer][data-open]:is([role=alertdialog], :has([data-dialog-frame]))");

// Back closes the window or the question on the page before it leaves the page: a window asks first when something was entered,
// and a question is answered with Cancel. On a phone,
// where back is a gesture, it closes whatever lies on the page, as in an app.
function BackClosesLayers() {
  const router = useRouter();
  const phone = useBar();
  useEffect(() => {
    return router.history.block({
      blockerFn: ({ action }) => {
        if (action !== "BACK" || !(phone ? hasTopLayer() : hasWindow())) return false;
        // The browser stands on the page before by now, and the router leads it back. Only then may the layer close: one
        // that stands in the address, such as a key's sheet, takes itself out of the entry it is on.
        window.addEventListener("popstate", () => setTimeout(closeTopLayer), { once: true });
        return true;
      },
      enableBeforeUnload: false,
    });
  }, [router, phone]);
  // Opened from the home screen or a link, the first page has none before it, so back would leave the console with a layer
  // still open. Once a layer opens there, the browser gets one more entry for the same page, and back from it closes the
  // layer and goes forward to it again. The router hears of none of this: it would load the page anew.
  useEffect(() => {
    if (!phone) return;
    // An entry the router didn't make has none.
    const state = () => (window.history.state ?? {}) as { __TSR_index?: number; held?: boolean };
    const first = () => !state().__TSR_index;
    let held = first() && state().held === true;
    let returning = false;
    const hold = (add: "pushState" | "replaceState") => {
      held = true;
      History.prototype[add].call(window.history, { ...state(), held }, "", window.location.href);
    };
    // While the router undoes a back that a layer refused, the browser stands on the entry before for a moment, which may be
    // the first one; the page that shows is still the one after it.
    const onFirst = () => first() && !(router.history.location.state as { __TSR_index?: number }).__TSR_index;
    // Not while the browser is on its way forward either: a new entry there takes the way from it, and the back is lost.
    const look = () => void (!held && !returning && onFirst() && hasTopLayer() && hold("pushState"));
    const layers = new MutationObserver(look);
    layers.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-open"] });
    look();
    const popped = onFirstPop((e) => {
      if (returning) {
        returning = false;
        held = true;
        e.stopImmediatePropagation();
        setTimeout(closeTopLayer);
        return;
      }
      const from = held;
      held = first() && state().held === true;
      if (!from || held || !first()) return;
      e.stopImmediatePropagation();
      returning = hasTopLayer();
      if (returning) return window.history.forward();
      // With nothing left to close, the person wants to leave, and the first entry would only show the same page again. Where
      // there is nothing before it, as from the home screen, they stay: then its address is the page's own.
      const { href, state: own } = router.history.location;
      History.prototype.replaceState.call(window.history, { ...own, held: false }, "", href);
      window.history.back();
    });
    const moved = router.history.subscribe(({ action }) => {
      // A page that changes its address in place writes the entry anew, once this call is over.
      if (action.type === "REPLACE" && held) setTimeout(() => first() && !state().held && hold("replaceState"));
      // A new page takes the way forward from the browser too, so nothing is waited for any more.
      if (action.type === "PUSH") held = returning = false;
    });
    return () => (layers.disconnect(), popped(), moved());
  }, [router, phone]);
  return null;
}

function MissingPartNotice() {
  useEffect(() => void Promise.allSettled([preloadMissing()]), []);
  useEffect(() => {
    // A part that comes while the server is still asked about an update takes back what would be said then.
    let said = 0;
    onPartMissing(
      () => {
        const now = ++said;
        void wasUpdated().then((updated) => {
          if (now !== said) return;
          toast.warning(missingTitle(), {
            id: MISSING_PART,
            description: missingHint(updated),
            timeout: 0,
            action: { label: t("shell.late.reload", "Reload"), onClick: reloadPage },
          });
        });
      },
      () => {
        said++;
        toast.dismiss(MISSING_PART);
      },
    );
  }, []);
  return null;
}

const UsageReportNotice = lazyReady(() => import("./late-windows").then(async (late) => (await late.usageReportNotice()).default));

// Here rather than beside What's new, so the shell's first load doesn't carry it; it waits until What's new has nothing
// to show, so an upgraded install shows one dialog at a time. The first request that goes through makes it due, often
// while someone reads the answer: it asks only where it was due when the console opened, so at their next visit.
function UsageReportNoticeHost() {
  const due = useSession().usage_report_notice;
  const [dueAtOpening] = useState(due);
  const pending = due && dueAtOpening;
  const news = useQuery({ ...whatsNewQuery, enabled: pending });
  const asked = useWhatsNewAsked();
  const [askedBefore] = useState(asked);
  const [closed, setClosed] = useState(false);
  if (!pending || closed || !news.data || news.data.releases.length > 0 || asked > askedBefore) return null;
  return (
    <Late>
      <UsageReportNotice onClose={() => setClosed(true)} />
    </Late>
  );
}

export default function ShellListeners() {
  return (
    <>
      <SignInWhenSessionEnds />
      <ConnectionToast />
      <MissingPartNotice />
      <ShortcutsHost />
      <BackScroll />
      <BackClosesLayers />
      <LocaleSync />
      <UsageReportNoticeHost />
      <FeedbackHost />
    </>
  );
}
