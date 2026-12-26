/** The agent clients Kaeso connects to. `cursor` is Grok Build, formerly Cursor. */
export type ClientMark = "claude" | "chatgpt" | "cursor" | "github-copilot";

/** @deprecated A client's mark is its owner's file now, which `ClientButton` loads by need. Empty; goes with the next minor release. */
export const CLIENT_MARKS: Readonly<Partial<Record<ClientMark, string>>> = {};

/** @deprecated Empty, as `CLIENT_MARKS`; goes with it. */
export const CLIENT_MARK_COLORS: Readonly<Partial<Record<ClientMark, string>>> = {};
