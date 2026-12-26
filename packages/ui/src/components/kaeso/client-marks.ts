import { hasBrandMark } from "./brand-mark.js";

/** The agent clients Kaeso connects to. `cursor` is Grok Build, formerly Cursor. */
export type ClientMark = "claude" | "chatgpt" | "cursor" | "github-copilot";

/** Whether Kaeso shows this client's logo; a client without one is named in words. */
export const hasClientLogo = (client: ClientMark) => hasBrandMark("client", client);

/** @deprecated A client's mark is its owner's file now, which `ClientLogo` loads by need. Empty; goes with the next minor release. */
export const CLIENT_MARKS: Readonly<Partial<Record<ClientMark, string>>> = {};

/** @deprecated Empty, as `CLIENT_MARKS`. */
export const CLIENT_MARK_COLORS: Readonly<Partial<Record<ClientMark, string>>> = {};
