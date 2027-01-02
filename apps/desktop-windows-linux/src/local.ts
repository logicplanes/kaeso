import type { TextKey } from "./text";
import type { Engine, Install, Instance, Local, Work } from "./types";

export const NAME = /^(?!-)[a-z0-9-]{1,32}(?<!-)$/;
export const LOW_MEMORY = 3_500_000_000;

const ENGINES: Record<Engine, string> = { docker_desktop: "Docker Desktop", orbstack: "OrbStack", colima: "Colima", engine: "Docker", podman: "Podman" };

export const engineName = (engine: Engine | null | undefined) => (engine ? ENGINES[engine] : "Docker");

export const installOf = (local: Local, instance: Instance): Install | undefined => local.installs.find((install) => install.instance === instance.id);

export function freeName(local: Local): string {
  // A set-up that stopped halfway goes on under its name.
  const taken = new Set([...local.installs.filter((install) => install.instance !== null).map((install) => install.name), ...Object.keys(local.work)]);
  if (!taken.has("local")) return "local";
  let next = 2;
  while (taken.has(`local-${next}`)) next++;
  return `local-${next}`;
}

export const runs = (install: Install) => install.state === "running" || install.state === "starting" || install.state === "degraded";

const DOING: Record<Work["action"], TextKey> = {
  "set-up": "local.state.settingUp",
  start: "local.state.starting",
  stop: "local.state.stopping",
  restart: "local.state.restarting",
  update: "local.state.updating",
  "local-servers": "local.state.changing",
  remove: "local.state.deleting",
};

export type State = { word: TextKey; tone: "on" | "part" | "off" | "busy" };

export function stateOf(install: Install | undefined, work: Work | undefined): State {
  if (work?.phase === "failed") return { word: "local.state.failed", tone: "part" };
  if (work) return { word: work.phase === "stopping" ? "local.state.stopping" : DOING[work.action], tone: "busy" };
  switch (install?.state) {
    case "running":
      return { word: install.update === null ? "local.state.running" : "local.state.update", tone: "on" };
    case "starting":
      return { word: "local.state.starting", tone: "busy" };
    case "degraded":
      return { word: "local.state.degraded", tone: "part" };
    default:
      return { word: "local.state.stopped", tone: "off" };
  }
}

export const nowDoing = (work: Work): TextKey => {
  const running = work.steps.find((step) => step.state === "running");
  return running ? `now.${running.step}` : "now.ready";
};
