import { useQuery } from "@tanstack/react-query";
import { Announcement, Button, Dashboard, Skeleton } from "@logicplanes/kaeso-ui";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { t } from "~/i18n";
import { dismissedRelease } from "./release-dismissed";
import { showWhatsNew } from "~/shell/whats-new-request";

// The releases newest first, the running one among them; `none` where there is nothing to tell: an install set up with
// the release it runs has no news in it, and in its first minutes the gateway doesn't know that release yet. An older
// gateway doesn't say at all, and counts as updated.
export function useReleases() {
  const news = useQuery(whatsNewQuery);
  const all = news.data ? [...news.data.releases, news.data.running] : [];
  const unique = all.filter((r, i) => all.findIndex((x) => x.version === r.version) === i);
  const updated = news.data?.updated;
  const none = updated !== undefined && !updated && news.data?.releases.length === 0;
  return {
    loading: news.isPending,
    none,
    releases: unique.sort((a, b) => (b.published_at ?? "").localeCompare(a.published_at ?? "")),
    running: news.data?.running,
  };
}

export function ReadWhatsNew() {
  return (
    <Button size="sm" variant="quiet" onClick={() => showWhatsNew()}>
      {t("kaeso.home.whatsNew", "What's new")}
    </Button>
  );
}

// What's new always has the running release, so the banner keeps its place while it loads; its summary always takes
// two lines' room. The page waits for what's new, so while the banner's code loads its place has the banner's
// shape, a slim row. Someone who closed a release's banner most likely still has it closed, so it holds
// no place then.
export function ReleaseBannerPending() {
  const { none } = useReleases();
  if (none || dismissedRelease() !== null) return null;
  return (
    <Dashboard aria-label={t("kaeso.home.news", "News")} busy>
      <Announcement
        className="col-span-full"
        quiet
        eyebrow={<Skeleton shape="word" className="w-80" />}
        title={<Skeleton shape="word" className="w-160" />}
        description={
          <>
            <Skeleton shape="word" className="w-full" />
            <Skeleton shape="word" className="w-3/5" />
          </>
        }
        actions={<ReadWhatsNew />}
      />
    </Dashboard>
  );
}
