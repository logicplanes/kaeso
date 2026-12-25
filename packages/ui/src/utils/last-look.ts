import { useCallback, useLayoutEffect, useRef } from "react";
import { ms } from "./resize-motion.js";

const PAIRED = "input, textarea, [data-dialog-body]";

/** What an element of the stylesheet's `away` looks like when it isn't there: the way it comes and goes. */
function awayOf(el: HTMLElement): Keyframe {
  const style = getComputedStyle(el);
  return { opacity: style.getPropertyValue("--k-gone").trim() || "0", transform: style.getPropertyValue("--k-away").trim() || "none" };
}

// An owner that takes its open dialog out of the page would make it vanish in one frame. A copy that nothing can reach plays the
// way out instead, so a dialog always leaves the same way, whoever closes it and however.
function leave(popup: HTMLElement) {
  const root = document.documentElement;
  if (!popup.isConnected || !popup.hasAttribute("data-open") || typeof popup.animate !== "function") return;
  if (!root.hasAttribute("data-k-pointer") || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  let layer: HTMLElement = popup;
  while (layer.parentElement && !layer.parentElement.matches("body, [data-portal-container]")) layer = layer.parentElement;
  const place = layer.parentElement;
  if (!place) return;
  const copy = layer.cloneNode(true) as HTMLElement;
  const originals = [...layer.querySelectorAll<HTMLInputElement>(PAIRED)];
  const looks = originals.map((el) => ({ value: el.value, top: el.scrollTop }));
  const duration = ms(getComputedStyle(root).getPropertyValue("--k-duration-close-overlay"));
  const parts = [...copy.querySelectorAll<HTMLElement>("[data-backdrop], [data-phone-layer]")].map((el) => [el, el.hasAttribute("data-phone-layer")] as const);
  copy.inert = true;
  for (const el of [copy, ...copy.querySelectorAll("*")])
    for (const name of ["id", "role", "data-open", "data-phone-layer", "autofocus"]) el.removeAttribute(name);
  queueMicrotask(() => {
    if (popup.isConnected || !place.isConnected) return;
    for (const [el] of parts) el.style.setProperty("transition-duration", "0s", "important");
    place.append(copy);
    copy.querySelectorAll<HTMLInputElement>(PAIRED).forEach((el, i) => {
      const look = looks[i];
      if (!look) return;
      if ("value" in el) el.value = look.value;
      el.scrollTop = look.top;
    });
    const runs = parts.map(([el, isPopup]) =>
      el.animate([{}, isPopup ? awayOf(el) : { opacity: 0 }], { duration, easing: "cubic-bezier(0.23, 1, 0.32, 1)", fill: "forwards" }),
    );
    void Promise.allSettled(runs.map((run) => run.finished)).then(() => copy.remove());
  });
}

/** Give a layer's popup this ref, and it plays its way out also when its owner removes it while it is open. */
export function useLastLook(): (el: HTMLElement | null) => void {
  const popup = useRef<HTMLElement | null>(null);
  useLayoutEffect(
    () => () => {
      if (popup.current) leave(popup.current);
    },
    [],
  );
  return useCallback((el: HTMLElement | null) => {
    if (el) popup.current = el;
  }, []);
}
