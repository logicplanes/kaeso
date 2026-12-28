// Characters nobody sees, but a model reads: controls, marks that turn text around, fillers, and the tags and variation selectors
// that can spell out a whole hidden sentence. Kept are only the ones a script or an emoji needs where they stand: a joiner between
// two letters of a script other than Latin, one between two emoji, and the selector that makes a sign an emoji.
const KEPT = [
  "[\\n\\t\\r]",
  "(?<=[\\p{L}\\p{M}])(?<!\\p{Script=Latin})[\\u200c\\u200d](?=[\\p{L}\\p{M}])(?!\\p{Script=Latin})",
  "(?<=[\\p{Extended_Pictographic}\\ufe0f\\u{1f3fb}-\\u{1f3ff}])\\u200d(?=\\p{Extended_Pictographic})",
  "(?<=\\p{Extended_Pictographic})[\\ufe0e\\ufe0f]",
  "(?<=[\\d#*])\\ufe0f(?=\\u20e3)",
].join("|");
const UNSEEN = new RegExp(`(${KEPT})|[\\p{Cc}\\p{Cf}\\p{Zl}\\p{Zp}\\p{Default_Ignorable_Code_Point}\\u2800]`, "gu");

/** The same text with every invisible character written out, such as `[U+202E]`, so that nothing in it can hide. */
export const withUnseen = (text: string): string =>
  text.replace(UNSEEN, (c, kept?: string) => kept ?? `[U+${(c.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, "0")}]`);

export const hasUnseen = (text: string): boolean => withUnseen(text) !== text;

/** The same for everything a value holds, its names too, such as a schema a server wrote. */
export function valueWithUnseen(value: unknown): unknown {
  if (typeof value === "string") return withUnseen(value);
  if (Array.isArray(value)) return value.map(valueWithUnseen);
  if (typeof value !== "object" || value === null) return value;
  return Object.fromEntries(Object.entries(value).map(([name, v]) => [withUnseen(name), valueWithUnseen(v)]));
}
