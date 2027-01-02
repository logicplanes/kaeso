export type Problem =
  | { kind: "not-kaeso" }
  | { kind: "host-not-found" }
  | { kind: "unreachable" }
  | { kind: "timed-out" }
  | { kind: "gateway"; status: number }
  | { kind: "certificate" };

export type Front =
  | { kind: "selector" }
  | { kind: "connecting"; instance: string }
  | { kind: "problem"; instance: string; problem: Problem }
  | { kind: "page"; instance: string };

export interface Instance {
  id: string;
  name: string;
  address: string;
}

export interface Snapshot {
  locale: string;
  platform: "windows" | "linux";
  front: Front;
  ready: boolean;
  current: string | null;
  instances: Instance[];
  trouble: "newer" | "broken" | "unusable" | null;
  list: string;
}

export type StepName = "docker" | "release" | "images" | "settings" | "databases" | "gateway" | "answer" | "stop" | "delete";
export type Engine = "docker_desktop" | "orbstack" | "colima" | "engine" | "podman";

export interface Amount {
  done: number;
  total: number | null;
  unit: "bytes" | "images";
}

export interface Step {
  step: StepName;
  state: "ahead" | "running" | "done";
  amount: Amount | null;
}

// The reasons with words of their own; for any other the command's message speaks.
export type Reason =
  | "docker_missing"
  | "docker_stopped"
  | "docker_not_allowed"
  | "docker_old"
  | "other_docker"
  | "windows_containers"
  | "compose_missing"
  | "compose_old"
  | "architecture"
  | "memory_low"
  | "disk_full"
  | "port_taken"
  | "name_invalid"
  | "release_unreachable"
  | "release_unknown"
  | "image_unreachable"
  | "did_not_start"
  | "no_answer"
  | "steps_by_hand"
  | "never_back"
  | "update_running"
  | "local_servers_unreachable"
  | "local_servers_not_in_effect"
  | "cancelled";

export interface Docker {
  engine: Engine | null;
  context: string | null;
}

export interface Failure {
  reason: Reason | null;
  message: string | null;
  hint: string | null;
  details: {
    port: number | null;
    needed: number | null;
    free: number | null;
    service: string | null;
    version: string | null;
    notes: string | null;
    engine: Engine | null;
    answers: Docker | null;
    holds: Docker | null;
  };
}

export type Action = "set-up" | "start" | "stop" | "restart" | "update" | "local-servers" | "remove";

export interface Work {
  action: Action;
  port: number | null;
  // What somebody chose about the servers on this computer.
  local_servers: boolean;
  phase: "waits-for-docker" | "waits-for-docker-to-run" | "working" | "stopping" | "failed";
  steps: Step[];
  notes: Failure[];
  failure: Failure | null;
}

export interface Check {
  docker: "running" | "stopped" | "missing" | "not_allowed";
  engine: Engine | null;
  memory: number | null;
  free: number | null;
  problems: Failure[];
  port: number | null;
  // Which servers on this computer a new install could be allowed to reach; with "open" only those that don't listen only on
  // 127.0.0.1. Nothing where this Docker gives no way there.
  local_servers: "all" | "open" | null;
}

export interface Install {
  name: string;
  state: "running" | "starting" | "degraded" | "stopped" | "unknown";
  instance: string | null;
  address: string;
  port: number | null;
  version: string | null;
  update: string | null;
  updater: boolean;
  // Nothing before its first start, which decides it.
  local_servers: "off" | "on" | "by_hand" | null;
}

export interface Local {
  available: boolean;
  check: Check | null;
  installs: Install[];
  work: Record<string, Work>;
  updates_itself: string[];
}

export type Guide = "docker" | "docker-desktop" | "compose" | "access" | "server";
export type Place = { place: "list" } | { place: "set-up" } | { place: "delete"; name: string };

export interface LogLine {
  service: string | null;
  line: string;
}

export type AddressCheck =
  | { status: "invalid"; reason: "empty" | "insecure" }
  | { status: "known"; id: string; name: string }
  | { status: "kaeso"; url: string }
  | { status: "problem"; url: string; address: string; problem: Problem };

export interface Shell {
  snapshot: () => Promise<Snapshot>;
  checkAddress: (text: string) => Promise<AddressCheck>;
  addInstance: (address: string) => Promise<string>;
  openInstance: (id: string) => Promise<void>;
  // Without `starts` the instance opens as it is, also when a start could give it a setup link.
  retryInstance: (id: string, starts: boolean) => Promise<void>;
  renameInstance: (id: string, name: string) => Promise<void>;
  removeInstance: (id: string) => Promise<void>;
  moveInstance: (id: string, to: number) => Promise<void>;
  showSelector: () => Promise<void>;
  closeSelector: () => Promise<void>;
  openInBrowser: (id: string) => Promise<void>;
  copyAddress: (id: string) => Promise<void>;
  onChange: (listener: () => void) => () => void;
  localState: () => Promise<Local>;
  localLook: () => Promise<void>;
  localSetUp: (name: string, port: number | null, localServers: boolean) => Promise<void>;
  localStart: (name: string) => Promise<void>;
  localStop: (name: string) => Promise<void>;
  localRestart: (name: string) => Promise<void>;
  localUpdate: (name: string, stepsRead: boolean) => Promise<void>;
  localRemove: (name: string, address: string, instance: string | null) => Promise<void>;
  localCancel: (name: string) => Promise<void>;
  localTryNow: (name: string) => Promise<void>;
  localWatch: (name: string | null) => Promise<void>;
  localDismiss: (name: string) => Promise<void>;
  localSetAutomatic: (name: string, automatic: boolean) => Promise<void>;
  localSetServers: (name: string, on: boolean) => Promise<void>;
  localShowLog: (name: string) => Promise<void>;
  localReveal: (name: string) => Promise<void>;
  localCopyApiAddress: (name: string) => Promise<void>;
  localCopyDetails: (name: string) => Promise<void>;
  localOpenGuide: (which: Guide) => Promise<void>;
  localOpenNotes: (name: string) => Promise<void>;
  onLocal: (listener: () => void) => () => void;
  onGo: (listener: (place: Place) => void) => () => void;
}

export interface LogShell {
  snapshot: () => Promise<Snapshot>;
  // `run` comes back with every line of this one.
  follow: (service: string | null, run: number) => Promise<void>;
  // The app sends more once the page has taken in what it got.
  read: () => Promise<void>;
  save: (text: string) => Promise<void>;
  onLines: (listener: (run: number, lines: LogLine[]) => void) => () => void;
  // Somebody asked for the log while its window was open.
  onShown: (listener: () => void) => () => void;
}
