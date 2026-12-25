import { vi } from "vitest";

/** A window as wide as a phone: `max-width` queries match, every other one doesn't. */
export function phone(): void {
  vi.spyOn(window, "matchMedia").mockImplementation(
    (media: string) =>
      ({ matches: media.includes("max-width"), media, addEventListener: () => {}, removeEventListener: () => {} }) as unknown as MediaQueryList,
  );
}
