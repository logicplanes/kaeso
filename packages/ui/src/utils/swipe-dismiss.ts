import { useEffect } from "react";

// A flick toward the edge faster than this (px/ms) dismisses however short it is; a slow drag has to cover a quarter.
export const DISMISS_VELOCITY = 0.11;
export const DISMISS_DISTANCE = 0.25;
const SLOP = 8;
const STRETCH = 40;
// Speed is read over the last 100ms before release. Its start lies between the reports around it, or, after a still
// report (touch-down, or no change), within the frame before the next one, so a flick after a rest can be one move.
const RECENT = 100;
const FRAME = 17;

/** Drags `el` toward its edge and dismisses it there; with `handle`, only a drag that starts on it counts, so the rest scrolls. `onDrag` hears how far it is out, from 0 to 1, and null once the finger lifts. */
export function useSwipeDismiss(
  el: HTMLElement | null,
  side: "left" | "right" | "bottom",
  onDismiss: () => void,
  enabled = true,
  handle?: string,
  onDrag?: (out: number | null) => void,
) {
  useEffect(() => {
    if (!el || !enabled) return;
    const toward = side === "left" ? -1 : 1;
    const down = side === "bottom";
    const along = (e: { clientX: number; clientY: number }) => (down ? e.clientY : e.clientX);
    const across = (e: { clientX: number; clientY: number }) => (down ? e.clientX : e.clientY);
    const move = (by: string) => `translate${down ? "Y" : "X"}(${by})`;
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
      for (const c of coalesced.length ? coalesced : [e]) sample(along(c), c.timeStamp);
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
      el.style.transform = move(`${out}px`);
      onDrag?.(Math.min(1, Math.max(0, (offset * toward) / (down ? el.offsetHeight : el.offsetWidth))));
    };
    const reset = () => {
      pointer = null;
      if (dragging) onDrag?.(null);
      dragging = false;
      el.removeAttribute("data-swiping");
    };
    const press = (e: PointerEvent) => {
      if (handle && !(e.target instanceof Element && e.target.closest(handle))) return;
      if (pointer !== null || !e.isPrimary || e.pointerType === "mouse" || e.button !== 0) return;
      pointer = e.pointerId;
      startX = along(e);
      startY = across(e);
      dx = 0;
      samples = [];
      sample(along(e), e.timeStamp);
    };
    const drag = (e: PointerEvent) => {
      if (e.pointerId !== pointer) return;
      dx = along(e) - startX;
      samplesOf(e);
      if (!dragging) {
        const dy = across(e) - startY;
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
      sample(along(e), e.timeStamp);
      const speed = releaseSpeed();
      reset();
      if (!swiped) return;
      if (toEdge > 0 && (speed > DISMISS_VELOCITY || toEdge > (down ? el.offsetHeight : el.offsetWidth) * DISMISS_DISTANCE)) {
        el.style.transform = move(`${toward * 100}%`);
        onDismiss();
        // A layer that asks first, or can't close now, comes back.
        requestAnimationFrame(() => {
          if (el.isConnected && el.hasAttribute("data-open")) el.style.transform = "";
        });
      } else {
        el.style.transform = "";
      }
    };
    const cancel = (e: PointerEvent) => {
      if (e.pointerId !== pointer) return;
      reset();
      el.style.transform = "";
    };
    el.addEventListener("pointerdown", press);
    el.addEventListener("pointermove", drag);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", cancel);
    return () => {
      el.removeEventListener("pointerdown", press);
      el.removeEventListener("pointermove", drag);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", cancel);
      // Closed in the middle of a drag, by Escape or going back, it goes from where the finger left it.
      if (dragging) el.style.transform = "";
      reset();
    };
  }, [el, side, onDismiss, enabled, handle, onDrag]);
}
