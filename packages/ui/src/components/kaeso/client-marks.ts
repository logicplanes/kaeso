/** The agent clients Kaeso connects to. `cursor` is Grok Build, formerly Cursor. */
export type ClientMark = "claude" | "chatgpt" | "cursor" | "github-copilot";

/**
 * The client marks Kaeso may show, on a 24px grid. A client without one here shows its name instead, until its owner allows
 * its mark (`brand-assets.json`).
 */
export const CLIENT_MARKS: Readonly<Partial<Record<ClientMark, string>>> = {};

/** Each mark's colour as its maker draws it. */
export const CLIENT_MARK_COLORS: Readonly<Partial<Record<ClientMark, string>>> = {};
