import { expect, test, type Locator } from "@playwright/test";
import { open } from "./support";

const fill = (el: Locator) => el.evaluate((node) => getComputedStyle(node).backgroundColor);
const box = (el: Locator) => el.evaluate((node) => node.getBoundingClientRect().toJSON() as { width: number; left: number; right: number });
const settled = (el: Locator) => el.evaluate((node) => Promise.all(node.getAnimations({ subtree: true }).map((a) => a.finished.catch(() => undefined))));

test("a filter keeps its width when it is turned on", async ({ page }) => {
  await open(page, "/components/button/states");
  for (const look of ["selector", "ghost", "quiet"]) {
    const off = await box(page.locator(`[data-cell="toggle-${look}-off-rest"] button`).first());
    const on = await box(page.locator(`[data-cell="toggle-${look}-on-rest"] button`).first());
    expect(on.width, look).toBe(off.width);
  }
});

test("a filter reached by keyboard has one ring", async ({ page }) => {
  await open(page, "/components/button/states");
  const filter = page.locator('[data-cell="toggle-selector-off-focus"] button').first();
  expect(await filter.evaluate((node) => getComputedStyle(node).outlineStyle)).toBe("none");
  expect(await filter.evaluate((node) => getComputedStyle(node).boxShadow)).toContain("1.5px");
});

test("a quiet button answers the pointer on every ground", async ({ page }) => {
  await open(page, "/components/button/states");
  const buttons = page.locator('[data-matrix="Quiet buttons on every ground"]').first().locator("button:not([data-force])");
  expect(await buttons.count()).toBe(4);
  for (const button of await buttons.all()) {
    expect(await fill(button)).toBe("rgba(0, 0, 0, 0)");
    await button.hover();
    await settled(button);
    expect(await fill(button), "seen through, so it is a step from any ground").toMatch(/^rgba\(.+, 0\.0\d+\)$/);
  }
});

test("at a line's end the word and the drawing of quiet buttons end on one edge", async ({ page }) => {
  await open(page, "/components/button/examples");
  const example = page.locator("#ex-line-end");
  const word = await example
    .getByText("End session")
    .first()
    .evaluate((node) => node.getBoundingClientRect().right);
  const icon = await example
    .getByRole("button", { name: "Copy the command" })
    .locator("svg")
    .first()
    .evaluate((node) => node.getBoundingClientRect().right);
  expect(icon).toBeCloseTo(word, 0);
});

test("a full-width button's word doesn't move while it works", async ({ page }) => {
  await open(page, "/components/button/states");
  const words = page.locator('[data-matrix="Full width, at rest and busy"]').first().getByText("Sign in", { exact: true });
  await expect(words).toHaveCount(2);
  await expect(page.locator('[data-matrix="Full width, at rest and busy"]').first().locator(".k-spinner").first()).toBeVisible();
  const [rest, busy] = [await box(words.nth(0)), await box(words.nth(1))];
  expect(busy.left).toBeCloseTo(rest.left, 1);
});
