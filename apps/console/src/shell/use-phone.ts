import { useSyncExternalStore } from "react";

const PHONE = "(max-width: 639px)";
const BAR = "(max-width: 1023px)";
const BELOW_DESKTOP = "(max-width: 1279px)";
const BELOW_WIDE = "(max-width: 1439px)";

function list(query: string): MediaQueryList | null {
  return typeof window.matchMedia === "function" ? window.matchMedia(query) : null;
}

const subscribers = new Map<string, (onChange: () => void) => () => void>();

function subscriber(query: string): (onChange: () => void) => () => void {
  let subscribe = subscribers.get(query);
  if (!subscribe) {
    subscribe = (onChange) => {
      const media = list(query);
      media?.addEventListener("change", onChange);
      return () => media?.removeEventListener("change", onChange);
    };
    subscribers.set(query, subscribe);
  }
  return subscribe;
}

export function useMediaQuery(query: string): boolean {
  return useSyncExternalStore(subscriber(query), () => list(query)?.matches ?? false);
}

export function usePhone(): boolean {
  return useMediaQuery(PHONE);
}

/** How long after a page is drawn what other parts need loads: on a phone everything still loads and draws by then. */
export const later = () => (list(BAR)?.matches ? 5000 : 1500);

/** Under the width the sidebar docks at, a page has one bar, which holds two controls at most. */
export function useBar(): boolean {
  return useMediaQuery(BAR);
}

export function useBelowDesktop(): boolean {
  return useMediaQuery(BELOW_DESKTOP);
}

export function useBelowWide(): boolean {
  return useMediaQuery(BELOW_WIDE);
}
