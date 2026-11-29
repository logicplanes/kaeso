import { useEffect } from "react";

// A flick toward the edge faster than this (px/ms) dismisses however short it is; a slow drag has to cover a quarter.
export const DISMISS_VELOCITY = 0.11;
export const DISMISS_DISTANCE = 0.25;
const SLOP = 8;
const STRETCH = 40;

export function useSwipeDismiss(el: HTMLElement | null, side: "left" | "right", onDismiss: () => void, enabled = true) {
  useEffect(() => {
    if (!el || !enabled) return;
    const toward = side === "left" ? -1 : 1;
    let pointer: number | null = null;
    let startX = 0;
    let startY = 0;
    let startAt = 0;
    let dx = 0;
    let dragging = false;
    const place = (offset: number) => {
      const out = offset * toward > 0 ? offset : (offset * STRETCH) / (STRETCH + Math.abs(offset));
      el.style.transform = `translateX(${out}px)`;
    };
    const reset = () => {
      pointer = null;
      dragging = false;
      el.removeAttribute("data-swiping");
    };
    const down = (e: PointerEvent) => {
      if (pointer !== null || !e.isPrimary || e.pointerType === "mouse" || e.button !== 0) return;
      pointer = e.pointerId;
      startX = e.clientX;
      startY = e.clientY;
      startAt = e.timeStamp;
      dx = 0;
    };
    const move = (e: PointerEvent) => {
      if (e.pointerId !== pointer) return;
      dx = e.clientX - startX;
      if (!dragging) {
        const dy = e.clientY - startY;
        if (Math.abs(dy) > SLOP && Math.abs(dy) > Math.abs(dx)) return reset();
        if (Math.abs(dx) <= SLOP) return;
        dragging = true;
        startAt = e.timeStamp;
        el.setAttribute("data-swiping", "");
        el.setPointerCapture?.(e.pointerId);
      }
      place(dx);
    };
    const up = (e: PointerEvent) => {
      if (e.pointerId !== pointer) return;
      const swiped = dragging;
      const toEdge = dx * toward;
      const speed = toEdge / Math.max(1, e.timeStamp - startAt);
      reset();
      if (!swiped) return;
      if (toEdge > 0 && (speed > DISMISS_VELOCITY || toEdge > el.offsetWidth * DISMISS_DISTANCE)) {
        el.style.transform = `translateX(${toward * 100}%)`;
        onDismiss();
      } else {
        el.style.transform = "";
      }
    };
    const cancel = (e: PointerEvent) => {
      if (e.pointerId !== pointer) return;
      reset();
      el.style.transform = "";
    };
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", cancel);
    return () => {
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", cancel);
    };
  }, [el, side, onDismiss, enabled]);
}
