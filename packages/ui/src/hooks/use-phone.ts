import { useCallback, useSyncExternalStore } from "react";

/**
 * What a phone is, in this one place: a finger, and a screen narrower than 640px or, held sideways, lower than 480px. A small
 * window of a desktop is none, nor is a tablet. The Tailwind variant `phone` in kaeso.css is the same query.
 */
const UPRIGHT = "(pointer: coarse) and (max-width: 639px)";
export const PHONE = `${UPRIGHT}, (pointer: coarse) and (max-height: 479px)`;

const matches = (query: string) => !!window.matchMedia?.(query).matches;

/** Whether a media query holds, and again when that changes; `onServer` is what a page rendered ahead assumes. */
export function useMediaQuery(query: string, onServer = false): boolean {
  const watch = useCallback(
    (change: () => void) => {
      const media = window.matchMedia?.(query);
      media?.addEventListener("change", change);
      return () => media?.removeEventListener("change", change);
    },
    [query],
  );
  return useSyncExternalStore(
    watch,
    () => matches(query),
    () => onServer,
  );
}

/** Whether this is a phone, asked once. */
export const isPhone = (): boolean => matches(PHONE);

/** Whether this is a phone: it has a menu of its own in place of the sidebar. */
export const usePhone = (): boolean => useMediaQuery(PHONE);

/** Whether the window is narrower than 640px, where a row's content takes two lines. */
export const useCompact = (): boolean => useMediaQuery("(max-width: 639px)");

/** Whether menus, pickers and dialogs rise from the foot of the screen, on a phone held upright: the variant `foot`. */
export const usePhoneSheet = (): boolean => useMediaQuery(UPRIGHT);
