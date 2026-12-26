import { formatDuration } from "@logicplanes/kaeso-ui/format";

/** How long something took, wherever such times stand under each other or beside one that does: under a minute always with one
    decimal, so that 9.0 s stands under 9.2 s. A limit someone chose, as "slower than 5 s", stays the round number it is. */
export const timeTaken = (ms: number): string => formatDuration(ms, { decimals: 1 });
