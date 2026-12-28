// Characters nobody sees, but a model reads: controls, marks that turn text around, fillers, and the tags and variation selectors
// that can spell out a whole hidden sentence. Kept are only the ones a script or an emoji needs where they stand: a joiner beside a
// letter of a script that joins its letters, one between two emoji, and the selector that makes a sign an emoji.
const JOINING = "Arabic Syriac Devanagari Bengali Gurmukhi Gujarati Oriya Tamil Telugu Kannada Malayalam Sinhala Myanmar Khmer Mongolian"
  .split(" ")
  .map((script) => `\\p{Script=${script}}`)
  .join("");
const LETTER = "[\\p{L}\\p{M}\\p{Nd}]";
const KEPT = [
  "[\\n\\t\\r]",
  `(?<=[${JOINING}])[\\u200c\\u200d](?=${LETTER})`,
  `(?<=${LETTER})[\\u200c\\u200d](?=[${JOINING}])`,
  "(?<=[\\p{Extended_Pictographic}\\ufe0f\\p{Emoji_Modifier}])\\u200d(?=\\p{Extended_Pictographic})",
  "(?<=\\p{Extended_Pictographic})[\\ufe0e\\ufe0f]",
  "(?<=[\\d#*])\\ufe0f(?=\\u20e3)",
].join("|");
// Text that is already written like that, so that nothing visible can pass for a character written out, or take its place.
const ALIKE = "\\[(?=U\\+[\\dA-Fa-f]{2,6}\\])";
const UNSEEN = new RegExp(`(${KEPT})|(${ALIKE})|[\\p{Cc}\\p{Cf}\\p{Zl}\\p{Zp}\\p{Default_Ignorable_Code_Point}\\u2800]`, "gu");

/** The same text with every invisible character written out, such as `[U+202E]`, so that nothing in it can hide. Two different texts stay different. */
export const withUnseen = (text: string): string =>
  text.replace(UNSEEN, (c, kept?: string) => kept ?? `[U+${Number(c.codePointAt(0)).toString(16).toUpperCase().padStart(4, "0")}]`);

const TURNING = /[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufefc\u{10800}-\u{10fff}\u{1e800}-\u{1efff}]/u;

/** A name inside a plain sentence, where no element can stand: right-to-left letters in it keep to themselves instead of turning the words beside it. */
export const isolated = (name: string): string => (TURNING.test(name) ? `\u2068${name}\u2069` : name);

export const hasUnseen = (text: string): boolean => {
  for (const [, kept, alike] of text.matchAll(UNSEEN)) if (kept === undefined && alike === undefined) return true;
  return false;
};

/** The same for everything a value holds, its names too, such as a schema a server wrote. */
export function valueWithUnseen(value: unknown): unknown {
  if (typeof value === "string") return withUnseen(value);
  if (Array.isArray(value)) return value.map(valueWithUnseen);
  if (typeof value !== "object" || value === null) return value;
  return Object.fromEntries(Object.entries(value).map(([name, v]) => [withUnseen(name), valueWithUnseen(v)]));
}

/** Whether a value holds a character nobody sees, in a text or in a name. */
export const valueHasUnseen = (value: unknown): boolean =>
  typeof value === "string"
    ? hasUnseen(value)
    : typeof value === "object" && value !== null && Object.entries(value).some(([name, v]) => hasUnseen(name) || valueHasUnseen(v));
