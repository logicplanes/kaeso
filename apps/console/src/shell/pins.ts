import { useSyncExternalStore } from "react";
import { useViewAs } from "~/auth/view-as";
import { readStored, readStoredJson, writeStored } from "~/storage";

// Ids only and by person, so they can stay on the device after signing out: a name never does.
const PINS_KEY = "kaeso:pins";
type Pins = Record<string, string[]>;

const listeners = new Set<() => void>();
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};
const stored = () => readStored(PINS_KEY);
const read = () => (readStoredJson(PINS_KEY) ?? {}) as Pins;

/** The projects this person keeps at the top, in the order they pinned them; none while the console is seen as somebody else. */
export function usePinnedProjects(user: string): string[] {
  useSyncExternalStore(subscribe, stored);
  return useViewAs() ? [] : (read()[user] ?? []);
}

export function pinProject(user: string, project: string, pinned: boolean): void {
  const own = (read()[user] ?? []).filter((p) => p !== project);
  writeStored(PINS_KEY, JSON.stringify({ ...read(), [user]: pinned ? [...own, project] : own }));
  for (const l of listeners) l();
}
