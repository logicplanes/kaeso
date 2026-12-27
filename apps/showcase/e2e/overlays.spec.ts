import { expect, test } from "@playwright/test";
import { stands } from "../../../packages/ui/test/stands";
import { open } from "./support";

test.describe("overlays on a 320px screen", () => {
  test.use({ viewport: { width: 320, height: 568 }, hasTouch: true });

  test("a dialog's footer buttons share one row inside the dialog", async ({ page }) => {
    await open(page, "/components/dialog/examples");
    await page.locator("#ex-form").getByRole("button", { name: "Create project" }).first().click();
    const dialog = page.getByRole("dialog", { name: "Create project" });
    await stands(dialog);
    const box = (await dialog.boundingBox())!;
    const cancel = (await dialog.getByRole("button", { name: "Cancel" }).boundingBox())!;
    const create = (await dialog.getByRole("button", { name: "Create project" }).boundingBox())!;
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

test.describe("a tooltip for a finger", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

  test("opens on what does nothing else, closes with the next press, and leaves a control that is on alone", async ({ page }) => {
    await open(page, "/components/tooltip/examples");
    const live = page.locator("#ex-live");
    const off = live.getByRole("button", { name: "Rotate key" });
    const tip = page.locator("[data-base-ui-portal]").getByRole("tooltip");
    await off.tap({ force: true });
    await expect(tip).toHaveText("Only an administrator can rotate this key.");
    await off.tap({ force: true });
    await expect(tip).toHaveCount(0);
    await live.getByText("Hard", { exact: true }).first().tap();
    await expect(tip).toHaveText("Refuses requests once it is used up.");
    await tip.tap();
    await expect(tip).toHaveCount(0);
    await live.getByRole("button", { name: "Download CSV" }).tap();
    await expect(tip).toHaveCount(0);
  });
});

test("a popover stays beside its button in a small window with a mouse, and inside it", async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 700 });
  await open(page, "/components/popover/examples");
  const button = page.locator("#ex-form").getByRole("button", { name: "Rename" });
  await button.click();
  const popover = page.getByRole("dialog", { name: "Rename key" });
  await stands(popover);
  const [at, box] = [(await button.boundingBox())!, (await popover.boundingBox())!];
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(480);
  expect(box.width).toBeLessThan(480);
  expect(Math.min(Math.abs(box.y - (at.y + at.height)), Math.abs(at.y - (box.y + box.height)))).toBeLessThanOrEqual(12);
});

test("a tooltip is a pill of one line, and wraps inside a narrow screen", async ({ page }) => {
  await open(page, "/components/tooltip/examples");
  const hover = async () => {
    const button = page.locator("#ex-live").getByRole("button", { name: "Rotate key" });
    await button.hover();
    const tip = page.getByRole("tooltip").filter({ hasText: "Only an administrator" });
    await stands(tip);
    return (await tip.boundingBox())!;
  };
  expect((await hover()).height).toBe(28);
  await page.setViewportSize({ width: 200, height: 600 });
  await page.mouse.move(0, 0);
  const box = await hover();
  expect(box.x).toBeGreaterThanOrEqual(8);
  expect(box.x + box.width).toBeLessThanOrEqual(192);
  expect(box.height).toBeGreaterThan(28);
});

test("a layer dialog's title keeps its line when the second layer opens, behind the way back", async ({ page }) => {
  await open(page, "/components/layer-dialog/examples");
  await page.getByRole("button", { name: "Add model" }).first().click();
  const dialog = page.getByRole("dialog");
  const title = dialog.getByRole("heading").first();
  await expect(title).toHaveText("Add model");
  await stands(dialog);
  const line = async () => (await title.boundingBox())!.y - (await dialog.boundingBox())!.y;
  const before = await line();
  await dialog.getByRole("button", { name: "Add a custom model" }).click();
  await expect(title).toHaveText("Add a custom model");
  await stands(dialog);
  const after = (await title.boundingBox())!;
  const back = (await dialog.getByRole("button", { name: "Back" }).boundingBox())!;
  expect(after.x).toBeGreaterThanOrEqual(back.x + back.width);
  expect(await line()).toBeCloseTo(before, 1);
  await dialog.getByRole("button", { name: "Back" }).click();
  await expect(title).toHaveText("Add model");
  await stands(dialog);
  expect(await line()).toBeCloseTo(before, 1);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
});

test("Enter pressed too early shows the reason beside the buttons, and nothing in the dialog moves", async ({ page }) => {
  await open(page, "/components/dialog/examples");
  await page.locator("#ex-form").getByRole("button", { name: "Create project" }).first().click();
  const dialog = page.getByRole("dialog", { name: "Create project" });
  await stands(dialog);
  const places = () => dialog.locator("button, input").evaluateAll((all) => all.map((el) => JSON.stringify(el.getBoundingClientRect())));
  const before = await places();
  await page.keyboard.press("Enter");
  await expect(dialog.getByRole("alert")).toHaveText("Give the project a name");
  expect(await places()).toEqual(before);
  await expect(dialog.getByRole("textbox", { name: "Name" })).toBeFocused();
});

for (const width of [700, 600]) {
  test(`a dialog wider than a window of ${width}px gives way whole: nothing of it is cut at its edges`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    await open(page, "/components/dialog/examples");
    await page.locator("#ex-wide").getByRole("button", { name: "Create prompt" }).first().click();
    const dialog = page.getByRole("dialog", { name: "Create prompt" });
    await stands(dialog);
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

  test("a dialog's two answers stay at its foot, and what else can be done stands over them on a row of its own", async ({ page }) => {
    await open(page, "/components/dialog");
    const foot = page.locator("[data-dialog-footer]").filter({ hasText: "Remove limit" }).first();
    const at = async (name: string) => (await foot.getByRole("button", { name }).boundingBox())!;
    const [remove, cancel, save] = [await at("Remove limit"), await at("Cancel"), await at("Save limit")];
    expect(cancel.y).toBe(save.y);
    expect(remove.y + remove.height).toBeLessThan(cancel.y);
    expect(remove.width).toBeCloseTo(save.x + save.width - cancel.x, 0);
  });

  test("a dialog that ends in a text link doesn't scroll by the target nobody sees, nor say that there is more", async ({ page }) => {
    await open(page, "/components/dialog/examples");
    await page.locator("#ex-form").getByRole("button", { name: "Create project" }).first().tap();
    const dialog = page.getByRole("dialog", { name: "Create project" });
    await stands(dialog);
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
