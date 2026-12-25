import { act, waitFor } from "@testing-library/react";
import { onTestFinished, vi } from "vitest";
import { matchesOn, type Screen } from "../../../../packages/ui/test/screen";

/** A screen of this size and pointer, for the one test that asks; what it returns turns it into another one. */
export function onScreen(first: Screen): (next: Screen) => void {
  let now = first;
  const heard = new Set<() => void>();
  vi.stubGlobal("matchMedia", (media: string) => ({
    get matches() {
      return matchesOn(now, media);
    },
    media,
    addEventListener: (_: string, listener: () => void) => heard.add(listener),
    removeEventListener: (_: string, listener: () => void) => heard.delete(listener),
  }));
  onTestFinished(() => void vi.unstubAllGlobals());
  return (next) =>
    act(() => {
      now = next;
      for (const listener of [...heard]) listener();
    });
}

/** A phone held upright, for the one test that asks. */
export const asPhone = (): void => void onScreen({ width: 390, height: 844, touch: true });

/** The menu once it is built, which it is before anyone asks for it, waiting beside the screen. */
export const builtMenu = (): Promise<HTMLElement> =>
  waitFor(() => document.querySelector<HTMLElement>("[data-nav-sheet][data-waiting]") ?? Promise.reject(new Error("the menu isn't built yet")), {
    timeout: 6000,
  });
