import { useLayoutEffect, useRef } from "react";
import { findPlace, roomOver } from "./window-middle.js";

interface Size {
  w: number;
  h: number;
  /** Where its head stands, and how far that is from its place while it moves there. */
  top: number;
  away: number;
}

const px = (v: string) => parseFloat(v) || 0;
/** A duration of the stylesheet in milliseconds: built, it may be written in seconds. */
export const ms = (v: string) => px(v) * (/\ds\s*$/.test(v) ? 1000 : 1);
const sizeOf = (box: HTMLElement): Size => {
  const s = getComputedStyle(box);
  return { w: px(s.width), h: px(s.height), top: box.offsetTop, away: px(s.marginTop) };
};
const near = (a: Size, b: Size) => Math.abs(a.h - b.h) < 0.5 && Math.abs(a.w - b.w) < 0.5 && Math.abs(a.away - b.away) < 0.5;
const viewport = () => `${window.innerWidth}x${window.innerHeight}`;
// A part that opens grows by itself, frame by frame, or is there at once from the keyboard, and the box with it. One that
// comes or goes with the whole content is no part that opens.
const partHeads = (box: HTMLElement) => new Map([...box.querySelectorAll("[data-part-head]")].map((h) => [h, h.getAttribute("aria-expanded")]));
const partMoves = (box: HTMLElement) => [...box.querySelectorAll(".collapse-motion")].some((p) => p.getAnimations?.().length);
const reducedMotion = () => !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
const anchoredList = (box: HTMLElement) =>
  [...document.querySelectorAll("[data-side][data-align]")].some(
    (p) => !box.contains(p) && p.getClientRects().length > 0 && p.querySelector("[role=listbox], [role=menu]"),
  );
const LEAVING = "[data-ending-style], [data-closed]";
const isBody = (el: Element) => el.hasAttribute("data-dialog-body");

// Setting the time completes the pause at once; alone it takes effect a frame later, a few pixels on.
function freeze(run: Animation) {
  const at = run.currentTime;
  run.pause();
  run.currentTime = at;
}

export function resizeSources(box: Element): Element[] {
  const kids = [...box.children];
  const only = kids.length === 1 ? kids[0] : undefined;
  if (only && !isBody(only)) return resizeSources(only);
  return kids.flatMap((c) => (isBody(c) ? [...c.children] : [c]));
}

/** Moves a box to the size its content takes. One with a `page` stands in the middle of the window: its head stays where it opened,
    and another page that would stand far from the middle finds it anew, in the same movement. */
export function useResizeMotion(box: HTMLElement | null, onSettle?: (() => void) | undefined, page?: string | undefined) {
  const settled = useRef(onSettle);
  const sync = useRef<((turned?: boolean) => void) | null>(null);
  const shown = useRef(page);
  const centred = page !== undefined;
  useLayoutEffect(() => {
    settled.current = onSettle;
    const turned = shown.current !== page;
    shown.current = page;
    sync.current?.(turned);
  });
  useLayoutEffect(() => {
    if (!box || typeof ResizeObserver === "undefined") return;
    let size: Size | null = null;
    let view = viewport();
    let heads = partHeads(box);
    let motion: Animation | null = null;
    let origin: Size | null = null;
    let pressed = false;
    const watched = new Set<Element>();
    const stop = () => {
      motion?.cancel();
      motion = null;
      box.removeAttribute("data-resizing");
      for (const body of box.querySelectorAll("[data-resize-clip]")) body.removeAttribute("data-resize-clip");
    };
    const play = (from: Size, to: Size, duration: number, easing: string, at: number) => {
      for (const body of box.querySelectorAll<HTMLElement>("[data-dialog-body]"))
        if (body.scrollHeight <= body.clientHeight) body.setAttribute("data-resize-clip", "");
      box.setAttribute("data-resizing", "");
      const moves = from.away !== to.away;
      const run = box.animate(
        [
          { width: `${from.w}px`, height: `${from.h}px`, ...(moves && { marginTop: `${from.away}px` }) },
          { width: `${to.w}px`, height: `${to.h}px`, ...(moves && { marginTop: `${to.away}px` }) },
        ],
        { duration, easing },
      );
      run.currentTime = at;
      // A box that gets wider lays its parts out anew in every frame, and each time its motion starts again from where it is.
      if (pressed) freeze(run);
      motion = run;
      origin = from;
      run.onfinish = () => {
        if (motion !== run) return;
        stop();
        settled.current?.();
      };
    };
    const change = (turned = false) => {
      const running = motion;
      const at = Number(running?.currentTime ?? 0);
      let from = running ? sizeOf(box) : size;
      stop();
      if (centred && !from) findPlace(box);
      if (centred && from && turned && !box.matches(LEAVING) && findPlace(box, true)) from = { ...from, away: from.top - box.offsetTop };
      const to = sizeOf(box);
      const style = getComputedStyle(box);
      const duration = ms(style.getPropertyValue("--k-duration-dialog"));
      const easing = style.getPropertyValue("--k-ease-drawer").trim() || "ease-out";
      if (running && origin && size && near(to, size) && Math.abs(to.top - size.top) < 0.5) return play(origin, to, duration, easing, at);
      size = to;
      const resized = view !== (view = viewport());
      const were = heads;
      heads = partHeads(box);
      const parted = [...heads].some(([h, open]) => were.has(h) && were.get(h) !== open);
      if (
        !from ||
        near(from, to) ||
        resized ||
        !duration ||
        reducedMotion() ||
        anchoredList(box) ||
        (!turned && (parted || partMoves(box))) ||
        typeof box.animate !== "function" ||
        box.matches(LEAVING)
      ) {
        settled.current?.();
        return;
      }
      play(from, to, duration, easing, 0);
    };
    // What a finger or a pointer is on stands still until the press is over, or the click would go nowhere.
    const hold = () => {
      if (!motion || pressed) return;
      pressed = true;
      freeze(motion);
      const release = () => {
        window.removeEventListener("pointerup", release);
        window.removeEventListener("pointercancel", release);
        setTimeout(() => {
          pressed = false;
          motion?.play();
        });
      };
      window.addEventListener("pointerup", release);
      window.addEventListener("pointercancel", release);
    };
    box.addEventListener("pointerdown", hold);
    // A window of another size has another middle.
    const recentre = () => {
      if (!roomOver(box)) return;
      stop();
      findPlace(box);
      size = sizeOf(box);
      view = viewport();
      settled.current?.();
    };
    if (centred) window.addEventListener("resize", recentre);
    else box.parentElement?.style.removeProperty("--k-head");
    const observer = new ResizeObserver(() => change());
    sync.current = (turned) => {
      const now = new Set(resizeSources(box));
      let gone = false;
      for (const el of watched) {
        if (now.has(el)) continue;
        observer.unobserve(el);
        watched.delete(el);
        gone = true;
      }
      for (const el of now) {
        if (watched.has(el)) continue;
        observer.observe(el);
        watched.add(el);
      }
      if (gone || turned || (!motion && size && !near(sizeOf(box), size))) change(turned);
    };
    sync.current();
    return () => {
      sync.current = null;
      observer.disconnect();
      box.removeEventListener("pointerdown", hold);
      window.removeEventListener("resize", recentre);
      stop();
    };
  }, [box, centred]);
}
