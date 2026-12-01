import { useSyncExternalStore } from "react";
import type { Middleware } from "openapi-fetch";

// The gateway names the instance's time zone on every answer; editors show it without asking for
// the instance's settings, which not everyone may read.
let zone: string | null = null;
const listeners = new Set<() => void>();

export const rememberInstanceZone: Middleware = {
  onResponse({ response }) {
    const named = response.headers.get("kaeso-time-zone");
    if (named && named !== zone) {
      zone = named;
      for (const l of listeners) l();
    }
    return undefined;
  },
};

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

export function useInstanceZone(): string | null {
  return useSyncExternalStore(subscribe, () => zone);
}
