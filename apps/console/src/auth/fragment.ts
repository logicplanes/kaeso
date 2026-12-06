import { useSyncExternalStore } from "react";

const taken = new Map<string, string>();

function entryKey(): string {
  const state: unknown = window.history.state;
  return state && typeof state === "object" && "__TSR_key" in state ? String(state.__TSR_key) : "";
}

export function takeFragments<Name extends string>(...names: Name[]): Record<Name, string | null> {
  const params = new URLSearchParams(window.location.hash.slice(1));
  const keyOf = (name: string) => `${entryKey()}${window.location.pathname}#${name}`;
  let found = false;
  for (const name of names) {
    const value = params.get(name);
    if (value === null) continue;
    taken.set(keyOf(name), value);
    found = true;
  }
  if (found) window.history.replaceState(window.history.state, "", window.location.pathname + window.location.search);
  return Object.fromEntries(names.map((name) => [name, taken.get(keyOf(name)) ?? null])) as Record<Name, string | null>;
}

export function takeFragment(name: string): string | null {
  return takeFragments(name)[name] ?? null;
}

export function forgetFragment(value: string | null | undefined): void {
  for (const [key, kept] of taken) if (kept === value) taken.delete(key);
}

const LINK_FRAGMENT = /(?:^|&)(?:token|sso_error)=/;
let linkVisits = 0;
const visitListeners = new Set<() => void>();

function onHashChange() {
  if (!LINK_FRAGMENT.test(window.location.hash.slice(1))) return;
  linkVisits++;
  for (const listener of visitListeners) listener();
}

function subscribeLinkVisits(listener: () => void): () => void {
  if (visitListeners.size === 0) window.addEventListener("hashchange", onHashChange);
  visitListeners.add(listener);
  return () => {
    visitListeners.delete(listener);
    if (visitListeners.size === 0) window.removeEventListener("hashchange", onHashChange);
  };
}

export const useLinkVisit = (): number => useSyncExternalStore(subscribeLinkVisits, () => linkVisits);
