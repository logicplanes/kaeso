import { browserSignIn, desktopShell } from "~/shell/desktop";
import { readStored, readStoredJson, writeStored } from "~/storage";
import { internalPath } from "./next";
import type { SignInMethods } from "./sign-in-api";

export const APP_SIGN_IN_KEY = "kaeso:app-sign-in";
export const APP_SIGN_IN_PATH = "/sign-in/app";
export const APP_RETURN_KEY = "kaeso:app-return";

export interface AppSignInRequest {
  challenge: string;
  state: string;
  recent: boolean;
  email?: string;
}

const BASE64URL = /^[A-Za-z0-9_-]+$/;
const ADDRESS = /^[^\s@\p{C}]+@[^\s@\p{C}]+$/u;

// RFC 7636 section 4.2: an S256 challenge is 32 bytes in base64url, 43 characters.
export function appSignInRequest(challenge: unknown, state: unknown, recent: unknown = false, email: unknown = null): AppSignInRequest | null {
  if (typeof challenge !== "string" || typeof state !== "string") return null;
  if (challenge.length !== 43 || !BASE64URL.test(challenge)) return null;
  if (state.length < 16 || state.length > 128 || !BASE64URL.test(state)) return null;
  const address = typeof email === "string" && email.length <= 254 && ADDRESS.test(email) ? { email } : {};
  return { challenge, state, recent: recent === true || recent === "1", ...address };
}

export function rememberAppSignIn(request: AppSignInRequest): void {
  writeStored(APP_SIGN_IN_KEY, JSON.stringify(request), "session");
}

export function storedAppSignIn(): AppSignInRequest | null {
  const stored = readStoredJson(APP_SIGN_IN_KEY, "session");
  return stored && typeof stored === "object" && "challenge" in stored && "state" in stored
    ? appSignInRequest(stored.challenge, stored.state, "recent" in stored && stored.recent, "email" in stored ? stored.email : null)
    : null;
}

/** The address typed in the app, for the sign-in page to fill in and never to look up by itself: anybody can write such a link. */
export const appSignInAddress = (next: string | undefined): string => (next === APP_SIGN_IN_PATH && storedAppSignIn()?.email) || "";

export function forgetAppSignIn(): void {
  writeStored(APP_SIGN_IN_KEY, null, "session");
}

export const appCallbackUrl = (code: string, state: string): string => `kaeso://sign-in?code=${encodeURIComponent(code)}&state=${encodeURIComponent(state)}`;

export const signsInThroughBrowser = (methods: SignInMethods | null | undefined): boolean => !!methods?.app_handoff && !!desktopShell();

export function continueInBrowser(next?: string): void {
  writeStored(APP_RETURN_KEY, internalPath(next), "session");
  browserSignIn();
}

export function takeAppReturn(): string {
  const back = internalPath(readStored(APP_RETURN_KEY, "session"));
  writeStored(APP_RETURN_KEY, null, "session");
  return back ?? "/";
}
