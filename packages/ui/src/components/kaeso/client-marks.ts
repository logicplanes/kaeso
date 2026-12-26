import { useProviderMarkOf } from "../../utils/provider-marks.js";
import { hasBrandMark } from "./brand-mark.js";

/** The agent clients Kaeso connects to. `cursor` is Grok Build, formerly Cursor. */
export type ClientMark = "claude" | "chatgpt" | "cursor" | "github-copilot";

/** Says which clients' logos show here; a client without one, or on a site that shows no company's logo, is named in words. */
export function useHasClientLogo(): (client: ClientMark) => boolean {
  const markOf = useProviderMarkOf();
  return (client) => hasBrandMark("client", client) && markOf(client) !== null;
}

/** @deprecated A client's mark is its owner's file now, which `ClientLogo` loads by need. Empty; goes with the next minor release. */
export const CLIENT_MARKS: Readonly<Partial<Record<ClientMark, string>>> = {};

/** @deprecated Empty, as `CLIENT_MARKS`; goes with it. */
export const CLIENT_MARK_COLORS: Readonly<Partial<Record<ClientMark, string>>> = {};
