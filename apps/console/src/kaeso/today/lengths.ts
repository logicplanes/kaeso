/** About how wide a line of words is in the ordinary size; a Chinese character takes the room of two others. */
export const lengthOf = (words = "") => words.replace(/[\u3000-\uffef]/g, "xx").length * 7;

const METRIC = 28;
/** The least a ring beside its words is wide. */
const RING = 76;

/**
 * How the small dials' tiles, with `room` pixels between their edges, take their words: whether the rings stand over them, which they
 * do once one beside the longest had too little room, and how large the figures are.
 */
export function smallWords(room: number, words: readonly { figure: string; lines: readonly string[] }[]): { over: boolean; size: number } {
  const figure = Math.max(...words.map((x) => x.figure.replace(/[.,\s]/g, "").length * 17 + (x.figure.match(/[.,\s]/g)?.length ?? 0) * 8));
  const longest = Math.max(figure, ...words.flatMap((x) => x.lines.map(lengthOf)));
  return { over: room - longest - 12 < RING, size: Math.min(METRIC, Math.floor((METRIC * room) / figure)) };
}
