import { expect, test } from "@playwright/test";
import { open } from "./support";

test("whoever copies a link gets its words alone", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  const copied = async (text: string) => {
    await page
      .locator("p, a")
      .filter({ hasText: text })
      .last()
      .evaluate((node) => getSelection()!.selectAllChildren(node));
    await page.keyboard.press("ControlOrMeta+c");
    return page.evaluate(() => navigator.clipboard.readText());
  };
  await open(page, "/components/link");
  expect(await copied("Read about keys")).toBe("Read about keys");
  expect(await copied("Create a key")).toBe("Create a key");
});

test("the sign of a heading never opens a line of its own", async ({ page }) => {
  await open(page, "/components/link");
  const heading = page.locator("#create-a-key");
  const heights = await heading.evaluate((node) => {
    const sign = node.querySelector<HTMLElement>("[aria-hidden]")!;
    const words = document.createRange();
    words.selectNodeContents(node.querySelector("a")!.firstChild!);
    const wide = Math.ceil(words.getBoundingClientRect().width);
    // Balanced lines would bring a word down anyhow; the names in the docs' lists aren't balanced.
    node.style.textWrap = "wrap";
    node.style.width = `${wide + 4}px`;
    // The last word goes down with it, so that the second line has more than the sign.
    const [last] = [...words.getClientRects()].slice(-1);
    return { sign: sign.getClientRects()[0]!.top, word: last!.top };
  });
  expect(Math.abs(heights.sign - heights.word)).toBeLessThan(2);
});

test("under a finger a heading keeps no room for the sign that comes with the pointer", async ({ browser }) => {
  const context = await browser.newContext({ hasTouch: true, isMobile: true, viewport: { width: 390, height: 844 } });
  const page = await context.newPage();
  await open(page, "/components/link");
  await expect(page.locator("#create-a-key [aria-hidden]")).toBeHidden();
  await context.close();
});

test("in a column only the words of a link lead away, not the empty line beside them", async ({ page }) => {
  await open(page, "/components/link");
  const link = page.getByRole("link", { name: "Forgot your password?" });
  const { width, column } = await link.evaluate((node) => ({ width: node.getBoundingClientRect().width, column: node.parentElement!.clientWidth }));
  expect(width).toBeLessThan(column - 40);
});

test("a name in a table shows its line under the pointer, and a page to read next gets darker", async ({ page }) => {
  await open(page, "/components/link");
  const line = (name: string) => page.getByRole("link", { name }).evaluate((node) => getComputedStyle(node).textDecorationColor);
  expect(await line("Search ranking")).toBe("rgba(0, 0, 0, 0)");
  await page.getByRole("link", { name: "Search ranking" }).hover();
  await expect.poll(() => line("Search ranking")).toBe("rgb(10, 10, 10)");
  const card = page.getByRole("link", { name: /^Calling models/ });
  const fill = () => card.evaluate((node) => getComputedStyle(node).backgroundColor);
  const rest = await fill();
  await card.hover();
  await expect.poll(fill).not.toBe(rest);
});

// Each kind but the page to read next, which wraps its words.
const KINDS = ["inline", "action", "quiet", "standalone", "heading"];
const PLACES = {
  "a column": { outer: "", inner: "display: flex; flex-direction: column", link: "truncate" },
  "a row": { outer: "", inner: "display: flex", link: "min-w-0 truncate" },
  "a table's cell": { outer: "display: table", inner: "display: table-cell; width: 100%; max-width: 0", link: "block truncate" },
};

test("a link too long for its place is cut off there, whatever its kind", async ({ page }) => {
  await open(page, "/components/link/states");
  for (const kind of KINDS)
    for (const [name, place] of Object.entries(PLACES)) {
      const found = await page
        .locator(`[data-cell="${kind}-rest"] a`)
        .first()
        .evaluate((node, at) => {
          const [outer, inner, link] = [document.createElement("div"), document.createElement("div"), node.cloneNode() as HTMLElement];
          outer.style.cssText = `width: 120px; ${at.outer}`;
          inner.style.cssText = at.inner;
          link.classList.add(...at.link.split(" "));
          link.textContent = "Answers for customers who write in after closing time";
          inner.append(link);
          outer.append(inner);
          document.body.append(outer);
          const [box, room] = [link.getBoundingClientRect(), outer.getBoundingClientRect()];
          const said = { beyond: Math.max(0, Math.round(box.right - room.right) - 2), cutOff: link.scrollWidth > link.clientWidth };
          outer.remove();
          return said;
        }, place);
      expect.soft(found, `${kind} in ${name}`).toEqual({ beyond: 0, cutOff: true });
    }
});
