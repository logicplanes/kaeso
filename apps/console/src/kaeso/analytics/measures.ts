// The routes read an address with this before any page is there: with an import here, what it brings would load with sign-in.

/** What a tile is as large as. */
export const MEASURES = ["cost", "requests", "tokens", "errors"] as const;
export type Measure = (typeof MEASURES)[number];
