import { expect, test } from "@playwright/test";
import { open } from "./support";

test.describe("overlays on a 320px screen", () => {
  test.use({ viewport: { width: 320, height: 568 }, hasTouch: true });

  test("a dialog's footer buttons share one row inside the dialog", async ({ page }) => {
    await open(page, "/components/dialog/examples");
    await page.locator("#ex-form").getByRole("button", { name: "Create key" }).first().click();
    const dialog = page.getByRole("dialog", { name: "Create key" });
    await expect(dialog).toBeVisible();
    const box = (await dialog.boundingBox())!;
    const cancel = (await dialog.getByRole("button", { name: "Cancel" }).boundingBox())!;
    const create = (await dialog.getByRole("button", { name: "Create key" }).boundingBox())!;
    await expect(dialog.getByRole("button", { name: "Create key" }).locator("[data-shortcut]")).toBeHidden();
    expect(cancel.y).toBe(create.y);
    expect(cancel.x).toBeCloseTo(box.x + 20, 0);
    expect(create.x + create.width).toBeCloseTo(box.x + box.width - 20, 0);
  });

  test("a popover floats at the foot of the screen, 8px from its edges", async ({ page }) => {
    await open(page, "/components/popover/examples");
    await page.locator("#ex-form").getByRole("button", { name: "Rename" }).click();
    const popover = async () => await page.getByRole("dialog", { name: "Rename key" }).boundingBox();
    await expect.poll(popover).toMatchObject({ x: 8, width: 304 });
    await expect.poll(async () => ((b) => b && b.y + b.height)(await popover())).toBeCloseTo(560, 0);
  });
});

test("a popover stays beside its button in a small window with a mouse, and inside it", async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 700 });
  await open(page, "/components/popover/examples");
  const button = page.locator("#ex-form").getByRole("button", { name: "Rename" });
  await button.click();
  const popover = page.getByRole("dialog", { name: "Rename key" });
  await expect(popover).toBeVisible();
  const [at, box] = [(await button.boundingBox())!, (await popover.boundingBox())!];
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(480);
  expect(box.width).toBeLessThan(480);
  expect(Math.min(Math.abs(box.y - (at.y + at.height)), Math.abs(at.y - (box.y + box.height)))).toBeLessThanOrEqual(12);
});

test("a single-line tooltip too long for the screen wraps inside it", async ({ page }) => {
  await page.setViewportSize({ width: 160, height: 600 });
  await open(page, "/components/tooltip/examples");
  const tip = page.getByRole("tooltip").filter({ hasText: "Go to request logs" });
  await expect(tip).toBeVisible();
  const box = (await tip.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(8);
  expect(box.x + box.width).toBeLessThanOrEqual(152);
  expect(box.height).toBeGreaterThan(28);
});

test("a layer dialog's title keeps its line when the second layer opens, behind the way back", async ({ page }) => {
  await open(page, "/components/layer-dialog/examples");
  await page.getByRole("button", { name: "Add model" }).first().click();
  const dialog = page.getByRole("dialog");
  const title = dialog.getByRole("heading").first();
  const settled = () => dialog.evaluate((el) => Promise.all(el.getAnimations({ subtree: true }).map((a) => a.finished)));
  await expect(title).toHaveText("Add model");
  await settled();
  const before = (await title.boundingBox())!;
  await dialog.getByRole("button", { name: "Add a custom model" }).click();
  await expect(title).toHaveText("Add a custom model");
  await settled();
  const after = (await title.boundingBox())!;
  const back = (await dialog.getByRole("button", { name: "Back" }).boundingBox())!;
  expect(after.x).toBeGreaterThanOrEqual(back.x + back.width);
  expect(after.y).toBe(before.y);
  await dialog.getByRole("button", { name: "Back" }).click();
  await expect(title).toHaveText("Add model");
  await settled();
  expect((await title.boundingBox())!.y).toBe(before.y);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
});

for (const width of [700, 600]) {
  test(`a dialog wider than a window of ${width}px gives way whole: nothing of it is cut at its edges`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    await open(page, "/components/dialog/examples");
    await page.getByRole("button", { name: "Open large dialog" }).first().click();
    const dialog = page.getByRole("dialog", { name: "720 pixels wide" });
    await expect(dialog).toBeVisible();
    const at = await dialog.evaluate((box) => {
      const plate = box.getBoundingClientRect();
      const inside = [...box.querySelectorAll("[data-dialog-frame], h2, [data-dialog-close]")].map((el) => el.getBoundingClientRect());
      return { width: plate.width, cut: inside.filter((r) => r.left < plate.left - 0.5 || r.right > plate.right + 0.5).length };
    });
    expect(at).toEqual({ width: width - 32, cut: 0 });
  });
}

test.describe("under a finger", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test("a dialog that ends in a text link doesn't scroll by the target nobody sees, nor say that there is more", async ({ page }) => {
    await open(page, "/components/dialog/examples");
    await page.locator("#ex-form").getByRole("button", { name: "Create key" }).first().tap();
    const dialog = page.getByRole("dialog", { name: "Create key" });
    await expect(dialog).toBeVisible();
    const at = await dialog.evaluate(async (box) => {
      const body = box.querySelector<HTMLElement>("[data-dialog-body]")!;
      const link = document.createElement("button");
      link.className = "relative self-start text-body tap-target";
      link.textContent = "Email me a sign-in link instead";
      body.firstElementChild!.append(link);
      body.dispatchEvent(new Event("scroll"));
      for (let i = 0; i < 3; i++) await new Promise((resolve) => requestAnimationFrame(resolve));
      const words = link.getBoundingClientRect();
      const foot = box.querySelector<HTMLElement>("[data-dialog-footer]")!;
      return {
        target: getComputedStyle(link, "::after").height,
        scrolls: body.scrollHeight - body.clientHeight,
        line: foot.classList.contains("hairline-t-strong"),
        room: Math.round(foot.querySelector("button")!.getBoundingClientRect().top - words.bottom),
      };
    });
    expect(at).toEqual({ target: "44px", scrolls: 0, line: false, room: 20 });
  });
});
