import { queryClient } from "~/query";

const LOOK_MS = 200;
const QUIET_LOOKS = 3;
const AT_THE_LATEST = 5000;
const SIGNS = ["pointermove", "pointerdown", "touchstart", "keydown", "popstate"];

let settle = () => {};
const still = new Promise<void>((resolve) => {
  settle = resolve;
});
for (const sign of SIGNS) window.addEventListener(sign, () => settle(), { once: true, capture: true, passive: true });

/**
 * Once the first page stands and nothing is on its way any more, or as soon as somebody touches anything. What no page needs
 * for its content waits for this, such as the menus and the notices: on a slow line it would take the wire from the page.
 */
export const whenStill = (): Promise<void> => still;

let latest: ReturnType<typeof setTimeout> | undefined;

/**
 * From the shell on, five seconds count as still whatever is on its way: when an answer hangs, also one its page waits for before
 * it is drawn, the notice that the gateway can't be reached has to be able to come.
 */
export function stillAtTheLatest(): void {
  latest ??= setTimeout(settle, AT_THE_LATEST);
}

/** Starts to look, once a page is drawn; gives back what ends it. */
export function lookForStill(): () => void {
  let quiet = 0;
  const timer = setInterval(() => {
    quiet = queryClient.isFetching() ? 0 : quiet + 1;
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
