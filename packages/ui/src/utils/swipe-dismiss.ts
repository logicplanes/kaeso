import { useEffect } from "react";

// A flick toward the edge faster than this (px/ms) dismisses however short it is; a slow drag has to cover a quarter.
export const DISMISS_VELOCITY = 0.11;
export const DISMISS_DISTANCE = 0.25;
const SLOP = 8;
const STRETCH = 40;
// The flick's speed is read over the last 100ms before release, so a slow drag that ends in a pause never counts.
// Where the finger was when that window began comes from the reports around it: a finger already moving moved between
// them, however far apart the browser delivered them; a finger that had been still (touch-down, or no change since the
// report before) only started within the frame before the next report, so a flick after a rest can be a single move.
const RECENT = 100;
const FRAME = 17;

export function useSwipeDismiss(el: HTMLElement | null, side: "left" | "right", onDismiss: () => void, enabled = true) {
  useEffect(() => {
    if (!el || !enabled) return;
    const toward = side === "left" ? -1 : 1;
    let pointer: number | null = null;
    let startX = 0;
    let startY = 0;
    let dx = 0;
    let dragging = false;
    let samples: { x: number; at: number }[] = [];
    const sample = (x: number, at: number) => {
      samples.push({ x, at });
      const inWindow = samples.findIndex((s) => at - s.at <= RECENT);
      samples = samples.slice(Math.max(0, inWindow - 2));
    };
    const samplesOf = (e: PointerEvent) => {
      const coalesced = e.getCoalescedEvents?.() ?? [];
      for (const c of coalesced.length ? coalesced : [e]) sample(c.clientX, c.timeStamp);
    };
    const releaseSpeed = () => {
      const last = samples.at(-1);
      if (!last) return 0;
      const cutoff = last.at - RECENT;
      const next = samples.findIndex((s) => s.at >= cutoff);
      const [earlier, before, after] = [samples[next - 2], samples[next - 1], samples[next]];
      let from = samples[0] ?? last;
      if (before && after) {
        const still = !earlier || earlier.x === before.x;
        const moving = still ? Math.min(after.at - before.at, FRAME) : after.at - before.at;
        const share = Math.min(1, Math.max(0, cutoff - (after.at - moving)) / moving);
        from = { x: before.x + (after.x - before.x) * share, at: cutoff };
      }
      return last.at > from.at ? ((last.x - from.x) * toward) / (last.at - from.at) : 0;
    };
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
      dx = 0;
      samples = [];
      sample(e.clientX, e.timeStamp);
    };
    const move = (e: PointerEvent) => {
      if (e.pointerId !== pointer) return;
      dx = e.clientX - startX;
      samplesOf(e);
      if (!dragging) {
        const dy = e.clientY - startY;
        if (Math.abs(dy) > SLOP && Math.abs(dy) > Math.abs(dx)) return reset();
        if (Math.abs(dx) <= SLOP) return;
        dragging = true;
        el.setAttribute("data-swiping", "");
        el.setPointerCapture?.(e.pointerId);
      }
      place(dx);
    };
    const up = (e: PointerEvent) => {
      if (e.pointerId !== pointer) return;
      const swiped = dragging;
      const toEdge = dx * toward;
      sample(e.clientX, e.timeStamp);
      const speed = releaseSpeed();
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
