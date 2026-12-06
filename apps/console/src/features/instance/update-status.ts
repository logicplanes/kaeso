import { formatDate } from "@logicplanes/kaeso-ui/format";
import type { UpdateJobView, UpdatesView } from "~/api/generated/types";
import { t } from "~/i18n";

// The gateway's update window leaves a release whose update broke this way to an admin until a newer one comes.
const BROKE: ReadonlySet<string> = new Set(["rolled_back", "rollback_failed", "needs_attention"]);

export function skipped(u: UpdatesView): boolean {
  const j = u.job;
  return !!u.latest && !!j && j.to === u.latest.version && BROKE.has(j.state);
}

export function waitsForAdmin(u: UpdatesView): boolean {
  return !!u.latest && u.job?.state !== "running" && (!u.can_apply || skipped(u) || !installsByItself(u));
}

export function installsByItself(u: UpdatesView): boolean {
  return u.settings.check && u.installed_with !== "helm" && u.updater.state !== "not_installed";
}

export function windowText(u: UpdatesView): string | null {
  const next = u.settings.next_auto_update_at;
  if (!next) return null;
  const at = formatDate(next, { time: true });
  return u.updated_at
    ? t("instance.updates.updatedNext", "Updated {updated}; next update window {next}.", { updated: formatDate(u.updated_at), next: at })
    : t("instance.updates.nextWindow", "Next update window {next}.", { next: at });
}

// Shown while the version it concerns still runs: an install updated another way since has moved past it.
export function outcomeShown(u: UpdatesView, j: UpdateJobView): boolean {
  switch (j.state) {
    case "running":
      return false;
    case "succeeded":
      return !!j.reason && j.to === u.current;
    case "failed":
    case "rolled_back":
      return j.from === u.current;
    default:
      return j.from === u.current || j.to === u.current;
  }
}
