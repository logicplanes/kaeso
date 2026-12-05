type Tick = (now: number) => void;

const TICK_MS = 200;

// Each place that counts (a table row, a sheet's tiles) is watched once, however many numbers count in it.
interface Place {
  ticks: Set<Tick>;
  shown: boolean;
}
const places = new Map<Element, Place>();
let timer: ReturnType<typeof setTimeout> | undefined;
let watcher: { of: unknown; seen: IntersectionObserver | null } | undefined;

/** Whether numbers stay still: with reduced motion nothing on the page counts. */
export const stillNumbers = (): boolean => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

function write(place: Place, now: number) {
  for (const tick of place.ticks) tick(now);
}

function writeShown() {
  const now = performance.now();
  for (const place of places.values()) if (place.shown) write(place, now);
}

function anyShown(): boolean {
  for (const place of places.values()) if (place.shown) return true;
  return false;
}

function step() {
  timer = undefined;
  if (document.hidden || !anyShown()) return;
  writeShown();
  timer = setTimeout(step, TICK_MS);
}

function start() {
  if (timer === undefined && !document.hidden && anyShown()) timer = setTimeout(step, TICK_MS);
}

function visibility() {
  if (document.hidden) return;
  writeShown();
  start();
}

// Rows the table keeps just above and below the screen, and a sheet's tiles under another sheet, aren't written until they show.
function screen(): IntersectionObserver | null {
  const of = typeof IntersectionObserver === "function" ? IntersectionObserver : null;
  if (watcher?.of !== of)
    watcher = {
      of,
      seen:
        of &&
        new of((entries) => {
          const now = performance.now();
          for (const e of entries) {
            const place = places.get(e.target);
            if (!place) continue;
            place.shown = e.isIntersecting;
            if (place.shown) write(place, now);
          }
          start();
        }),
    };
  return watcher.seen;
}

/** One clock for every number that counts up on the page: `tick` writes five times a second while `el`'s row (or `el`, outside
 * a table) is on screen, and never while the tab is hidden. */
export function onTick(el: Element, tick: Tick): () => void {
  if (!places.size) document.addEventListener("visibilitychange", visibility);
  const at = el.closest("[role=row]") ?? el;
  let place = places.get(at);
  tick(performance.now());
  if (!place) {
    // On screen until the observer, which reports right after it starts watching, says otherwise.
    place = { ticks: new Set(), shown: true };
    places.set(at, place);
    screen()?.observe(at);
  }
  place.ticks.add(tick);
  start();
  const mine = place;
  return () => {
    mine.ticks.delete(tick);
    if (!mine.ticks.size) {
      places.delete(at);
      watcher?.seen?.unobserve(at);
    }
    if (places.size) return;
    document.removeEventListener("visibilitychange", visibility);
    clearTimeout(timer);
    timer = undefined;
  };
}
