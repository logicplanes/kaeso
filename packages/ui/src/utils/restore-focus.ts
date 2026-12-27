import { useRef } from "react";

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
  const wasOpen = useRef(false);
  if (open && !wasOpen.current) opener.current = focused();
  if (open !== undefined) wasOpen.current = open;
  return {
    initialFocus: () => first(),
    finalFocus: () => {
      // Base UI focuses a returned element even after the focus moved on; its moved-focus check covers only `true` (floating-ui/floating-ui#2607).
      if (focusedElsewhere() || replaced(opener.current)) return false;
      return open !== undefined && opener.current?.isConnected ? opener.current : true;
    },
  };
}
