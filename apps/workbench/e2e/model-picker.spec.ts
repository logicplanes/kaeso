import { expect, test, type Locator } from "@playwright/test";
import { open } from "./support";

const box = async (el: Locator) => {
  const { x, y, width, height } = (await el.boundingBox())!;
  return { left: Math.round(x), top: Math.round(y), right: Math.round(x + width), height: Math.round(height) };
};

test("the list over a field stays where it is while a search leaves fewer rows, with its switch at the foot", async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 640 });
  await open(page, "/components/model-picker");
  const model = page.getByRole("button", { name: "Model", exact: true }).first();
  await model.evaluate((el) => el.scrollIntoView({ block: "end" }));
  await model.click();
  const popup = page.getByRole("dialog", { name: "Model" });
  await expect(popup).toHaveAttribute("data-side", "top");
  // It holds its height once it has come.
  await expect(popup).toHaveCSS("min-height", /[1-9]/);
  const [before, field] = [await box(popup), await box(model)];
  expect([before.left, before.right]).toEqual([field.left, field.right]);
  await page.keyboard.type("haiku");
  await expect(popup.getByRole("option")).toHaveCount(2);
  expect(await box(popup)).toEqual(before);
  const foot = await box(popup.getByRole("switch", { name: "Show deprecated" }).locator("xpath=../.."));
  expect(before.top + before.height - (foot.top + foot.height)).toBeLessThanOrEqual(2);
});

test("a field of several keeps its height while they are ticked and shows them all once the list is closed", async ({ page }) => {
  await open(page, "/components/model-picker");
  const models = page.getByRole("button", { name: "Models", exact: true }).first();
  await models.click();
  const field = models.locator("xpath=..");
  const before = await box(field);
  for (const name of [/^GPT-6.2 Sol \$|^GPT-6.2 Sol(?! mini)/, /^Claude Sonnet 5.6/, /^GPT-6.1 Terra/])
    await page.getByRole("option", { name }).first().click();
  expect(await box(field)).toEqual(before);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  expect((await box(field)).height).toBeGreaterThan(before.height);
  await expect(models).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  const last = page.getByRole("button", { name: "Remove GPT-6.1 Terra" }).first();
  await expect(last).toBeFocused();
  await expect(last).toHaveCSS("outline-style", "solid");
  await page.keyboard.press("Backspace");
  await expect(last).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Remove Claude Sonnet 5.6" }).first()).toBeFocused();
});
