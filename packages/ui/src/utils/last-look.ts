import { useCallback, useLayoutEffect, useRef } from "react";
import { ms } from "./resize-motion.js";

const PARTS = "[data-backdrop], [data-phone-layer]";
const HOLDS = "input, textarea, [data-dialog-body]";
// Radios of one name are one group, so a copy that kept it would take the choice from those that are still there.
const MARKS = [
  "id",
  "name",
  "form",
  "for",
  "role",
  "aria-live",
  "data-open",
  "data-closed",
  "data-ending-style",
  "data-phone-layer",
  "data-dialog-frame",
  "autofocus",
];

const lookOf = (el: Element): Keyframe => {
  const { opacity, transform } = getComputedStyle(el);
  return { opacity, transform };
};

/** Where a layer is while it isn't there: what the stylesheet's `away` reads. */
const awayOf = (el: Element): Keyframe => {
  const style = getComputedStyle(el);
  return { opacity: style.getPropertyValue("--k-gone").trim() || "0", transform: style.getPropertyValue("--k-away").trim() || "none" };
};

// An owner that takes its dialog out of the page, open or halfway closed, would make it vanish in one frame. A copy that nothing
// can reach plays the way out instead, so a dialog always leaves the same way, whoever closes it and however.
function leave(popup: HTMLElement) {
  const root = document.documentElement;
  if (!popup.isConnected || typeof popup.animate !== "function") return;
  if (!popup.hasAttribute("data-open") && !popup.getAnimations().length) return;
  if (!root.hasAttribute("data-k-pointer") || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  let layer: HTMLElement = popup;
  while (layer.parentElement && !layer.parentElement.matches("body, [data-portal-container]")) layer = layer.parentElement;
  const place = layer.parentElement;
  if (!place) return;
  const copy = layer.cloneNode(true) as HTMLElement;
  const looks = [...layer.querySelectorAll(PARTS)].map(lookOf);
  const held = [...layer.querySelectorAll<HTMLInputElement>(HOLDS)].map((el) => ({ value: el.value, top: el.scrollTop }));
  const parts = [...copy.querySelectorAll<HTMLElement>(PARTS)].map((el) => ({
    el,
    away: el.hasAttribute("data-phone-layer") ? awayOf : () => ({ opacity: 0 }),
  }));
  const options = {
    duration: ms(getComputedStyle(root).getPropertyValue("--k-duration-close-overlay")),
    easing: "cubic-bezier(0.23, 1, 0.32, 1)",
    fill: "forwards" as const,
  };
  copy.inert = true;
  copy.setAttribute("aria-hidden", "true");
  for (const el of [copy, ...copy.querySelectorAll("*")]) for (const mark of MARKS) el.removeAttribute(mark);
  queueMicrotask(() => {
    if (popup.isConnected || !place.isConnected) return;
    for (const { el } of parts) el.style.setProperty("transition-duration", "0s", "important");
    place.append(copy);
    copy.querySelectorAll<HTMLInputElement>(HOLDS).forEach((el, i) => {
      const was = held[i];
      if (!was) return;
      if ("value" in el) el.value = was.value;
      el.scrollTop = was.top;
    });
    const runs = parts.map(({ el, away }, i) => el.animate([looks[i] ?? {}, away(el)], options));
    void Promise.allSettled(runs.map((run) => run.finished)).then(() => copy.remove());
  });
}

/** Give a layer's popup this ref, and it plays its way out also when its owner takes it away. */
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
