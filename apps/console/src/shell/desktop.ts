import { useSyncExternalStore } from "react";

export interface DesktopAppearance {
  sidebar: string;
  transparency: number;
  styles: readonly string[];
}

interface DesktopShell {
  platform: "macos" | "windows" | "linux";
  post: (message: Record<string, unknown>) => void;
  appearance?: DesktopAppearance;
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
