import { queryClient } from "~/query";

const LOOK_MS = 50;
const QUIET_LOOKS = 12;
const AT_THE_LATEST = 5000;
const SIGNS = ["pointermove", "pointerdown", "touchstart", "keydown", "popstate"];

let settle!: () => void;
const still = new Promise<void>((resolve) => {
  settle = resolve;
});
let stands!: () => void;
const drawn = new Promise<void>((resolve) => {
  stands = resolve;
});
let isThere = false;
void still.then(() => stands());
void drawn.then(() => (isThere = true));
for (const sign of SIGNS) window.addEventListener(sign, () => settle(), { once: true, capture: true, passive: true });

/**
 * Once the first page stands and nothing is on its way any more, or as soon as somebody touches anything. What no page needs
 * for its content waits for this, such as the menus and the notices: on a slow line it would take the wire from the page.
 */
export const whenStill = (): Promise<void> => still;

/**
 * As soon as the first page stands whole, a moment before it counts as still: for what somebody may
 * press at once, such as a phone's menu. The wire is free by then.
 */
export const whenDrawn = (): Promise<void> => drawn;

export const isDrawn = (): boolean => isThere;

/** So many milliseconds after the first page stands: for what one of the next presses may need. Gives back what takes it off again. */
export function wellAfterDrawn(run: () => void, ms: number): () => void {
  let gone = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  void drawn.then(() => {
    if (!gone) timer = setTimeout(run, ms);
  });
  return () => {
    gone = true;
    clearTimeout(timer);
  };
}

let latest: ReturnType<typeof setTimeout> | undefined;

/**
 * From the shell on, five seconds count as still whatever is on its way: when an answer hangs, also one its page waits for before
 * it is drawn, the notice that the gateway can't be reached has to be able to come.
 */
export function stillAtTheLatest(): void {
  shellAt = performance.now();
  latest ??= setTimeout(settle, AT_THE_LATEST);
}

let shellAt = 0;
let pressedAt = 0;
for (const press of ["pointerdown", "keydown"]) window.addEventListener(press, () => (pressedAt = performance.now()), { capture: true, passive: true });

/** When the shell came to stand: a person who had to sign in was at the form until then. */
export const shellSince = (): number => shellAt;

/** Whether somebody pressed anything after that moment: they are at work. */
export const pressedSince = (moment: number): boolean => pressedAt > moment;

/**
 * Whether the page in view is whole: with nothing on its way and no bars where something is still to come. The answers alone don't
 * say it, for between two of them, or while the page's own code comes or a slow device draws, none is on its way either.
 */
export const pageStands = (): boolean => !queryClient.isFetching() && !!document.querySelector("main h1") && !document.querySelector("main .animate-skeleton");

/** Starts to look, once a page is drawn; gives back what ends it. */
export function lookForStill(): () => void {
  let quiet = 0;
  const timer = setInterval(() => {
    quiet = pageStands() ? quiet + 1 : 0;
    if (quiet) stands();
    if (quiet < QUIET_LOOKS) return;
    clearInterval(timer);
    settle();
  }, LOOK_MS);
  return () => clearInterval(timer);
}

/** Whether only what somebody asks for is to be fetched: their device saves data, or the line is as slow as 2G. */
export function savesData(): boolean {
  const line = (navigator as Navigator & { connection?: { saveData?: boolean; effectiveType?: string } }).connection;
  return line?.saveData === true || /2g/.test(line?.effectiveType ?? "");
}
