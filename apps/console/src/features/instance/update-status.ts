import type { UpdateJobView, UpdatesView } from "~/api/generated/types";
import type { DesktopInstall } from "~/shell/desktop";

// The gateway's update window leaves a release whose update broke this way to an admin until a newer one comes.
const BROKE: ReadonlySet<string> = new Set(["rolled_back", "rollback_failed", "needs_attention"]);

export function skipped(u: UpdatesView): boolean {
  const j = u.job;
  return !!u.latest && !!j && j.to === u.latest.version && BROKE.has(j.state);
}

// An install on somebody's own computer: the Kaeso app there or `kaeso update` brings its updates.
export function onOwnComputer(u: UpdatesView, app: DesktopInstall | undefined): boolean {
  return u.updater.state === "not_installed" && (!!app || u.installed_with === "local");
}

// The app takes the newest stable release, and leaves one with steps by hand to a person.
export function appInstalls(u: UpdatesView, app: DesktopInstall | undefined): boolean {
  return onOwnComputer(u, app) && !!app?.automatic && u.manual !== "manual_steps" && !u.latest?.prerelease;
}

export function waitsForAdmin(u: UpdatesView, app: DesktopInstall | undefined): boolean {
  return !!u.latest && u.job?.state !== "running" && !appInstalls(u, app) && (!u.can_apply || skipped(u) || !installsByItself(u));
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
