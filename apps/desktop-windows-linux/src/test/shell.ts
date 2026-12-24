import { vi } from "vitest";
import type { Instance, Shell, Snapshot } from "../types";

export const work: Instance = { id: "a", name: "Work", address: "kaeso.example.com" };
export const lab: Instance = { id: "b", name: "Lab", address: "lab.example.com:8443" };
export const home: Instance = { id: "c", name: "Home", address: "localhost:8080" };

export function snapshotOf(overrides: Partial<Snapshot> = {}): Snapshot {
  return {
    locale: "en",
    platform: "linux",
    front: { kind: "selector" },
    current: null,
    instances: [],
    trouble: null,
    list: "/home/owner/.config/kaeso/instances.json",
    ...overrides,
  };
}

export function fakeShell(overrides: Partial<Shell> = {}) {
  const listeners = new Set<() => void>();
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
  };
  for (const [name, override] of Object.entries(overrides))
    (shell[name as keyof Shell] as { mockImplementation: (run: unknown) => void }).mockImplementation(override);
  return { shell, listeners, change: () => listeners.forEach((listener) => listener()) };
}
