import { useEffect, useState } from "react";
import { hasTopLayer } from "@logicplanes/kaeso-ui/utils";
import type { AnnouncementView } from "~/api/generated/types";
import { announcementsQuery } from "~/api/queries/announcements";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { useSession } from "~/auth/session";
import { queryClient } from "~/query";
import { Late } from "~/shell/late";
import { loadPictures } from "./announcement-pictures";
import { onShellMessage } from "./desktop";
import { lazyReady } from "./lazy-ready";
import { pageIsOpening } from "./opening";
import { pressedSince, shellSince } from "./still";

const Announcements = lazyReady(() => import("./late-windows").then(async (late) => (await late.announcements()).default));

/** Later than this, somebody is at work already: it waits for the next opening. */
const IN_TIME_MS = 10_000;
/** A picture that takes longer is left out. */
const PICTURES_MS = 3_000;

// Whether What's new shows at this opening; also where nobody can say.
const newsShows = (staleTime: number) =>
  queryClient.fetchQuery({ ...whatsNewQuery, staleTime }).then(
    (news) => news.releases.length > 0,
    () => true,
  );

const within = (ms: number, work: Promise<unknown>) => Promise.race([work, new Promise((over) => setTimeout(over, ms))]);

/**
 * What there is to show at an opening, with its window ready to be drawn; `alone`: whether it is one at all. `since` is asked
 * last: the shell may note its time only after what stands in it has begun.
 */
async function dueNow(since: () => number, news: Promise<boolean>, alone: Promise<boolean>): Promise<AnnouncementView[]> {
  const [behind, { announcements }, opening] = await Promise.all([news, queryClient.fetchQuery({ ...announcementsQuery, staleTime: 0 }), alone]);
  const [first, ...rest] = announcements;
  if (behind || !opening || !first) return [];
  await Promise.all([Announcements.preload(), within(PICTURES_MS, loadPictures(first))]);
  for (const later of rest) void loadPictures(later);
  return hasTopLayer() || pressedSince(since()) || performance.now() - since() > IN_TIME_MS ? [] : announcements;
}

// Once for each person in the life of a page: another language draws the whole console anew, and that is no opening.
const atPageLoad = new Map<string, Promise<AnnouncementView[]>>();

/**
 * What Kaeso's maintainers announce, once to each person and only as they open Kaeso, on whichever page. One window at an
 * opening: What's new goes first, then the usage report's question, and an announcement waits for the next one.
 */
export function AnnouncementsHost() {
  const session = useSession();
  const person = session.user.id;
  // The session says whether there is one, so an ordinary opening asks nothing more.
  const [some] = useState(session.announcements && !session.usage_report_notice);
  const [shown, setShown] = useState<{ since: number; announcements: AnnouncementView[] }>();
  useEffect(() => {
    let here = true;
    // Asked by a page without one too: it has to answer the tabs that open beside it.
    const alone = pageIsOpening();
    const show = (since: number, announcements: AnnouncementView[]) => {
      if (announcements.length > 0) setShown({ since, announcements });
    };
    const first =
      atPageLoad.get(person) ?? // What's new is asked for at once: whoever closes it in a moment has had their window.
      (some ? dueNow(shellSince, newsShows(Infinity), alone) : Promise.resolve([]));
    atPageLoad.set(person, first);
    first.then(
      (announcements) => {
        // Also when nobody is there to see it: it would be no opening any more.
        atPageLoad.set(person, Promise.resolve([]));
        if (here) show(0, announcements);
      },
      () => undefined,
    );
    // The window of an app came back: what was read before it was closed is no answer now.
    const off = onShellMessage("opened", () => {
      const since = performance.now();
      dueNow(() => since, newsShows(0), Promise.resolve(true)).then(
        (announcements) => here && show(since, announcements),
        () => undefined,
      );
    });
    return () => {
      here = false;
      off();
    };
  }, [person, some]);
  if (!shown) return null;
  return (
    <Late quiet>
      <Announcements key={shown.since} announcements={shown.announcements} />
    </Late>
  );
}
