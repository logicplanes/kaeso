import { act } from "@testing-library/react";
import { vi } from "vitest";

export interface Screen {
  width: number;
  height?: number | undefined;
  /** A finger instead of a mouse. */
  touch?: boolean | undefined;
}

/** Answers a media query as a browser does on this screen; what isn't about its size or its pointer doesn't match. */
export function matchesOn({ width, height = 900, touch = false }: Screen, query: string): boolean {
  return query.split(",").some((part) =>
    part.split(" and ").every((condition) => {
      const [, name, value = ""] = /^\(([\w-]+): (.+)\)$/.exec(condition.trim()) ?? [];
      const size = Number.parseFloat(value);
      if (name === "max-width") return width <= size;
      if (name === "min-width") return width >= size;
      if (name === "max-height") return height <= size;
      if (name === "min-height") return height >= size;
      if (name === "pointer") return value === (touch ? "coarse" : "fine");
      return false;
    }),
  );
}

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
