import { useSyncExternalStore } from "react";

export interface DesktopAppearance {
  sidebar: string;
  transparency: number;
  styles: readonly string[];
}

// The app's updates have the same messages in every app: an app that installs its own updates sets `kaesoShell.updates` to
// `{ automatic, version }` (an app that can't, such as one a package manager updates, leaves it out), tells the page about a
// new choice with a `kaeso:shell` event `{ type: "updates", automatic, version }`, and takes `{ type: "updates", automatic }`
// from the instance's own page to set it and `{ type: "check-for-updates" }` to look for an update now.
export interface DesktopUpdates {
  automatic: boolean;
  version: string;
}

interface DesktopShell {
  platform: "macos" | "windows" | "linux";
  post: (message: Record<string, unknown>) => void;
  appearance?: DesktopAppearance;
  updates?: DesktopUpdates;
}

const EVENT = "kaeso:shell";

declare global {
  interface Window {
    kaesoShell?: DesktopShell;
  }
}

export function desktopShell(): DesktopShell | undefined {
  const shell = window.kaesoShell;
  return shell && typeof shell.post === "function" ? shell : undefined;
}

export function switchInstance() {
  desktopShell()?.post({ type: "switch-instance" });
}

export function browserSignIn(options: { recent?: boolean } = {}) {
  desktopShell()?.post({ type: "browser-sign-in", ...(options.recent ? { recent: true } : {}) });
}

// Where the system can put a saved password into a field, the app marks `<html>` on the instance's own pages and waits for a
// person's press on what has `data-shell-password-key`. No message asks for it, so no script can open the passwords by itself.
export function savedPasswords(): boolean {
  return document.documentElement.hasAttribute("data-shell-passwords");
}

export interface SignInCode {
  code: string;
  verifier: string;
}

export function onSignInCode(handle: (handed: SignInCode) => void): () => void {
  const listener = (event: Event) => {
    const detail: unknown = event instanceof CustomEvent ? event.detail : null;
    if (!detail || typeof detail !== "object") return;
    const { type, code, verifier } = detail as Record<string, unknown>;
    if (type === "sign-in-code" && typeof code === "string" && code && typeof verifier === "string" && verifier) handle({ code, verifier });
  };
  window.addEventListener(EVENT, listener);
  return () => window.removeEventListener(EVENT, listener);
}

export function chooseSidebar(sidebar: string) {
  desktopShell()?.post({ type: "appearance", sidebar });
}

export function chooseTransparency(transparency: number) {
  desktopShell()?.post({ type: "appearance", transparency });
}

function subscribe(change: () => void) {
  window.addEventListener(EVENT, change);
  return () => window.removeEventListener(EVENT, change);
}

export function useDesktopAppearance(): DesktopAppearance | undefined {
  return useSyncExternalStore(subscribe, () => desktopShell()?.appearance);
}

export function chooseAutomaticUpdates(automatic: boolean) {
  desktopShell()?.post({ type: "updates", automatic });
}

export function checkForUpdates() {
  desktopShell()?.post({ type: "check-for-updates" });
}

export function useDesktopUpdates(): DesktopUpdates | undefined {
  return useSyncExternalStore(subscribe, () => desktopShell()?.updates);
}
