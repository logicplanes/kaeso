import { Badge } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

export function ReleaseBadges({ release }: { release: { prerelease: boolean; major?: boolean } }) {
  return (
    <>
      {release.prerelease && <Badge>{t("instance.updates.prerelease", "Pre-release")}</Badge>}
      {release.major && <Badge tone="warning">{t("instance.updates.major", "Major version")}</Badge>}
    </>
  );
}
