import { expect, test } from "@playwright/test";
import { stands } from "../../../packages/ui/test/stands";
import { open } from "./support";

test("a step dialog that starts with a list keeps its title's line when a step opens, and Back leads to the list", async ({ page }) => {
  await open(page, "/components/step-dialog/examples");
  await page.locator("#ex-list").getByRole("button", { name: "Add model" }).first().click();
  const dialog = page.getByRole("dialog");
  const title = dialog.getByRole("heading").first();
  await expect(title).toHaveText("Add model");
  await stands(dialog);
  const line = async () => (await title.boundingBox())!.y - (await dialog.boundingBox())!.y;
  const before = await line();
  await dialog.getByRole("button", { name: "Add a custom model" }).click();
  await expect(dialog.getByRole("button", { name: "Back" })).toBeVisible();
  await stands(dialog);
  expect(await line()).toBeCloseTo(before, 1);
  await dialog.getByRole("button", { name: "Back" }).click();
  await expect(dialog.getByRole("button", { name: "Add a custom model" })).toBeFocused();
  await stands(dialog);
  expect(await line()).toBeCloseTo(before, 1);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
});
