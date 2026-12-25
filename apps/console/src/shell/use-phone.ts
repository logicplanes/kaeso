import { useSyncExternalStore } from "react";
import { isPhone, useCompact, usePhone as useOnPhone } from "@logicplanes/kaeso-ui/utils";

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

/** Whether the window is narrower than 640px, where a row's content takes two lines: a phone, or a small window beside its rail. */
export const usePhone = useCompact;

/** How long after a page is drawn what other parts need loads: on a phone everything still loads and draws by then. */
export const later = () => (isPhone() ? 5000 : 1500);

/** On a phone a page has one bar, which holds two controls at most; everywhere else its header stands beside the sidebar. */
export const useBar = useOnPhone;

export function useBelowDesktop(): boolean {
  return useMediaQuery(BELOW_DESKTOP);
}

export function useBelowWide(): boolean {
  return useMediaQuery(BELOW_WIDE);
}
