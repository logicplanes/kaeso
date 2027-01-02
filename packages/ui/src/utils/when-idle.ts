const IDLE_TIMEOUT_MS = 2000;
const IDLE_FALLBACK_MS = 300;

let first: Promise<void> | undefined;

/**
 * Until this has come, such as an app's first page, nothing counts as idle: what waits for that would take the line from it.
 * One that fails ends the wait too, and of two the later one counts.
 */
export function idleAfter(moment: Promise<unknown>): void {
  const over = () => {
    if (first === wait) first = undefined;
  };
  const wait: Promise<void> = moment.then(over, over);
  first = wait;
}

export function whenIdle(run: () => void): () => void {
  if (first) {
    let stop: (() => void) | undefined;
    let gone = false;
    void first.then(() => {
      if (!gone) stop = whenIdle(run);
    });
    return () => {
      gone = true;
      stop?.();
    };
  }
  if (typeof requestIdleCallback === "function") {
    const id = requestIdleCallback(run, { timeout: IDLE_TIMEOUT_MS });
    return () => cancelIdleCallback(id);
  }
  const id = setTimeout(run, IDLE_FALLBACK_MS);
  return () => clearTimeout(id);
}
