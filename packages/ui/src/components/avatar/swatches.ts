/**
 * The swatches of things people name, such as projects, as CSS colours, in the order they are given out
 * (`--k-swatch-1` to `--k-swatch-10`). Written out rather than read from the tokens, so a page that only paints them
 * doesn't load the token tables.
 */
export const SWATCHES: readonly string[] = /* @__PURE__ */ Array.from({ length: 10 }, (_, i) => `var(--k-swatch-${i + 1})`);
