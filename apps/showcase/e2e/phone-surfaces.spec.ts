import { expect, test, type Locator, type Page } from "@playwright/test";
import { stands } from "../../../packages/ui/test/stands";
import { open } from "./support";

// Between two pixels: 2.625 is a common phone's, and no whole number of days fits its width.
test.use({ viewport: { width: 393, height: 852 }, hasTouch: true, isMobile: true, deviceScaleFactor: 2.625 });

/** The greys along one line of the screen, in device pixels. */
async function greys(page: Page, line: { x: number; y: number; width: number }) {
  const shot = await page.screenshot({ clip: { ...line, height: 1 } });
  return page.evaluate(async (data) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = image.width;
    canvas.height = image.height;
    const drawing = canvas.getContext("2d")!;
    drawing.drawImage(image, 0, 0);
    const pixels = drawing.getImageData(0, 0, image.width, 1).data;
    return [...new Set(Array.from({ length: image.width }, (_, i) => pixels[i * 4]!))];
  }, shot.toString("base64"));
}

test("a chosen range is one surface: no line between two of its days", async ({ page }) => {
  await open(page, "/components/date-picker/examples");
  await page.getByRole("button", { description: "Period" }).first().tap();
  const dialog = page.getByRole("dialog", { name: "Choose a date range" });
  await stands(dialog);
  const week = await dialog.evaluate((el) => {
    const days = [...el.querySelectorAll(".k-range-middle")].slice(0, 6).map((day) => day.getBoundingClientRect());
    const first = days[0]!;
    const last = days.filter((day) => day.top === first.top).at(-1)!;
    return { x: first.left + 4, y: Math.round(first.top) + 5, width: last.right - 12 - first.left - 4, day: first.width };
  });
  expect(week.width / week.day, "days on the line").toBeGreaterThan(2);
  expect(await greys(page, week)).toHaveLength(1);
});

test("a sheet over the whole screen has no line at its edge", async ({ page }) => {
  await open(page, "/components/sheet/examples");
  await page.getByRole("button", { name: "Open request" }).tap();
  const sheet = page.getByRole("dialog", { name: "POST /v1/messages" });
  await stands(sheet);
  expect(await sheet.boundingBox()).toMatchObject({ x: 0, y: 0, width: 393, height: 852 });
  await expect(sheet).toHaveCSS("box-shadow", "none");
});

test("above a home bar a plate keeps its four corners clear of the display's round ones", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "only Chromium can be told of a home bar");
  const phone = await page.context().newCDPSession(page);
  const foot = async (plate: Locator) => ((box) => 852 - box.y - box.height)((await plate.boundingBox())!);
  await open(page, "/components/popover/examples");
  await page.locator("#ex-form").getByRole("button", { name: "Rename" }).tap();
  const plate = page.getByRole("dialog", { name: "Rename key" });
  await stands(plate);
  expect(await foot(plate), "without a home bar").toBeCloseTo(8, 0);
  await phone.send("Emulation.setSafeAreaInsetsOverride", { insets: { bottom: 34 } });
  await expect.poll(() => foot(plate), "over a home bar").toBeCloseTo(34, 0);
});

test("a tile of the phone's menu draws the dots of an Ü whole", async ({ page }) => {
  await open(page, "/components/phone-nav/examples");
  const name = page.locator(".phone-tile-name").first();
  await name.scrollIntoViewIfNeeded();
  await name.evaluate((el) => (el.textContent = "ÜÖÄ"));
  const box = (await name.boundingBox())!;
  const drawn = () => page.screenshot({ clip: { x: box.x, y: box.y - 6, width: Math.min(box.width, 60), height: box.height + 6 } });
  const cut = await drawn();
  await name.evaluate((el) => (el.style.overflow = "visible"));
  expect(cut.equals(await drawn())).toBe(true);
});
