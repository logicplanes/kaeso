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
  tabs?: DesktopTabs;
}

// An app that lets the console draw a window's tabs sets `kaesoShell.tabs` to `{ saved }`: the window's tabs as the console last
// posted them, or null for a new window. The console posts `{ type: "tabs", … }` on every change (`shell/tabs/bridge.ts`), and
// the app sends `kaeso:shell` events `{ type: "tab", action, … }` and `{ type: "history", action, … }` from its menus and buttons.
export interface DesktopTabs {
  saved: unknown;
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
