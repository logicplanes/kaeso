import { expect, test } from "@playwright/test";
import { open } from "./support";

test("the arrow keys go through built-in and custom roles as one list, past the one that can't be given", async ({ page }) => {
  await open(page, "/components/role-picker");
  const roles = page.getByRole("radiogroup", { name: "Role in the organization" });
  await roles.getByRole("radio", { name: "Developer" }).focus();
  for (const next of ["Member", "Finance", "Admin"]) {
    await page.keyboard.press("ArrowDown");
    await expect(roles.getByRole("radio", { name: next })).toBeFocused();
    await expect(roles.getByRole("radio", { name: next })).toBeChecked();
  }
});

test("an opened field shows four roles and more with their sentences, and says under itself what the chosen one may do", async ({ page }) => {
  await open(page, "/components/role-picker");
  const field = page.getByRole("combobox", { name: "Role in the organization" });
  await field.click();
  const list = await page.getByRole("listbox").boundingBox();
  const options = await page.getByRole("option").evaluateAll((all) => all.map((o) => o.getBoundingClientRect().bottom));
  expect(options.filter((bottom) => bottom <= (list?.y ?? 0) + (list?.height ?? 0)).length).toBeGreaterThanOrEqual(4);
  await page.getByRole("option", { name: /^Billing/ }).click();
  await expect(field).toHaveAccessibleDescription("Manages billing and sees usage and costs across all projects.");
});
