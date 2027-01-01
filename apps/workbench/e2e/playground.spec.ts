import { expect, test } from "@playwright/test";
import { open } from "./support";

test.use({ viewport: { width: 1280, height: 900 } });

test("a click in the composer's button row puts the cursor in the text box", async ({ page }) => {
  await open(page, "/components/composer/examples");
  const composer = page.locator("[data-preview] form").first();
  const box = composer.getByRole("textbox");
  const row = await composer.evaluate((form) => form.lastElementChild!.getBoundingClientRect().toJSON() as DOMRect);
  await page.mouse.click(row.left + row.width / 2, row.top + row.height / 2);
  await expect(box).toBeFocused();
});

test("Send and Stop keep the focus through a whole response", async ({ page }) => {
  await open(page, "/components/composer/examples");
  const composer = page.locator("[data-preview] form").first();
  await composer.getByRole("textbox").fill("Summarize the incident");
  await composer.getByRole("button", { name: "Send" }).focus();
  await page.keyboard.press("Enter");
  await expect(composer.getByRole("button", { name: "Stop" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(composer.getByRole("button", { name: "Send" })).toBeFocused();
});

test("the prompt box grows as its column gets narrower, and says what may be dropped while files are over it", async ({ page }) => {
  await open(page, "/components/composer/examples");
  const composer = page.locator("[data-preview] form").first();
  const box = composer.getByRole("textbox");
  await box.fill(
    "Order #4471 shipped three days late because of a carrier delay. Draft a short apology to the customer, name the new date, and suggest a subject line.",
  );
  await composer.evaluate((el) => (el.style.maxWidth = "280px"));
  await expect.poll(() => box.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  const files = await page.evaluateHandle(() => {
    const data = new DataTransfer();
    data.items.add(new File(["x"], "chart.png", { type: "image/png" }));
    return data;
  });
  await composer.dispatchEvent("dragover", { dataTransfer: files });
  await expect(composer.getByText("Attach files")).toBeVisible();
  await composer.dispatchEvent("drop", { dataTransfer: files });
  await expect(composer.getByRole("button", { name: "Remove chart.png" })).toBeVisible();
  await expect(composer.getByText("Attach files")).toHaveCount(0);
});

test("a response, its numbers and code each keep their edge, with Copy at the numbers' line end", async ({ page }) => {
  await open(page, "/components/response-view/states");
  const light = page.locator('[data-states-theme="light"]');
  const withFooter = light.locator("[data-matrix='Done, no reasoning, with metrics'] article");
  const textLeft = (selector: string, scope = withFooter) =>
    scope
      .locator(selector)
      .first()
      .evaluate((el) => {
        const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT, (n) => (n.textContent?.trim() ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_SKIP));
        const range = document.createRange();
        range.selectNodeContents(walker.nextNode()!);
        return Math.round(range.getBoundingClientRect().left);
      });
  const boxLeft = async (selector: string, scope = withFooter) => Math.round((await scope.locator(selector).first().boundingBox())!.x);
  const article = Math.round((await withFooter.boundingBox())!.x);
  const { width } = (await withFooter.boundingBox())!;
  expect(await textLeft("p")).toBe(article + 12);
  expect(await boxLeft("dt")).toBe(article + 12);
  const copy = (await withFooter.locator("button svg").boundingBox())!;
  expect(Math.round(copy.x + copy.width)).toBe(Math.round(article + width) - 12);
  // In a narrow column the numbers take several lines, and the actions stand on the last of them.
  await withFooter.evaluate((el) => (el.style.width = "240px"));
  const [first, last, narrow] = await Promise.all(
    [withFooter.locator("dt").first(), withFooter.locator("dt").last(), withFooter.locator("button svg").first()].map(async (at) => (await at.boundingBox())!),
  );
  expect(last!.y).toBeGreaterThan(first!.y + 16);
  expect(Math.abs(narrow!.y + narrow!.height / 2 - (last!.y + last!.height / 2))).toBeLessThan(2);
  const mixed = light.locator("[data-matrix='A table and code'] article");
  const edge = Math.round((await mixed.boundingBox())!.x);
  expect(await boxLeft("table", mixed)).toBe(edge);
  expect(await boxLeft(".rounded-group", mixed)).toBe(edge);
  expect(await textLeft("p", mixed)).toBe(edge + 12);
  expect(await boxLeft("[data-reply-actions] button svg", mixed)).toBe(edge + 12);
});

test("a long prompt ends with its last whole line, nothing of the next one under it", async ({ page }) => {
  await open(page, "/components/response-view/states");
  const words = page.locator('[data-states-theme="light"] [data-matrix="A long prompt, clamped"] p');
  const { height, padding, lines } = await words.evaluate((el) => {
    const style = getComputedStyle(el);
    return { height: el.clientHeight, padding: parseFloat(style.paddingBottom), lines: 4 * parseFloat(style.lineHeight) };
  });
  expect(padding).toBe(0);
  expect(height).toBe(lines);
});

test("columns that don't fit are reached with Previous and Next, and a focused thread shows its whole ring", async ({ page }) => {
  await open(page, "/components/compare-grid/states");
  const grid = page.locator('[data-states-theme="light"] [data-matrix="More columns than fit: Previous and Next, faded edges"]');
  const next = grid.getByRole("button", { name: "Next column" });
  await expect(next).toBeVisible();
  await expect(grid.getByRole("button", { name: "Previous column" })).toBeDisabled();
  await next.click();
  await expect(grid.getByRole("button", { name: "Previous column" })).toBeEnabled();

  const two = page.locator('[data-states-theme="light"] [data-matrix="One column"]');
  await expect(two.getByRole("button", { name: "Next column" })).toHaveCount(0);
  const thread = two.getByRole("region", { name: "GPT-6.2 Sol thread" });
  await thread.focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Shift+Tab");
  await expect(thread).toBeFocused();
  const ring = await thread.evaluate((el) => {
    const after = getComputedStyle(el.parentElement!, "::after");
    return { color: after.outlineColor, width: after.outlineWidth, mask: getComputedStyle(el.parentElement!).maskImage };
  });
  expect(ring.width).toBe("2px");
  expect(ring.color).not.toBe("rgba(0, 0, 0, 0)");
  expect(ring.mask).toBe("none");
});
