import { useSyncExternalStore } from "react";

const PHONE = "(max-width: 639px)";

function subscribe(onChange: () => void) {
  if (typeof window === "undefined" || !window.matchMedia) return () => {};
  const query = window.matchMedia(PHONE);
  query.addEventListener("change", onChange);
  return () => query.removeEventListener("change", onChange);
}

const phone = () => typeof window !== "undefined" && !!window.matchMedia?.(PHONE).matches;

export function usePhone(): boolean {
  return useSyncExternalStore(subscribe, phone, () => false);
}
