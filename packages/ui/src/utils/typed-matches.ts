/** What a keyboard makes of the same words by itself: a phone's curly quotes and long dash, the wide letters of an input method,
    a space too many or at the end. */
const plain = (text: string) => text.normalize("NFKC").replace(/[‘’]/g, "'").replace(/[“”]/g, '"').replace(/—/g, "--").replace(/\s+/g, " ").trim();

/** Whether somebody typed the text they were asked for. Upper and lower case count; what only their keyboard did differently doesn't. */
export const typedMatches = (typed: string, text: string): boolean => plain(typed) === plain(text);
