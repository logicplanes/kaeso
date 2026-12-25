import { waitFor } from "@testing-library/react";
import { onTestFinished, vi } from "vitest";

/** A window as narrow as a phone, for the one test that asks. */
export function asPhone(): void {
  vi.stubGlobal("matchMedia", (media: string) => ({ matches: media.includes("max-width"), media, addEventListener() {}, removeEventListener() {} }));
  onTestFinished(() => void vi.unstubAllGlobals());
}

/** The menu once it is built, which it is before anyone asks for it, waiting beside the screen. */
export const builtMenu = (): Promise<HTMLElement> =>
  waitFor(() => document.querySelector<HTMLElement>("[data-nav-sheet][data-waiting]") ?? Promise.reject(new Error("the menu isn't built yet")), {
    timeout: 6000,
  });
