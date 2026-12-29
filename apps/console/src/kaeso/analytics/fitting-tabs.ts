/** Those that fit beside each other in whole words, in their order: the first ones, and the chosen one in any case. */
export function fitting<T>(all: readonly T[], chosen: T | undefined, width: (x: T) => number, room: number): T[] {
  const out = [...all];
  const taken = () => out.reduce((a, x) => a + width(x), 0);
  while (out.length > 1 && taken() > room)
    out.splice(
      out.findLastIndex((x) => x !== chosen),
      1,
    );
  return out;
}
