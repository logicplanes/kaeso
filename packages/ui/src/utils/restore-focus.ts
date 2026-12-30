import { useRef } from "react";
import { followFocus, standIn } from "./stand-in.js";

function focused(): HTMLElement | null {
  if (typeof document === "undefined") return null;
  const a = document.activeElement;
  return a instanceof HTMLElement && a !== document.body ? a : null;
}

function focusedElsewhere(): boolean {
  const layer = focused()?.closest("[role=dialog], [role=alertdialog]");
  return layer === null || !!layer?.hasAttribute("data-open");
}

/** Whether a dialog stands where this one was, as the form does once its loading has a dialog of its own: the focus is its. */
function replaced(opener: HTMLElement | null): boolean {
  const next = [...document.querySelectorAll("[data-dialog-frame]")].pop()?.closest("[data-open]");
  return !!next && !!opener?.isConnected && !next.contains(opener);
}

export function useRestoreFocus(open: boolean | undefined, first: () => HTMLElement | boolean = () => true) {
  const opener = useRef<HTMLElement | null>(null);
  const app = useRef<Element | null>(null);
  const wasOpen = useRef(false);
  if (open && !wasOpen.current) {
    opener.current = focused();
    app.current = opener.current?.closest("body > *") ?? null;
  }
  if (open !== undefined) wasOpen.current = open;
  return {
    initialFocus: () => first(),
    finalFocus: () => {
      // Base UI focuses a returned element even after the focus moved on; its moved-focus check covers only `true` (floating-ui/floating-ui#2607).
      if (focusedElsewhere() || replaced(opener.current)) return false;
      if (open === undefined || !opener.current) return true;
      const back = opener.current;
      // It can leave between this answer and the focus, as the button of a list does that has just got its first row.
      followFocus(back, app.current);
      return back.isConnected ? back : (standIn(back) ?? true);
    },
  };
}
