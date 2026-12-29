/** It takes about ten seconds. One that runs longer stood still somewhere, because the computer had too much else to do. */
export const MAX_SECONDS = 11;

/**
 * When a moment of the recording comes in what the README shows: from each entry of `paces` on, the page runs that many
 * times slower than it is shown, and `Infinity` leaves out what happens.
 */
export function shownAt(time, paces) {
  return paces.reduce((sum, { at, slowness }, i) => sum + Math.max(0, Math.min(time, paces[i + 1]?.at ?? time) - at) / slowness, 0);
}

/** The frame that each picture of the film shows: the last that had come shortly before the next picture's turn. */
export function pictures(frames, seconds, pictureMs) {
  if (!frames.length) throw new Error("demo: the screencast sent no frames");
  let shown = 0;
  return Array.from({ length: Math.round((seconds * 1000) / pictureMs) }, (_, i) => {
    while (shown + 1 < frames.length && frames[shown + 1].time * 1000 <= (i + 0.9) * pictureMs) shown++;
    return frames[shown].file;
  });
}

const BEND = 0.05;

/**
 * Where the pointer is in each picture on its way: slow at both ends, and on a slightly bent path as a hand goes. A longer
 * way takes longer, though a short one not as much shorter, and from one picture to the next the eye can follow.
 */
export function way(from, to, pictureMs) {
  const [dx, dy] = [to.x - from.x, to.y - from.y];
  const distance = Math.hypot(dx, dy);
  const steps = Math.ceil(Math.max(130 + 0.4 * distance, 0.55 * distance) / pictureMs);
  return Array.from({ length: steps }, (_, i) => {
    const part = (1 - Math.cos((Math.PI * (i + 1)) / steps)) / 2;
    const aside = Math.sin(Math.PI * part) * BEND * Math.sign(dx || 1);
    return { x: from.x + dx * part + dy * aside, y: from.y + dy * part - dx * aside };
  });
}
