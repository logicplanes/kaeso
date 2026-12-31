import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useRouter } from "@tanstack/react-router";
import { CommandPalettePending } from "@logicplanes/kaeso-ui";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { SignInWhenSessionEnds } from "~/auth/session-end";
import { useSession } from "~/auth/session";
import { AnnouncementsHost } from "./announcements-host";
import { useWhatsNewAsked } from "./whats-new-request";
import { ConnectionToast } from "./connection-banner";
import { waiting } from "./palette-store";
import { NextPages } from "./next-pages";
import { drawnAnew, entryKey, notePlaces, pageBody, places } from "./places";
import { ShortcutsHost } from "./shortcuts";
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
      <LocaleSync />
      <NextPages />
      <UsageReportNoticeHost />
      <AnnouncementsHost />
      <FeedbackHost />
    </>
  );
}
