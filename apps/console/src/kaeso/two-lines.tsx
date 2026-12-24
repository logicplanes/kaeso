import type { ReactNode } from "react";

// Wrapped plainly: `pretty`, which text has otherwise, may take three lines for what fits on two.
/** On a phone, a text that says what something is or why it failed takes a second line before it is cut. */
export const TWO_LINES = "line-clamp-2 min-w-0 text-wrap wrap-anywhere";

export const phoneLines = (phone: boolean, text: string): ReactNode => (phone ? <span className={TWO_LINES}>{text}</span> : text);
