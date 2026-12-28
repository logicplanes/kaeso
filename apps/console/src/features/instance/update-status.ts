import type { UpdateJobView, UpdatesView } from "~/api/generated/types";

// The gateway's update window leaves a release whose update broke this way to an admin until a newer one comes.
const BROKE: ReadonlySet<string> = new Set(["rolled_back", "rollback_failed", "needs_attention"]);

export function skipped(u: UpdatesView): boolean {
  const j = u.job;
  return !!u.latest && !!j && j.to === u.latest.version && BROKE.has(j.state);
}

export function waitsForAdmin(u: UpdatesView): boolean {
  return !!u.latest && u.job?.state !== "running" && (!u.can_apply || skipped(u) || !installsByItself(u));
}

// With checks off the gateway talks to no release server, so nothing installs by itself there.
export function updaterInstalls(u: UpdatesView): boolean {
  return u.settings.check && u.installed_with !== "helm" && u.updater.state !== "not_installed";
}

export function manual(u: UpdatesView): boolean {
  return u.settings.mode === "manual";
}

export function installsByItself(u: UpdatesView): boolean {
  return !manual(u) && updaterInstalls(u);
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
