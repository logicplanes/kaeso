import { useSyncExternalStore } from "react";

/**
 * What a phone is, in this one place: a finger, and a screen narrower than 640px or, held sideways, lower than 480px. A small
 * window of a desktop is none, nor is a tablet. The Tailwind variant `phone` in kaeso.css is the same query.
 */
export const PHONE = "(pointer: coarse) and (max-width: 639px), (pointer: coarse) and (max-height: 479px)";
// Little room for content, on whatever screen.
const COMPACT = "(max-width: 639px)";

const matches = (query: string) => typeof window !== "undefined" && !!window.matchMedia?.(query).matches;

function watch(query: string, onChange: () => void) {
  if (typeof window === "undefined" || !window.matchMedia) return () => {};
  const media = window.matchMedia(query);
  media.addEventListener("change", onChange);
  return () => media.removeEventListener("change", onChange);
}

const watchPhone = (onChange: () => void) => watch(PHONE, onChange);
const watchCompact = (onChange: () => void) => watch(COMPACT, onChange);
const compact = () => matches(COMPACT);
const unknown = () => false;

/** Whether this is a phone, asked once. */
export const isPhone = (): boolean => matches(PHONE);

/** Whether this is a phone: it has a menu of its own in place of the sidebar. */
export function usePhone(): boolean {
  return useSyncExternalStore(watchPhone, isPhone, unknown);
}

/** Whether the window is narrower than 640px, where a row's content takes two lines. */
export function useCompact(): boolean {
  return useSyncExternalStore(watchCompact, compact, unknown);
}

/** Whether menus, pickers and dialogs rise from the foot of the screen: on a phone held upright. */
export function usePhoneSheet(): boolean {
  const phone = usePhone();
  const narrow = useCompact();
  return phone && narrow;
}
