import { vi } from "vitest";
import type { Check, Failure, Install, Instance, Local, LogLine, Place, Shell, Snapshot, Step, StepName, Work } from "../types";

export const work: Instance = { id: "a", name: "Work", address: "kaeso.example.com" };
export const lab: Instance = { id: "b", name: "Lab", address: "lab.example.com:8443" };
export const home: Instance = { id: "c", name: "Home", address: "localhost:8080" };

export function snapshotOf(overrides: Partial<Snapshot> = {}): Snapshot {
  return {
    locale: "en",
    platform: "linux",
    front: { kind: "selector" },
    ready: false,
    current: null,
    instances: [],
    trouble: null,
    list: "/home/owner/.config/kaeso/instances.json",
    ...overrides,
  };
}

export const check: Check = { docker: "running", engine: "engine", memory: 16_000_000_000, free: null, problems: [], port: 8080, local_servers: "all" };

export function installed(name: string, overrides: Partial<Install> = {}): Install {
  return {
    name,
    state: "running",
    instance: null,
    address: "http://localhost:8080",
    port: 8080,
    version: "1.4.0",
    update: null,
    updater: false,
    local_servers: "off",
    ...overrides,
  };
}

export function localOf(overrides: Partial<Local> = {}): Local {
  return { available: true, check, installs: [], work: {}, updates_itself: [], ...overrides };
}

// A copy of the app without the kaeso command, such as one built from its folder.
export const without = localOf({ available: false, check: null });

const NEW: StepName[] = ["docker", "release", "images", "databases", "gateway", "answer"];

export function stepsUpTo(at: StepName, amount: Step["amount"] = null, names: StepName[] = NEW): Step[] {
  const here = names.indexOf(at);
  return names.map((step, i) => ({ step, state: i < here ? "done" : i === here ? "running" : "ahead", amount: i === here ? amount : null }));
}

export function working(overrides: Partial<Work> = {}): Work {
  return { action: "set-up", port: null, local_servers: false, phase: "working", steps: stepsUpTo("docker"), notes: [], failure: null, ...overrides };
}

export function failure(reason: Failure["reason"], overrides: Partial<Omit<Failure, "details">> & { details?: Partial<Failure["details"]> } = {}): Failure {
  const { details, ...rest } = overrides;
  return {
    reason,
    message: "The command's own words.",
    hint: null,
    ...rest,
    details: { port: null, needed: null, free: null, service: null, version: null, notes: null, engine: null, answers: null, holds: null, ...details },
  };
}

export const failed = (action: Work["action"], why: Failure | null): Work => working({ action, phase: "failed", failure: why });

export function fakeShell(overrides: Partial<Shell> = {}) {
  const listeners = new Set<() => void>();
  const locals = new Set<() => void>();
  const goes = new Set<(place: Place) => void>();
  const nothing = () => Promise.resolve();
  const shell = {
    snapshot: vi.fn<Shell["snapshot"]>(() => Promise.resolve(snapshotOf())),
    checkAddress: vi.fn<Shell["checkAddress"]>((text) => Promise.resolve({ status: "kaeso", url: `https://${text}` })),
    addInstance: vi.fn<Shell["addInstance"]>(() => Promise.resolve("new")),
    openInstance: vi.fn<Shell["openInstance"]>(() => Promise.resolve()),
    retryInstance: vi.fn<Shell["retryInstance"]>(() => Promise.resolve()),
    renameInstance: vi.fn<Shell["renameInstance"]>(() => Promise.resolve()),
    removeInstance: vi.fn<Shell["removeInstance"]>(() => Promise.resolve()),
    moveInstance: vi.fn<Shell["moveInstance"]>(() => Promise.resolve()),
    showSelector: vi.fn<Shell["showSelector"]>(() => Promise.resolve()),
    closeSelector: vi.fn<Shell["closeSelector"]>(() => Promise.resolve()),
    openInBrowser: vi.fn<Shell["openInBrowser"]>(() => Promise.resolve()),
    copyAddress: vi.fn<Shell["copyAddress"]>(() => Promise.resolve()),
    onChange: vi.fn<Shell["onChange"]>((listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    }),
    localState: vi.fn<Shell["localState"]>(() => Promise.resolve(localOf())),
    localLook: vi.fn<Shell["localLook"]>(nothing),
    localSetUp: vi.fn<Shell["localSetUp"]>(nothing),
    localStart: vi.fn<Shell["localStart"]>(nothing),
    localStop: vi.fn<Shell["localStop"]>(nothing),
    localRestart: vi.fn<Shell["localRestart"]>(nothing),
    localUpdate: vi.fn<Shell["localUpdate"]>(nothing),
    localRemove: vi.fn<Shell["localRemove"]>(nothing),
    localCancel: vi.fn<Shell["localCancel"]>(nothing),
    localTryNow: vi.fn<Shell["localTryNow"]>(nothing),
    localWatch: vi.fn<Shell["localWatch"]>(nothing),
    localDismiss: vi.fn<Shell["localDismiss"]>(nothing),
    localSetAutomatic: vi.fn<Shell["localSetAutomatic"]>(nothing),
    localSetServers: vi.fn<Shell["localSetServers"]>(nothing),
    localShowLog: vi.fn<Shell["localShowLog"]>(nothing),
    localReveal: vi.fn<Shell["localReveal"]>(nothing),
    localCopyApiAddress: vi.fn<Shell["localCopyApiAddress"]>(nothing),
    localCopyDetails: vi.fn<Shell["localCopyDetails"]>(nothing),
    localOpenGuide: vi.fn<Shell["localOpenGuide"]>(nothing),
    localOpenNotes: vi.fn<Shell["localOpenNotes"]>(nothing),
    onLocal: vi.fn<Shell["onLocal"]>((listener) => {
      locals.add(listener);
      return () => locals.delete(listener);
    }),
    onGo: vi.fn<Shell["onGo"]>((listener) => {
      goes.add(listener);
      return () => goes.delete(listener);
    }),
  };
  for (const [name, override] of Object.entries(overrides))
    (shell[name as keyof Shell] as { mockImplementation: (run: unknown) => void }).mockImplementation(override);
  return {
    shell,
    listeners,
    change: () => listeners.forEach((listener) => listener()),
    // What the app tells the page: the state of the installs is another one now.
    tell: (local: Local) => {
      shell.localState.mockResolvedValue(local);
      locals.forEach((listener) => listener());
    },
    go: (place: Place) => goes.forEach((listener) => listener(place)),
  };
}

export function fakeLog(platform: Snapshot["platform"] = "linux") {
  const listeners = new Set<(run: number, lines: LogLine[]) => void>();
  const shows = new Set<() => void>();
  const ends = new Set<() => void>();
  const shell = {
    snapshot: vi.fn(() => Promise.resolve(snapshotOf({ platform }))),
    follow: vi.fn<(service: string | null, run: number) => Promise<void>>(() => new Promise((resolve) => void ends.add(resolve))),
    save: vi.fn<(text: string) => Promise<void>>(() => Promise.resolve()),
    onLines: vi.fn((listener: (run: number, lines: LogLine[]) => void) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    }),
    read: vi.fn(() => Promise.resolve()),
    onShown: vi.fn((listener: () => void) => {
      shows.add(listener);
      return () => void shows.delete(listener);
    }),
  };
  return {
    shell,
    say: (...lines: LogLine[]) => listeners.forEach((listener) => listener(shell.follow.mock.lastCall?.[1] ?? 0, lines)),
    late: (...lines: LogLine[]) => listeners.forEach((listener) => listener((shell.follow.mock.lastCall?.[1] ?? 0) - 1, lines)),
    showAgain: () => shows.forEach((listener) => listener()),
    end: () => ends.forEach((end) => end()),
  };
}
