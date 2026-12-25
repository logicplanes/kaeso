import { act } from "@testing-library/react";
import { vi } from "vitest";
import { matchesOn, type Screen } from "./screen.js";

/** A screen of this size and pointer; what it returns turns it into another one, as a turned device or a dragged window does. */
export function screenOf(first: Screen): (next: Screen) => void {
  let now = first;
  const heard = new Set<() => void>();
  vi.spyOn(window, "matchMedia").mockImplementation(
    (media: string) =>
      ({
        get matches() {
          return matchesOn(now, media);
        },
        media,
        addEventListener: (_: string, listener: () => void) => heard.add(listener),
        removeEventListener: (_: string, listener: () => void) => heard.delete(listener),
      }) as unknown as MediaQueryList,
  );
  return (next) =>
    act(() => {
      now = next;
      for (const listener of [...heard]) listener();
    });
}

/** A phone held upright. */
export const phone = (): void => void screenOf({ width: 390, height: 844, touch: true });
