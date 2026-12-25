import { AREAS_KEY } from "~/shell/areas";
import { LAST_PLACE_KEY, PROJECT_ROWS_KEY, RECENT_PROJECTS_KEY } from "~/shell/last";
import { RECENT_KEY } from "~/shell/recent";
import { forget } from "~/shell/session-memory";
import { writeStored } from "~/storage";
import { APP_RETURN_KEY, APP_SIGN_IN_KEY } from "./app-sign-in";
import { setViewAs } from "./view-as";

export const INVITE_KEY = "kaeso:invite";
export const AGENT_REQUEST_KEY = "kaeso:agent-request";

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
  for (const key of [RECENT_KEY, LAST_PLACE_KEY, AREAS_KEY, PROJECT_ROWS_KEY, RECENT_PROJECTS_KEY, ...storedDrafts()]) writeStored(key, null);
  writeStored(INVITE_KEY, null, "session");
  writeStored(AGENT_REQUEST_KEY, null, "session");
  writeStored(APP_SIGN_IN_KEY, null, "session");
  writeStored(APP_RETURN_KEY, null, "session");
  forget(PLAYGROUND_CONVERSATION);
  setViewAs(null);
}
