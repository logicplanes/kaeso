import { useEffect, useState } from "react";
import { Announcement, Dashboard, isReleaseArtSpec, releaseArtFor, releaseArtHue } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { writeStored } from "~/storage";
import { ReleaseBannerPending, ReadWhatsNew, useReleases } from "./release-banner-pending";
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

export function ReleaseBanner() {
  const { loading, none, releases, running } = useReleases();
  const [dismissed, setDismissed] = useState(dismissedRelease);
  const latest = releases[0];
  const stands = !none && !!latest && latest.version !== dismissed;
  // The next visit's outline keeps its room (src/boot.js, page-pending.tsx).
  useEffect(() => {
    if (!loading) writeStored("kaeso:release-banner", stands ? "1" : null);
  }, [loading, stands]);
  if (loading) return <ReleaseBannerPending />;
  if (!stands) return null;
  const art = isReleaseArtSpec(latest.art) ? latest.art : releaseArtFor(latest.version);
  const isNew = latest.version !== running?.version;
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
        actions={<ReadWhatsNew />}
        quiet
        accent={releaseArtHue(art)}
        onDismiss={() => {
          dismissRelease(latest.version);
          setDismissed(latest.version);
        }}
      />
    </Dashboard>
  );
}
