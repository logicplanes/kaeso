import { useProviderMarkOf } from "../../utils/provider-marks.js";
import { hasBrandMark } from "./brand-mark.js";

/** The agent clients Kaeso connects to. `cursor` is Grok Build, formerly Cursor. */
export type ClientMark = "claude" | "chatgpt" | "cursor" | "github-copilot";

/** Says which clients' logos show here; a client without one, or on a site that shows no company's logo, is named in words. */
export function useHasClientLogo(): (client: ClientMark) => boolean {
  const markOf = useProviderMarkOf();
  return (client) => hasBrandMark("client", client) && markOf(client) !== null;
}
