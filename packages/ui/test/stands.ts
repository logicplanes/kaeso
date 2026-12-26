// What it needs of Playwright's page and locator; the library itself has no browser tests.
interface Page {
  evaluate(script: string): Promise<unknown>;
}
interface Layer {
  waitFor(options: { state: "visible" }): Promise<void>;
  page(): Page;
}

// A string, so that browser tests which compile without the DOM's types can share it.
// A closed part that stays in the page keeps `data-starting-style`, so that it opens from nothing: hidden, it is at rest.
const AT_REST = `(async () => {
  const frames = () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const moving = () => document.getAnimations().filter((a) => a.playState === "running" && a.effect?.getComputedTiming().endTime !== Infinity);
  await frames();
  while (moving().length || document.querySelector("[data-starting-style]:not([hidden]), [data-arriving], [data-ending-style], [data-resizing]")) {
    await Promise.all(moving().map((a) => a.finished.catch(() => undefined)));
    await frames();
  }
})()`;

/** Waits until nothing on the page moves, opens or closes any more. */
export const atRest = (page: Page): Promise<unknown> => page.evaluate(AT_REST);

/**
 * Waits until a dialog, sheet, menu, popover or tooltip is there and stands. `toBeVisible()` alone is true from its first frame on,
 * in which it is still smaller or beside its place, with reduced motion too: take a box, a size or a picture only after this.
 */
export async function stands(layer: Layer): Promise<void> {
  await layer.waitFor({ state: "visible" });
  await atRest(layer.page());
}
