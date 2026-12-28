import type { ReleaseView, UpdatesView } from "~/api/generated/types";
import { httpsHref } from "~/format/links";
import { t } from "~/i18n";
import { skipped, updaterInstalls } from "./update-status";
import { UPDATER_DOCS } from "./update-words";

const INSTALLER = "curl -fsSL https://kaeso.app/install.sh | sh";
const TURN_ON_UPDATER = `${INSTALLER} -s -- --updater`;
const START_UPDATER = "docker compose up -d --wait";
const HELM_CHART = "oci://ghcr.io/logicplanes/charts/kaeso";

/** What an admin runs where the updater can't install the newest release. */
export interface Way {
  title?: string;
  why?: string;
  codeTitle: string;
  code: string;
  guide?: string;
  docs?: { href: string; label: string };
}

function manualWhy(u: UpdatesView): { title: string; why: string } {
  const helm = u.installed_with === "helm";
  switch (u.manual) {
    case "major":
      return {
        title: t("instance.updates.majorTitle", "A new major version"),
        why: helm
          ? t("instance.updates.majorHelm", "It can change what your apps rely on. Read the upgrade guide first, then update with Helm.")
          : t("instance.updates.majorWhy", "It can change what your apps rely on. Read the upgrade guide first, then update with the installer."),
      };
    case "manual_steps":
      return {
        title: t("instance.updates.stepsTitle", "Needs a step by hand"),
        why: helm
          ? t("instance.updates.stepsHelm", "A release on the way asks for it. The upgrade guide says which, then update with Helm.")
          : t("instance.updates.stepsWhy", "A release on the way asks for it. The upgrade guide says which, then update with the installer."),
      };
    default:
      return {
        title: t("instance.updates.unpreparedTitle", "Not for the updater"),
        why: t("instance.updates.unpreparedWhy", "The updater can't install this release. Update with the installer."),
      };
  }
}

export function wayToUpdate(u: UpdatesView, latest: ReleaseView): Way | null {
  const helm = u.installed_with === "helm";
  // The release's name and namespace are the operator's; the docs install it as `kaeso` in `kaeso`.
  const code = helm
    ? `helm upgrade kaeso ${HELM_CHART} --namespace kaeso --version ${latest.version} --reset-then-reuse-values`
    : `${INSTALLER} -s -- --update --version ${latest.version}`;
  const helmTitle = t("instance.updates.helmTitle", "With your release's name and namespace");
  if (u.manual) {
    const guide = httpsHref(u.upgrade_guide);
    return {
      ...manualWhy(u),
      codeTitle: helm ? helmTitle : t("instance.updates.thenUpdateTitle", "Then, in the install's folder"),
      code,
      ...(guide ? { guide } : {}),
    };
  }
  if (helm) return { codeTitle: helmTitle, code };
  if (u.updater.state === "not_installed")
    return {
      codeTitle: t("instance.updates.turnOnTitle", "Turn the updater on, in the install's folder"),
      code: TURN_ON_UPDATER,
      docs: { href: UPDATER_DOCS, label: t("instance.updates.aboutUpdater", "How the updater works") },
    };
  if (u.updater.state === "unreachable")
    return { codeTitle: t("instance.updates.startUpdaterTitle", "Start it again, in the install's folder"), code: START_UPDATER };
  if (u.updater.state === "outdated")
    return {
      title: t("instance.updates.outdatedTitle", "Needs a newer updater"),
      why: t("instance.updates.outdatedWhy", "Update once with the installer; it brings the newer updater too."),
      codeTitle: t("instance.updates.updateOnceTitle", "In the install's folder"),
      code,
    };
  if (skipped(u) || !updaterInstalls(u)) return { codeTitle: t("instance.updates.updateOnceTitle", "In the install's folder"), code };
  return null;
}
