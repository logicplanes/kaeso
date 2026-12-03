/** One clock for every number that counts up on the page: a frame loop that writes at most ten times a second (once with
 * reduced motion), and none while the tab is hidden or nothing counts. */
type Tick = (now: number) => void;

const ticks = new Set<Tick>();
let frame = 0;
let last = 0;

const reduced = () => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
export const tickEvery = (): number => (reduced() ? 1000 : 100);

function step(now: number) {
  frame = 0;
  if (document.hidden || !ticks.size) return;
  if (now - last >= tickEvery()) {
    last = now;
    for (const t of ticks) t(now);
  }
  frame = requestAnimationFrame(step);
}

function start() {
  if (!frame && ticks.size && !document.hidden) frame = requestAnimationFrame(step);
}

function visibility() {
  if (!document.hidden) start();
}

export function onTick(t: Tick): () => void {
  if (!ticks.size) {
    last = 0;
    document.addEventListener("visibilitychange", visibility);
  }
  ticks.add(t);
  t(performance.now());
  start();
  return () => {
    ticks.delete(t);
    if (ticks.size) return;
    document.removeEventListener("visibilitychange", visibility);
    cancelAnimationFrame(frame);
    frame = 0;
  };
}
