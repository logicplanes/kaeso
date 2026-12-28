import { useLayoutEffect, useRef } from "react";
import { usePhoneSheet } from "../hooks/use-phone.js";

interface Size {
  w: number;
  h: number;
}

const px = (v: string) => parseFloat(v) || 0;
/** A duration of the stylesheet in milliseconds: built, it may be written in seconds. */
export const ms = (v: string) => px(v) * (/\ds\s*$/.test(v) ? 1000 : 1);
const sizeOf = (box: HTMLElement): Size => {
  const s = getComputedStyle(box);
  return { w: px(s.width), h: px(s.height) };
};
const near = (a: Size, b: Size) => Math.abs(a.h - b.h) < 0.5 && Math.abs(a.w - b.w) < 0.5;
const viewport = () => `${window.innerWidth}x${window.innerHeight}`;
// A part that opens grows by itself, frame by frame, or is there at once from the keyboard, and the box with it. One that
// comes or goes with the whole content is no part that opens.
const partHeads = (box: HTMLElement) => new Map([...box.querySelectorAll("[data-part-head]")].map((h) => [h, h.getAttribute("aria-expanded")]));
const partMotions = (box: HTMLElement) => [...box.querySelectorAll(".collapse-motion")].flatMap((p) => p.getAnimations?.() ?? []);
const reducedMotion = () => !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
const anchoredPopup = (box: HTMLElement) =>
  [...document.querySelectorAll("[data-side][data-align]")].some(
    (p) => !box.contains(p) && p.getClientRects().length > 0 && p.querySelector("[role=listbox], [role=menu], [role=grid]"),
  );
// On a Mac the press that opens the browser's own menu has no end of its own.
const PRESS_ENDS = ["pointerup", "pointercancel", "contextmenu"];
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

/** Moves a box to the size its content takes. One with a `page` lies over the page, in the middle of the window by its styles, so
    the way there is one movement with its size. While somebody searches in its list it keeps its height, or it would shrink to
    the last row with every letter, until it shows another page. */
export function useResizeMotion(box: HTMLElement | null, onSettle?: (() => void) | undefined, page?: string | undefined) {
  const settled = useRef(onSettle);
  const sync = useRef<((turned?: boolean) => void) | null>(null);
  const shown = useRef(page);
  const phone = usePhoneSheet();
  const centred = page !== undefined && !phone;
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
    let lasts = 0;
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
      const run = box.animate(
        [
          { width: `${from.w}px`, height: `${from.h}px` },
          { width: `${to.w}px`, height: `${to.h}px` },
        ],
        { duration, easing },
      );
      run.currentTime = at;
      // A box that gets wider lays its parts out anew in every frame, and each time its motion starts again from where it is.
      if (pressed) freeze(run);
      motion = run;
      origin = from;
      lasts = duration;
      run.onfinish = () => {
        if (motion !== run) return;
        stop();
        settled.current?.();
      };
    };
    const change = (turned = false) => {
      const running = motion;
      const at = Number(running?.currentTime ?? 0);
      const from = running ? sizeOf(box) : size;
      stop();
      if (turned) box.style.minHeight = "";
      const to = sizeOf(box);
      const style = getComputedStyle(box);
      const duration = ms(style.getPropertyValue("--k-duration-dialog"));
      const easing = style.getPropertyValue("--k-ease-drawer").trim() || "ease-out";
      if (running && origin && size && near(to, size)) return play(origin, to, lasts, easing, at);
      size = to;
      const resized = view !== (view = viewport());
      const were = heads;
      heads = partHeads(box);
      const parted = [...heads].some(([h, open]) => were.has(h) && were.get(h) !== open);
      const atOnce = reducedMotion() || anchoredPopup(box) || (!turned && (parted || partMotions(box).length > 0));
      if (!from || near(from, to) || resized || !duration || (atOnce && !pressed) || typeof box.animate !== "function" || box.matches(LEAVING)) {
        settled.current?.();
        return;
      }
      // What would be there at once waits for the end of a press as well.
      play(from, to, atOnce ? 1 : duration, easing, 0);
    };
    // What a finger or a pointer is on stands still until the press is over, or the click would go nowhere.
    const hold = ({ button }: PointerEvent) => {
      if (pressed || button) return;
      pressed = true;
      const parts = partMotions(box);
      for (const run of [motion, ...parts]) if (run) freeze(run);
      const release = () => {
        for (const end of PRESS_ENDS) window.removeEventListener(end, release, true);
        pressed = false;
        setTimeout(() => {
          for (const run of [motion, ...parts]) if (run?.playState === "paused") run.play();
        });
      };
      for (const end of PRESS_ENDS) window.addEventListener(end, release, true);
    };
    box.addEventListener("pointerdown", hold);
    const search = ({ target }: Event) => {
      if (size && (target as Element).matches("[type=search]")) box.style.minHeight ||= `${size.h}px`;
    };
    // A window of another size may leave it other room, which it takes at once.
    const refit = () => {
      stop();
      box.style.minHeight = "";
      size = sizeOf(box);
      view = viewport();
      settled.current?.();
    };
    if (centred) {
      box.addEventListener("input", search);
      window.addEventListener("resize", refit);
    }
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
      box.removeEventListener("input", search);
      window.removeEventListener("resize", refit);
      stop();
    };
  }, [box, centred]);
}
