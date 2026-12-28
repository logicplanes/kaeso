import type { Locator, Page } from "@playwright/test";
import { stands } from "../../../packages/ui/test/stands";
import { expect, test, signInToProject, submitSteps } from "./support";

test.describe.configure({ mode: "serial" });

interface Image {
  src: string;
  width: number;
  height: number;
  decode(): Promise<void>;
}
interface Canvas {
  width: number;
  height: number;
  getContext(kind: "2d"): {
    drawImage(image: Image, x: number, y: number): void;
    getImageData(x: number, y: number, width: number, height: number): { data: Uint8ClampedArray };
  };
}
interface Drawing {
  document: { createElement(name: "img"): Image; createElement(name: "canvas"): Canvas };
  innerWidth: number;
}

const row = (page: Page, name: string) =>
  page
    .getByRole("grid", { name: "Keys", exact: true })
    .getByRole("gridcell")
    .filter({ has: page.getByText(name, { exact: true }) });

let secret = "";
let preview = "";

async function openKeys(page: Page) {
  await signInToProject(page);
  await page.getByRole("navigation", { name: "Console" }).getByRole("link", { name: "API keys" }).click();
  await expect(page).toHaveTitle(/^API keys · /);
}

test("a new key is shown once, and closing without copying asks first", async ({ page }) => {
  await openKeys(page);
  await expect(page.getByText("No keys yet")).toBeVisible();
  await page.getByRole("button", { name: "Create key" }).first().click();
  const dialog = page.getByRole("dialog", { name: "Create key" });
  await dialog.getByLabel("Name").fill("checkout-web");
  await submitSteps(dialog, "Create key");

  const reveal = page.getByRole("dialog", { name: "Key created" });
  const field = reveal.getByRole("textbox", { name: "Key for checkout-web" });
  await expect(field).toHaveText(/^sk-kso-/);
  secret = (await field.textContent()) ?? "";
  await expect(reveal.getByText(`${new URL(page.url()).origin}/v1`, { exact: false }).first()).toBeVisible();
  await expect(reveal.getByText("/v1/v1")).toHaveCount(0);

  await reveal.getByRole("button", { name: "Done" }).click();
  const ask = page.getByRole("alertdialog", { name: "Did you copy the key?" });
  await expect(ask).toBeVisible();
  await ask.getByRole("button", { name: "Close without copying" }).click();
  await expect(row(page, "checkout-web")).toBeVisible();
  await expect(row(page, "checkout-web").getByText("Expires in 90 days")).toBeVisible();
});

test("the next key starts on an empty form, and the last key's secret is no longer on the page", async ({ page }) => {
  expect(secret).toMatch(/^sk-kso-/);
  await openKeys(page);
  const create = page.getByRole("button", { name: "Create key" }).first();
  const dialog = page.getByRole("dialog", { name: "Create key" });
  await create.click();
  await expect(dialog.getByLabel("Name")).toHaveValue("");
  expect(await page.content()).not.toContain(secret);

  await dialog.getByLabel("Name").fill("deploy-preview");
  await submitSteps(dialog, "Create key");
  const reveal = page.getByRole("dialog", { name: "Key created" });
  const field = reveal.getByRole("textbox", { name: "Key for deploy-preview" });
  await expect(field).toHaveText(/^sk-kso-/);
  const next = (await field.textContent()) ?? "";
  preview = next;
  expect(next).not.toBe(secret);
  await reveal.getByRole("button", { name: "Done" }).click();
  await page.getByRole("alertdialog", { name: "Did you copy the key?" }).getByRole("button", { name: "Close without copying" }).click();
  await expect(reveal).toBeHidden();
  await expect(row(page, "deploy-preview")).toBeVisible();
  // What still fades out for a moment is a copy of the dialog that nobody can reach; the key goes with it.
  await expect.poll(() => page.content()).not.toContain(next);

  await create.click();
  await expect(dialog.getByLabel("Name")).toHaveValue("");
  await expect(reveal).toHaveCount(0);
  expect(await page.content()).not.toContain(next);
  await dialog.getByLabel("Name").fill("half-way");
  await page.keyboard.press("Escape");
  await page.getByRole("alertdialog", { name: "Close without saving?" }).getByRole("button", { name: "Close without saving" }).click();
  await expect(dialog).toBeHidden();

  await create.click();
  await expect(dialog.getByLabel("Name")).toHaveValue("");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
});

test("the key authenticates with the gateway", async ({ request }) => {
  expect(secret).toMatch(/^sk-kso-/);
  const res = await request.get("/v1/models", { headers: { authorization: `Bearer ${secret}` } });
  expect(res.status()).toBe(200);
  const bad = await request.get("/v1/models", { headers: { authorization: "Bearer sk-kso-not-a-key" } });
  expect(bad.status()).toBe(401);
});

test("rotating a key shows the new key once, and the old key works until the grace period ends", async ({ page, request }) => {
  expect(preview).toMatch(/^sk-kso-/);
  await openKeys(page);
  await row(page, "deploy-preview").click();
  const sheet = page.getByRole("dialog", { name: "deploy-preview" });
  await sheet.getByRole("button", { name: "Key actions" }).click();
  await page.getByRole("menuitem", { name: "Rotate" }).click();
  const dialog = page.getByRole("dialog", { name: "Rotate key" });
  await dialog.getByRole("combobox", { name: "The old key stops" }).click();
  await page.getByRole("option", { name: "After 1 hour" }).click();
  await submitSteps(dialog, "Rotate key");

  const reveal = page.getByRole("dialog", { name: "Key rotated" });
  await expect(reveal.getByText("The old key stops in 1 hour.")).toBeVisible();
  const field = reveal.getByRole("textbox", { name: "Key for deploy-preview" });
  await expect(field).toHaveText(/^sk-kso-/);
  const rotated = (await field.textContent()) ?? "";
  expect(rotated).not.toBe(preview);
  await reveal.getByRole("button", { name: "Copy key" }).click();
  await reveal.getByRole("button", { name: "Done" }).click();
  await expect(reveal).toBeHidden();

  for (const key of [preview, rotated]) expect((await request.get("/v1/models", { headers: { authorization: `Bearer ${key}` } })).status()).toBe(200);
  await expect(sheet.getByText("Replaced by")).toBeVisible();
  await expect(row(page, "deploy-preview").getByText(/^Replaced; stops in/)).toBeVisible();
  await sheet.getByRole("link", { name: /^sk-kso-/ }).click();
  await expect(sheet.getByText("Rotated from")).toBeVisible();
});

test("disabling a key can be undone, and a disabled key is refused", async ({ page, request }) => {
  await openKeys(page);
  await row(page, "checkout-web").click();
  const sheet = page.getByRole("dialog", { name: "checkout-web" });
  await sheet.getByRole("button", { name: "Key actions" }).click();
  await page.getByRole("menuitem", { name: "Disable" }).click();
  await expect(page.getByText("Key disabled")).toBeVisible();
  await expect(row(page, "checkout-web")).toHaveCount(0);
  expect((await request.get("/v1/models", { headers: { authorization: `Bearer ${secret}` } })).status()).toBe(401);

  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText("Key enabled")).toBeVisible();
  await expect(row(page, "checkout-web")).toBeVisible();
  expect((await request.get("/v1/models", { headers: { authorization: `Bearer ${secret}` } })).status()).toBe(200);
});

test("the list shows each key whole at every width, without the start they all share", async ({ page }) => {
  await openKeys(page);
  const key = row(page, "checkout-web").getByText(/^\w+…\w{4}$/);
  for (const width of [1440, 1280, 1100, 1024, 800]) {
    await page.setViewportSize({ width, height: 900 });
    await expect(key).toBeVisible();
    await expect(key).not.toHaveText(/^sk-kso-/);
    const { scrollWidth, clientWidth } = await key.evaluate((el) => {
      const { scrollWidth, clientWidth } = el as unknown as { scrollWidth: number; clientWidth: number };
      return { scrollWidth, clientWidth };
    });
    expect(scrollWidth, `whole at ${width}px`).toBe(clientWidth);
  }
});

test("a key's sheet lies flush in the page's card, its actions keep the edges of its text, and a question over it dims both once", async ({ page }) => {
  await openKeys(page);
  await row(page, "checkout-web").click();
  const sheet = page.getByRole("dialog", { name: "checkout-web" });
  const card = page.locator('[data-app-frame="screen"] main');
  await expect(sheet.getByRole("link", { name: "See requests" })).toBeVisible();
  await stands(sheet);

  const place = async (of: Locator) => {
    const box = (await of.boundingBox()) ?? { x: NaN, y: NaN, width: NaN, height: NaN };
    return { top: box.y, right: box.x + box.width, bottom: box.y + box.height, left: box.x };
  };
  const corner = "border-top-right-radius";
  const foot = "border-bottom-right-radius";
  const [lies, under] = [await place(sheet), await place(card)];
  expect([lies.top - under.top, lies.right - under.right, lies.bottom - under.bottom].map(Math.round)).toEqual([0, 0, 0]);
  await expect(card).toHaveCSS(corner, "12px");
  await expect(sheet).toHaveCSS(corner, "12px");
  await expect(sheet).toHaveCSS(foot, "12px");
  await page.evaluate(`document.documentElement.style.setProperty("--k-shell-corner", "18px")`);
  await expect(sheet, "in the app for Mac").toHaveCSS(corner, "18px");
  await expect(sheet, "in the app for Mac").toHaveCSS(foot, "18px");

  const icon = (name: string) => place(sheet.getByRole("button", { name, exact: true }).locator("svg"));
  const [actions, close] = [await icon("Key actions"), await icon("Close")];
  expect(Math.abs(actions.top - close.top), "Key actions on Close's line").toBeLessThanOrEqual(1);
  expect(actions.right, "and before it").toBeLessThan(close.left);
  const requests = await place(sheet.getByRole("link", { name: "See requests" }).locator("svg"));
  expect(Math.abs(requests.left - (await place(sheet.locator("dt").first())).left), "See requests under the labels").toBeLessThanOrEqual(3);

  /** How light a point of the page beside the sheet and one of the sheet are, 0 to 255. */
  const light = async () => {
    const shot = (await page.screenshot()).toString("base64");
    return page.evaluate(
      async ({ shot, points }) => {
        const { document, innerWidth } = globalThis as unknown as Drawing;
        const image = document.createElement("img");
        image.src = `data:image/png;base64,${shot}`;
        await image.decode();
        const canvas = document.createElement("canvas");
        canvas.width = image.width;
        canvas.height = image.height;
        const drawing = canvas.getContext("2d");
        drawing.drawImage(image, 0, 0);
        const scale = image.width / innerWidth;
        // Above the question, which stands in the middle of the window.
        return points.map((x) => drawing.getImageData(x * scale, 250 * scale, 1, 1).data[1] ?? Number.NaN);
      },
      { shot, points: [4, lies.left + 6] },
    );
  };
  const before = await light();
  await sheet.getByRole("button", { name: "Key actions" }).click();
  await page.getByRole("menuitem", { name: "Archive" }).click();
  const question = page.getByRole("alertdialog", { name: "Archive key?" });
  await stands(question);
  const kept = async () => (await light()).map((now, i) => now / (before[i] ?? 0));
  const [ground = 0, plate = 0] = await kept();
  expect(ground, "the page is dimmed").toBeLessThan(0.95);
  expect(Math.abs(plate - ground), `the sheet keeps ${plate} of its light, the page ${ground}`).toBeLessThan(0.02);
  await question.getByRole("button", { name: "Cancel" }).click();
});

test("archiving says what happens and moves the key out of the list", async ({ page }) => {
  await openKeys(page);
  await row(page, "checkout-web").click();
  const sheet = page.getByRole("dialog", { name: "checkout-web" });
  await sheet.getByRole("button", { name: "Key actions" }).click();
  await page.getByRole("menuitem", { name: "Archive" }).click();
  const confirm = page.getByRole("alertdialog", { name: "Archive key?" });
  await expect(confirm.getByText(/apps that use it stop working at once/)).toBeVisible();
  await confirm.getByRole("button", { name: "Archive key" }).click();
  await expect(page.getByText("Key archived")).toBeVisible();
  await expect(row(page, "checkout-web")).toHaveCount(0);
  await page.getByRole("tablist", { name: "Keys" }).getByRole("tab", { name: "All", exact: true }).click();
  await expect(row(page, "checkout-web")).toBeVisible();
});
