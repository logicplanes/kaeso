import { expect, test, type Locator } from "@playwright/test";
import { open } from "./support";

const box = (el: Locator) =>
  el.evaluate((e) => {
    const { left, top, width, height } = e.getBoundingClientRect();
    return { left, top, width, height };
  });

test("a list that is always open begins at the chosen provider and leaves the page where it is", async ({ page }) => {
  await open(page, "/components/provider-picker");
  const scrolled = await page.evaluate(
    () => [...document.querySelectorAll("main, main *")].filter((e) => e.contains(document.querySelector("h1")) && e.scrollTop > 0).length,
  );
  expect(scrolled).toBe(0);
  await expect(page.getByRole("heading", { level: 1 })).toBeInViewport();
});

test("arrow keys go from the search to the tiles and by rows between them, and Enter goes on with the first one found", async ({ page }) => {
  await open(page, "/components/provider-picker");
  const search = page.getByRole("searchbox", { name: "Search providers" }).first();
  await search.click();
  await page.keyboard.press("ArrowDown");
  const tiles = page.getByRole("radiogroup", { name: "Provider" }).first();
  await expect(tiles.getByRole("radio", { name: "Anthropic 1 key" })).toBeFocused();
  await page.keyboard.press("ArrowDown");
  const under = tiles.getByRole("radio", { name: "Amazon Bedrock" });
  await expect(under).toBeFocused();
  await expect(under).toBeChecked();
  await page.keyboard.press("ArrowRight");
  const azure = tiles.getByRole("radio", { name: "Azure" });
  await expect(azure).toBeFocused();
  await page.keyboard.press("ArrowDown");
  const below = tiles.getByRole("radio").and(page.locator(":focus"));
  await expect(below).not.toHaveAccessibleName("Azure");
  expect((await box(below)).left).toBe((await box(azure)).left);

  const { top } = await box(search);
  await search.click();
  await page.keyboard.type("grok");
  await expect(tiles.getByRole("radio")).toHaveCount(1);
  expect((await box(search)).top).toBe(top);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Paste your SpaceX API key" })).toBeVisible();
});

test("a filter ends with a cross that brings all of them back, beside a name it doesn't touch", async ({ page }) => {
  await open(page, "/components/provider-picker");
  const cross = page.getByRole("button", { name: "Clear provider" }).first();
  const name = page.getByRole("button", { name: "Anthropic", description: "Provider" }).first().getByText("Anthropic", { exact: true });
  const [mark, text] = [await box(cross.locator("svg")), await box(name)];
  expect(mark.left - (text.left + text.width)).toBeGreaterThanOrEqual(6);
  await cross.click();
  await expect(page.getByRole("button", { name: "All providers", description: "Provider" }).first()).toBeFocused();
});
