import { act, screen, waitFor, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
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
      heard.forEach((listener) => listener());
    });
}

/** A phone held upright, for the one test that asks. */
export const asPhone = (): void => void onScreen({ width: 390, height: 844, touch: true });

/** The menu once it is built, which it is before anyone asks for it, waiting beside the screen. */
export const builtMenu = (): Promise<HTMLElement> =>
  waitFor(() => document.querySelector<HTMLElement>("[data-nav-sheet][data-waiting]") ?? Promise.reject(new Error("the menu isn't built yet")), {
    timeout: 6000,
  });

/** The button that opens the menu. The frame keeps a bar of its own for windows that draw one, hidden by its stylesheet. */
export const menuButton = async (): Promise<HTMLElement> => within(await screen.findByRole("main")).findByRole("button", { name: "Open navigation" });

/** Opens the menu and waits until it is open: until then the closed one stands in the page, with what it showed or failed at before. */
export async function openMenu(user: UserEvent): Promise<void> {
  await user.click(await menuButton());
  await waitFor(() => {
    if (!document.querySelector("[data-nav-sheet][data-open]")) throw new Error("the menu isn't open yet");
  });
}
