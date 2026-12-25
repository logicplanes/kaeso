import { onTestFinished, vi } from "vitest";

/** A window as narrow as a phone, for the one test that asks. */
export function asPhone(): void {
  vi.stubGlobal("matchMedia", (media: string) => ({ matches: media.includes("max-width"), media, addEventListener() {}, removeEventListener() {} }));
  onTestFinished(() => void vi.unstubAllGlobals());
}
