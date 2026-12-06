/**
 * The swatches of things people name, such as projects, as CSS colours, in the order they are given out
 * (`--k-swatch-1` to `--k-swatch-10`). Written out rather than read from the tokens, so a page that only paints them
 * doesn't load the token tables.
 */
export const SWATCHES: readonly string[] = /* @__PURE__ */ Array.from({ length: 10 }, (_, i) => `var(--k-swatch-${i + 1})`);

/**
 * The colour of the letter on a swatch's tile (`--k-swatch-<n>-ink`): white or black, whichever keeps 4.5:1 on it.
 * Undefined for a colour that isn't one of `SWATCHES`.
 */
export function swatchInk(color: string): string | undefined {
  const n = /^var\(--k-swatch-(\d+)\)$/.exec(color)?.[1];
  return n ? `var(--k-swatch-${n}-ink)` : undefined;
}
