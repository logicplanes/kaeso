// The marks in this file are other owners' trademarks, which Kaeso's MIT License doesn't cover; see NOTICE.md and brand-assets.json.
import { OPENAI_MARK } from "./provider-marks.js";

/** The agent clients Kaeso connects to. `cursor` is Grok Build, formerly Cursor. */
export type ClientMark = "claude" | "chatgpt" | "cursor" | "github-copilot";

/**
 * The client marks Kaeso may show, on a 24px grid. A client without one here shows its name instead, until its owner's rights
 * are cleared (`brand-assets.json`).
 */
export const CLIENT_MARKS: Readonly<Partial<Record<ClientMark, string>>> = {
  chatgpt: OPENAI_MARK,
};

/** Each mark's colour as its maker draws it: ChatGPT's Blossom in black and white, for which the text colour stands in. */
export const CLIENT_MARK_COLORS: Readonly<Partial<Record<ClientMark, string>>> = {
  chatgpt: "text-fg",
};
