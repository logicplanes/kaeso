import { dropEarly } from "~/api/early";
import { forget } from "~/shell/session-memory";
import { readStored, writeStored } from "~/storage";
import { setViewAs } from "./view-as";

export const INVITE_KEY = "kaeso:invite";
export const AGENT_REQUEST_KEY = "kaeso:agent-request";

export const playgroundDraftKey = (project: string): string => `kaeso:playground-draft:${project}`;

export const PLAYGROUND_CONVERSATION = ["playground", "conversation"] as const;

// What stays when a session ends: how this device shows the console, and choices that are kept under the id of whoever made
// them. Everything else is somebody's, also what is added later and not named here.
const STAYS = /^kaeso:(kaeso:|sidebar:|(theme|locale|logs-(columns|density)|release-dismissed|pins|overview)$)/;
const OWNER_KEY = "kaeso:owner";

function clear(area: "localStorage" | "sessionStorage"): void {
  try {
    for (const key of Object.keys(window[area])) if (key.startsWith("kaeso:") && !STAYS.test(key)) window[area].removeItem(key);
  } catch {
    // A browser that keeps no storage for the console has nothing to clear.
  }
}

function forgetInMemory(): void {
  dropEarly();
  forget(PLAYGROUND_CONVERSATION);
  setViewAs(null);
}

/** Clears what the console keeps on this device about whoever used it, but not what a sign-in under way needs. */
export function forgetNotes(): void {
  clear("localStorage");
  // Nobody's now: another tab may still add some before the next person signs in.
  writeStored(OWNER_KEY, "");
  forgetInMemory();
}

export function forgetUserData(): void {
  forgetNotes();
  clear("sessionStorage");
}

let seen: string | undefined;

/** Says who is signed in. The notes of somebody else go before a page can read them, however that person's session ended. */
export function ownNotes(user: string): void {
  // Another tab may have cleared the notes already, and those there now are the new person's; this tab's memory isn't.
  if (seen && seen !== user) forgetInMemory();
  seen = user;
  const owner = readStored(OWNER_KEY);
  if (owner === user) return;
  // Without one they are from before their owner was kept, and stay this once.
  if (owner !== null) clear("localStorage");
  writeStored(OWNER_KEY, user);
}
