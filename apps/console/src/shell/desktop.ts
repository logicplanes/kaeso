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

/** An install this app runs on its own computer and updates itself, as it has no updater. Nothing in every other window. */
export interface DesktopInstall {
  automatic: boolean;
}

interface DesktopShell {
  platform: "macos" | "windows" | "linux";
  post: (message: Record<string, unknown>) => void;
  appearance?: DesktopAppearance;
  updates?: DesktopUpdates;
  install?: DesktopInstall;
  // The app takes `{ type: "open-link", url }`. Earlier apps open a page of another site in a window of their own.
  opensLinks?: boolean;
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

/** Whether a page of another site opens in the person's browser, where their passkeys, saved passwords and sign-ins are. */
export const opensInBrowser = (): boolean => desktopShell()?.opensLinks === true;

export function openInBrowser(url: string) {
  desktopShell()?.post({ type: "open-link", url });
}

export function browserSignIn(options: { recent?: boolean } = {}) {
  desktopShell()?.post({ type: "browser-sign-in", ...(options.recent ? { recent: true } : {}) });
}

/** Calls `handle` for each message of that type the app sends; `opened`: its window came back after it was closed. */
export function onShellMessage(type: "opened", handle: () => void): () => void {
  const listener = (event: Event) => {
    const detail: unknown = event instanceof CustomEvent ? event.detail : null;
    if (detail && typeof detail === "object" && "type" in detail && detail.type === type) handle();
  };
  window.addEventListener(EVENT, listener);
  return () => window.removeEventListener(EVENT, listener);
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

export function chooseInstallUpdates(automatic: boolean) {
  desktopShell()?.post({ type: "install", automatic });
}

/** The app then shows how the update goes, and comes back to the console of the new version. */
export function updateInstall() {
  desktopShell()?.post({ type: "update-install" });
}

export function useDesktopInstall(): DesktopInstall | undefined {
  return useSyncExternalStore(subscribe, () => desktopShell()?.install);
}

export function useDesktopUpdates(): DesktopUpdates | undefined {
  return useSyncExternalStore(subscribe, () => desktopShell()?.updates);
}
