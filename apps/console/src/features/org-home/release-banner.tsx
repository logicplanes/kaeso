import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Announcement, Dashboard, ReleaseArt, isReleaseArtSpec, releaseArtFor, releaseArtScheme } from "@logicplanes/kaeso-ui";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { t } from "~/i18n";
import { ReleaseBannerPending, ReadWhatsNew } from "./release-banner-pending";
import { dismissRelease, dismissedRelease } from "./release-dismissed";

const firstSentence = (notes: string) =>
  notes
    .split("\n")
    .filter((l) => !l.trimStart().startsWith("#"))
    .map((l) =>
      l
        .replace(/^[>*\-\s]+/, "")
        .replace(/\s*\(\[#\d+\]\([^)]*\)\)/g, "")
        .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
        .replace(/\*\*|__|`/g, "")
        .trim(),
    )
    .find((l) => l.length > 0) ?? "";

function useReleases() {
  const news = useQuery(whatsNewQuery);
  const all = news.data ? [...news.data.releases, news.data.running] : [];
  const unique = all.filter((r, i) => all.findIndex((x) => x.version === r.version) === i);
  return { loading: news.isPending, releases: unique.sort((a, b) => (b.published_at ?? "").localeCompare(a.published_at ?? "")), running: news.data?.running };
}

export function ReleaseBanner() {
  const { loading, releases, running } = useReleases();
  const [dismissed, setDismissed] = useState(dismissedRelease);
  const latest = releases[0];
  if (loading) return <ReleaseBannerPending />;
  if (!latest || latest.version === dismissed) return null;
  const art = isReleaseArtSpec(latest.art) ? latest.art : releaseArtFor(latest.version);
  const isNew = latest.version !== running?.version;
  const quiet = !!latest.prerelease;
  return (
    <Dashboard aria-label={t("kaeso.home.news", "News")}>
      <Announcement
        className="col-span-full"
        eyebrow={
          latest.prerelease
            ? isNew
              ? t("kaeso.home.newPrerelease", "New pre-release")
              : t("kaeso.home.runningPrerelease", "Pre-release, running now")
            : isNew
              ? t("kaeso.home.newRelease", "New release")
              : t("kaeso.home.running", "Running now")
        }
        title={t("kaeso.home.releaseTitle", "Kaeso {version}", { version: latest.version })}
        description={firstSentence(latest.notes) || t("kaeso.home.noSummary", "There's no summary of this release to show here.")}
        actions={<ReadWhatsNew quiet={quiet} />}
        quiet={quiet}
        scheme={releaseArtScheme(art)}
        onDismiss={() => {
          dismissRelease(latest.version);
          setDismissed(latest.version);
        }}
        art={
          <ReleaseArt
            seed={latest.version}
            art={art}
            label={t("shell.whatsNew.artLabel", "Kaeso {version}", { version: latest.version })}
            shape="strip"
            flush
          />
        }
      />
    </Dashboard>
  );
}
