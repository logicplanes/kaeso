import { expect, test } from "@playwright/test";
import { slowMachine } from "./support";

test.use({ reducedMotion: "no-preference" });

test("a list checkbox pressed before its code has loaded selects the row, and the checkbox that arrives keeps it", async ({ page }) => {
  await slowMachine(page);
  let release!: () => void;
  const arrived = new Promise<void>((resolve) => (release = resolve));
  let held = 0;
  await page.route(/\/checkbox-box\.[\w-]+\.js$/, async (route) => {
    held++;
    await arrived;
    await route.continue();
  });
  await page.goto("/components/list/examples");
  const list = page.getByRole("grid", { name: "Keys" });
  const cell = list
    .getByRole("gridcell")
    .filter({ has: page.getByRole("checkbox", { name: /^Select / }) })
    .first();
  const box = cell.getByRole("checkbox");
  await box.scrollIntoViewIfNeeded();
  await expect(page.locator("astro-island[ssr]", { has: box })).toHaveCount(0);
  await expect.poll(() => held, { message: "the checkbox's code is still on its way" }).toBeGreaterThan(0);
  await expect(box).not.toHaveAttribute("data-unchecked");

  await box.click();
  await expect(box).toHaveAttribute("aria-checked", "true");
  await expect(cell).toHaveAttribute("aria-selected", "true");

  release();
  await page.mouse.move(0, 0);
  await expect(box).toHaveAttribute("data-checked");
  await expect(box).toHaveAttribute("aria-checked", "true");
  await expect(cell).toHaveAttribute("aria-selected", "true");

  await box.click();
  await expect(box).toHaveAttribute("aria-checked", "false");
  await expect(cell).toHaveAttribute("aria-selected", "false");
});
