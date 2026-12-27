import { expect, test, type Page } from "@playwright/test";
import { fileURLToPath } from "node:url";
import { readIcons } from "../scripts/icon-list.mjs";
import { open } from "./support";

// Read from the sources: where these tests run, there is only the finished site, not what its build generated on the way.
const names = readIcons(fileURLToPath(new URL("..", import.meta.url))).icons.map((icon: { name: string }) => icon.name);
const icon = (page: Page, name: string) => page.locator(`[role=radio]#${name}`);
const all = (page: Page) => page.locator("main section [role=radio]");
const details = (page: Page) => page.getByRole("complementary", { name: "The chosen icon" });
const field = (page: Page) => page.locator("main input[type=search]");
const clipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText());

test("every icon stands on the page, drawn before any code has run", async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  await page.goto("/icons");
  await expect(all(page)).toHaveCount(names.length);
  for (const name of names) await expect(icon(page, name).locator("svg")).toHaveCount(1);
  await context.close();
});

test("an icon is found by its name, by what it means in any language and by what others call it", async ({ page }) => {
  await open(page, "/icons");
  // The key, chosen at first, is itself among the finds of the last four: the nearest one takes its place.
  const finds = {
    trash: "delete",
    löschen: "delete",
    bin: "delete",
    archive: "delete",
    删除: "delete",
    suchen: "search",
    api: "api",
    sidebar: "sidebar",
    key: "key",
  };
  for (const [words, name] of Object.entries(finds)) {
    await field(page).fill(words);
    await expect(all(page).first(), words).toHaveAttribute("id", name);
    await expect(details(page).getByRole("heading", { name, exact: true })).toBeVisible();
  }
  await field(page).fill("nothing like that");
  await expect(all(page)).toHaveCount(0);
  await expect(page.getByText("No icon stands for that").last()).toBeVisible();
});

test("the arrows lead from the search through the icons, and the address names the chosen one", async ({ page }) => {
  await open(page, "/icons");
  await field(page).fill("move");
  await field(page).press("ArrowDown");
  await expect(icon(page, "moveUp")).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(icon(page, "moveDown")).toBeFocused();
  await expect(icon(page, "moveDown")).toHaveAttribute("aria-checked", "true");
  await expect(page).toHaveURL(/\/icons#moveDown$/);
  await field(page).fill("");
  await icon(page, "overview").click();
  await page.keyboard.press("ArrowDown");
  const [above, below] = [(await icon(page, "overview").boundingBox())!, (await page.locator("[role=radio]:focus").boundingBox())!];
  expect(below.x).toBe(above.x);
  expect(below.y).toBeGreaterThan(above.y);
});

test("an address with an icon's name opens with it, and one without leaves the first choice", async ({ page }) => {
  await open(page, "/icons#keyboard");
  await expect(details(page).getByRole("heading", { name: "keyboard" })).toBeVisible();
  await expect(icon(page, "keyboard")).toBeInViewport();
  await open(page, "/de/icons#nothing");
  await expect(icon(page, "key")).toHaveAttribute("aria-checked", "true");
});

test("the name, the code and the drawing can be taken, drawn or filled", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await open(page, "/icons#delete");
  const take = (what: string) => details(page).getByRole("button", { name: `Copy: ${what}` });
  await take("Name").click();
  await expect(details(page).getByRole("button", { name: "Copied" })).toBeVisible();
  expect(await clipboard(page)).toBe("icons.delete");
  await page.getByRole("radio", { name: "Filled" }).click();
  await take("JSX").click();
  await expect.poll(() => clipboard(page)).toBe('import { Icon, icons } from "@logicplanes/kaeso-ui";\n\n<Icon icon={icons.delete} filled />');
  await take("SVG").click();
  await expect.poll(() => clipboard(page)).toMatch(/^<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg"/);
  const svg = await clipboard(page);
  expect(svg).not.toMatch(/class=|aria-|var\(/);
  expect(svg).toContain('mask="url(#cut-delete)"');
  expect(svg).toContain('<mask id="cut-delete"');
});

test("a browser that refuses to copy says so, and selects the text", async ({ page }) => {
  await page.addInitScript(() => {
    navigator.clipboard.writeText = () => Promise.reject(new Error("refused"));
    document.execCommand = () => false;
  });
  await open(page, "/icons#delete");
  await details(page).getByRole("button", { name: "Copy: JSX" }).click();
  await expect(details(page).getByText("The browser refused to copy.")).toBeVisible();
  expect(await page.evaluate(() => getSelection()?.toString())).toContain("<Icon icon={icons.delete} />");
  const [code, next] = await Promise.all([details(page).locator("code").nth(1).boundingBox(), details(page).getByText("SVG", { exact: true }).boundingBox()]);
  expect(code!.y + code!.height).toBeLessThanOrEqual(next!.y);
});

test("every icon says how much of the grid it fills, and none leaves it", async ({ page }) => {
  await open(page, "/icons");
  const box = details(page).locator("svg rect[stroke-dasharray]");
  for (const name of ["key", "github", "more", "stop", "guardrail"]) {
    await icon(page, name).click();
    await expect(details(page).getByRole("heading", { name, exact: true })).toBeVisible();
    for (const form of ["Filled", "Outline"]) {
      await page.getByRole("radio", { name: form }).click();
      const [x, y, width, height] = await box.evaluate((el) => ["x", "y", "width", "height"].map((side) => Number(el.getAttribute(side))));
      expect(x!, name).toBeGreaterThanOrEqual(-0.1);
      expect(y!, name).toBeGreaterThanOrEqual(-0.1);
      expect(x! + width!, name).toBeLessThanOrEqual(16.1);
      expect(y! + height!, name).toBeLessThanOrEqual(16.1);
    }
  }
  await expect(details(page).getByText("Line 1.25")).toBeVisible();
  await icon(page, "github").click();
  await expect(details(page).getByText(/^Line /)).toHaveCount(0);
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test("a tap shows the icon in a sheet, and the page keeps its width", async ({ page }) => {
    await open(page, "/de/icons");
    await expect(page.locator("main [role=radio][aria-checked=true]").filter({ hasText: /^[a-z]/ })).toHaveCount(0);
    await icon(page, "structuredOutput").scrollIntoViewIfNeeded();
    await icon(page, "structuredOutput").tap();
    const sheet = page.getByRole("dialog", { name: "structuredOutput" });
    await expect(sheet.getByText("Das Modell antwortet in einer vorgegebenen Form")).toBeVisible();
    await expect(sheet.getByRole("button", { name: "Kopieren: JSX" })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
  });
});

for (const width of [320, 390, 768, 820, 1024, 1280, 1440])
  test(`every icon's name is whole at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await open(page, "/icons");
    // Its text within its own box, on two lines at most, over nothing beside it.
    const cut = await all(page).evaluateAll((icons) =>
      icons
        .filter((icon) => {
          const range = document.createRange();
          range.selectNodeContents(icon.querySelector("span")!);
          const [name, box] = [range.getBoundingClientRect(), icon.getBoundingClientRect()];
          return name.left < box.left || name.right > box.right || name.bottom > box.bottom || name.height > 34;
        })
        .map((icon) => icon.id),
    );
    expect(cut).toEqual([]);
  });
