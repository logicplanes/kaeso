import { useQuery } from "@tanstack/react-query";
import { Announcement, Button, Dashboard, Skeleton } from "@logicplanes/kaeso-ui";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { t } from "~/i18n";
import { dismissedRelease } from "./release-dismissed";
import { showWhatsNew } from "~/shell/whats-new-request";

// The releases newest first, the running one among them.
export function useReleases() {
  const news = useQuery(whatsNewQuery);
  const all = news.data ? [...news.data.releases, news.data.running] : [];
  const unique = all.filter((r, i) => all.findIndex((x) => x.version === r.version) === i);
  return { loading: news.isPending, releases: unique.sort((a, b) => (b.published_at ?? "").localeCompare(a.published_at ?? "")), running: news.data?.running };
}

export function ReadWhatsNew({ quiet }: { quiet?: boolean | undefined }) {
  return (
    <Button size="sm" variant={quiet ? "secondary" : "primary"} onClick={() => showWhatsNew()}>
      {t("kaeso.home.readWhatsNew", "Read what's new")}
    </Button>
  );
}

// What's new always has the running release, so the banner keeps its place while it loads; its summary always takes
// two lines' room. The page waits for what's new, so while the banner's code loads its place has the banner's shape: a
// card, or a pre-release's slim row. Someone who closed a release's banner most likely still has it closed, so it holds
// no place then.
export function ReleaseBannerPending() {
  const quiet = !!useReleases().releases[0]?.prerelease;
  if (dismissedRelease() !== null) return null;
  return (
    <Dashboard aria-label={t("kaeso.home.news", "News")} busy>
      <Announcement
        className="col-span-full"
        quiet={quiet}
        eyebrow={<Skeleton shape="word" className="w-80" />}
        title={<Skeleton shape="word" className="w-160" />}
        description={
          <>
            <Skeleton shape="word" className="w-full" />
            <Skeleton shape="word" className="w-3/5" />
          </>
        }
        actions={<ReadWhatsNew quiet={quiet} />}
      />
    </Dashboard>
  );
}
