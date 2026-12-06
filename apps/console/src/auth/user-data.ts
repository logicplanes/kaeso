import { LAST_PLACE_KEY } from "~/shell/last";
import { RECENT_KEY } from "~/shell/recent";
import { forget } from "~/shell/session-memory";
import { writeStored } from "~/storage";

export const INVITE_KEY = "kaeso:invite";
export const AGENT_REQUEST_KEY = "kaeso:agent-request";
export const APP_SIGN_IN_KEY = "kaeso:app-sign-in";
export const APP_RETURN_KEY = "kaeso:app-return";

const DRAFT_PREFIX = "kaeso:playground-draft:";

export const playgroundDraftKey = (project: string): string => `${DRAFT_PREFIX}${project}`;

export const PLAYGROUND_CONVERSATION = ["playground", "conversation"] as const;

function storedDrafts(): string[] {
  try {
    return Object.keys(window.localStorage).filter((key) => key.startsWith(DRAFT_PREFIX));
  } catch {
    return [];
  }
}

export function forgetUserData(): void {
  for (const key of [RECENT_KEY, LAST_PLACE_KEY, ...storedDrafts()]) writeStored(key, null);
  writeStored(INVITE_KEY, null, "session");
  writeStored(AGENT_REQUEST_KEY, null, "session");
  writeStored(APP_SIGN_IN_KEY, null, "session");
  writeStored(APP_RETURN_KEY, null, "session");
  forget(PLAYGROUND_CONVERSATION);
}
