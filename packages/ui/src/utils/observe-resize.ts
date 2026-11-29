import { flushSync } from "react-dom";

const due = new Set<() => void>();
let frame: number | null = null;
let held: Promise<unknown> | null = null;

function commitDue() {
  frame = null;
  if (held) return;
  const runs = [...due];
  due.clear();
  flushSync(() => {
    for (const run of runs) run();
  });
}

// Runs in the next frame, together with everything else measured until then, in one commit. Returns a cancel.
export function nextFrame(run: () => void): () => void {
  due.add(run);
  frame ??= requestAnimationFrame(commitDue);
  return () => due.delete(run);
}

// Keeps what resizes measure until `until` settles, then applies it in one frame: a sliding sidebar resizes the page
// once, and the page's tables and charts answer that after the slide instead of taking the main thread during it.
export function holdResizes(until: Promise<unknown>) {
  held = until;
  const release = () => {
    if (held !== until) return;
    held = null;
    if (due.size) frame ??= requestAnimationFrame(commitDue);
  };
  until.then(release, release);
}

export function observeResize(targets: Iterable<Element>, onResize: (entries: readonly ResizeObserverEntry[]) => void): () => void {
  if (typeof ResizeObserver === "undefined") return () => {};
  let latest: readonly ResizeObserverEntry[] = [];
  const run = () => onResize(latest);
  const observer = new ResizeObserver((entries) => {
    latest = entries;
    nextFrame(run);
  });
  for (const target of targets) observer.observe(target);
  return () => {
    due.delete(run);
    observer.disconnect();
  };
}
