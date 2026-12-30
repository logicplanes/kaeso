import { expect, test } from "@playwright/test";
import { open } from "./support";

test("the values of every list in a sheet start on one edge, however long its labels are", async ({ page }) => {
  await open(page, "/components/key-value");
  const demo = page.locator("main dl").filter({ hasText: /Format|Service account/ });
  const edges = await demo.locator("dd").evaluateAll((all) => all.slice(0, 8).map((dd) => Math.round(dd.getBoundingClientRect().left)));
  expect(edges).toHaveLength(8);
  expect(new Set(edges).size).toBe(1);
});

test("a list begins with its first word and ends with its last, and a short pair is 32px high", async ({ page }) => {
  await open(page, "/components/key-value");
  const list = page.locator("main dl").filter({ hasText: "Last used" }).first();
  const { above, below, pitch } = await list.evaluate((dl) => {
    const outer = dl.parentElement!.getBoundingClientRect();
    const labels = [...dl.querySelectorAll("dt")];
    const line = (el: Element) => {
      const range = document.createRange();
      range.selectNodeContents(el);
      return range.getBoundingClientRect();
    };
    return {
      above: line(labels[0]!).top - outer.top,
      below: outer.bottom - line(labels.at(-1)!).bottom,
      pitch: labels[1]!.getBoundingClientRect().top - labels[0]!.getBoundingClientRect().top,
    };
  });
  expect(above).toBeLessThan(4);
  expect(below).toBeLessThan(4);
  expect(pitch).toBeCloseTo(32, 0);
});

test("a value cut to one line is a stop for the keyboard and says all of itself there", async ({ page }) => {
  await open(page, "/components/key-value");
  const cut = page.locator("main dd .truncate").filter({ hasText: "Mozilla" }).first();
  await expect(cut).toHaveAttribute("tabindex", "0");
  // What a control says comes to whoever walks to it, not for a focus that code puts there.
  await cut.focus();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await expect(cut).toBeFocused();
  await expect(page.locator("[data-base-ui-portal]").getByText(/Safari\/537\.36/)).toBeVisible();
});
