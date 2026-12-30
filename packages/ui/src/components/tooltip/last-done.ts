// What a person did last, as far as it says what they want to know about: the control they walk to with a key, or the one they
// point at. A focus that something hands back as it closes is neither, nor is a control left under a pointer that rests.
const WALKS = /^(Tab|Arrow.*|Home|End|Page.*)$/;
// A key moves the focus as it goes down, some lists a frame later. What comes long after it isn't its doing.
const WALK_MS = 1_000;

let walkedAt = -WALK_MS;
// What lay under the pointer when it moved last, from inside out: a control can change its icon while the pointer rests on it.
let pointed: EventTarget[] = [];
let x: number | undefined;
let y: number | undefined;

function points(e: Event) {
  const { clientX, clientY, pointerType } = e as PointerEvent;
  // As the page changes under a pointer that rests, the browser tells of it once more where it was.
  if (pointerType === "touch" || (e.isTrusted && clientX === x && clientY === y)) return;
  x = clientX;
  y = clientY;
  pointed = e.composedPath();
}

function acts(e: Event) {
  walkedAt = WALKS.test((e as KeyboardEvent).key) ? performance.now() : -WALK_MS;
  pointed = [];
}

let heard = false;

/**
 * Hears what people do from now on. The first tooltip that can open asks for it, soon after the page is there; whoever is at a
 * trigger before that is known to tooltip.tsx.
 */
export function hearWhatIsDone(): void {
  if (heard) return;
  heard = true;
  for (const type of ["pointerover", "pointermove", "mouseover", "mousemove"]) addEventListener(type, points, true);
  for (const type of ["pointerdown", "keydown"]) addEventListener(type, acts, true);
}

/** Whether the focus that comes now was moved there with a key. */
export const isWalkedTo = (): boolean => performance.now() - walkedAt < WALK_MS;

/** Whether the pointer was moved onto `el`, or on it, and nothing was pressed since. */
export const isPointedAt = (el: Element | null): boolean => pointed.includes(el as EventTarget);
