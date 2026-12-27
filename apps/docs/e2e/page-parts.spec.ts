import AxeBuilder from "@axe-core/playwright";
import { atRest } from "../../../packages/ui/test/stands";
import { expect, test } from "./support";

const GUIDE = "/guides/keys-and-limits";

test("a code group shows one language at a time, and the reader's choice follows them to the next page and the next visit", async ({ page }) => {
  await page.goto(GUIDE);
  const languages = page.getByRole("tablist", { name: "Language" });
  await expect(languages.getByRole("tab")).toHaveText(["curl", "Python", "TypeScript"]);
  await expect(languages.getByRole("tab", { name: "curl" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("tabpanel", { name: "curl" })).toContainText("curl https://kaeso.example.com/v1/models");
  await languages.getByRole("tab", { name: "Python" }).click();
  await expect(page.getByRole("tabpanel", { name: "Python" })).toContainText("client.models.list()");
  await page.getByRole("link", { name: /^Models The names a key may call/ }).click();
  await expect(page).toHaveURL("/reference/models#aliases");
  await expect(page.getByRole("tab", { name: "Python" })).toHaveAttribute("aria-selected", "true");
  await page.goto(GUIDE);
  await expect(page.getByRole("tab", { name: "Python" })).toHaveAttribute("aria-selected", "true");
});

test("a heading links to itself, and following the link puts its address in the bar", async ({ page }) => {
  await page.goto(GUIDE);
  const heading = page.getByRole("heading", { level: 2, name: "Limits" });
  const link = heading.getByRole("link", { name: "Limits" });
  await expect(link).toHaveAttribute("href", "#limits");
  const mark = link.locator('[aria-hidden="true"]');
  await expect(mark).toHaveText("#");
  await expect(mark).toHaveCSS("opacity", "0");
  await link.hover();
  await expect(mark).toHaveCSS("opacity", "1");
  await link.click();
  await expect(page).toHaveURL(`${GUIDE}#limits`);
  await expect(heading).toBeInViewport();
});

test("next steps are cards that open their page", async ({ page }) => {
  await page.goto(GUIDE);
  const steps = page.getByRole("heading", { level: 2, name: "Next steps" }).locator("xpath=following-sibling::ul[1]");
  await expect(steps.getByRole("listitem")).toHaveCount(2);
  const card = steps.getByRole("link", { name: "Provider keys Connect a provider so the key can call its models." });
  await expect(card).toBeVisible();
  await card.click();
  await expect(page).toHaveURL("/guides/provider-keys");
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 375, height: 812 }, hasTouch: true, isMobile: true });

  test("code groups and next steps fit the column without the page scrolling sideways", async ({ page }) => {
    for (const path of [GUIDE, "/de/guides/keys-and-limits", "/zh-CN/guides/keys-and-limits"]) {
      await page.goto(path);
      await expect(page.getByRole("tablist").first()).toBeVisible();
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    }
  });
});

for (const theme of ["light", "dark"] as const) {
  test(`code groups, heading links and next steps pass axe in every language in the ${theme} theme`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: theme });
    for (const path of [GUIDE, "/de/guides/keys-and-limits", "/zh-CN/guides/keys-and-limits"]) {
      await page.goto(path);
      await expect(page.getByRole("tablist").first()).toBeVisible();
      const results = await new AxeBuilder({ page }).include("article").withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
      expect(results.violations.map((v) => `${path}: ${v.id} (${v.nodes.length})`)).toEqual([]);
    }
  });
}

for (const [path, copy, copied, more, chatgpt, ask] of [
  ["/guides/keys-and-limits", "Copy page", "Copied", "More ways to read this page", "Open in ChatGPT", "Read {url} and answer my questions about it."],
  [
    "/de/guides/keys-and-limits",
    "Seite kopieren",
    "Kopiert",
    "Weitere Wege, diese Seite zu lesen",
    "In ChatGPT öffnen",
    "Lesen Sie {url} und beantworten Sie meine Fragen dazu.",
  ],
  ["/zh-CN/guides/keys-and-limits", "复制页面", "已复制", "阅读此页面的更多方式", "在 ChatGPT 中打开", "请阅读 {url}，然后回答我关于它的问题。"],
] as const) {
  test(`Copy page puts the page's Markdown on the clipboard, and the menu opens it as Markdown or in an assistant, at ${path}`, async ({
    page,
    context,
    baseURL,
  }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await page.goto(path);
    const button = page.getByRole("button", { name: copy, exact: true });
    const before = await button.boundingBox();
    await button.click();
    await expect(page.getByRole("button", { name: copied, exact: true })).toBeVisible();
    expect((await page.getByRole("button", { name: copied, exact: true }).boundingBox())?.width).toBe(before?.width);
    const markdown = await page.evaluate(() => navigator.clipboard.readText());
    const served = await (await page.request.get(`${path}.md`)).text();
    expect(markdown).toBe(served);
    expect(markdown).toMatch(/^# /);
    await page.getByRole("button", { name: more }).click();
    await expect(page.getByRole("menuitem", { name: /Markdown/ })).toHaveAttribute("href", `${path}.md`);
    const prompt = encodeURIComponent(ask.replace("{url}", `${baseURL}${path}.md`));
    await expect(page.getByRole("menuitem", { name: chatgpt })).toHaveAttribute("href", `https://chatgpt.com/?q=${prompt}`);
  });
}
for (const [path, open, label, use, reset] of [
  ["/guides/first-request", "Your address", "Address", "Use this address", "Use the example"],
  ["/de/guides/first-request", "Ihre Adresse", "Adresse", "Diese Adresse verwenden", "Beispiel verwenden"],
  ["/zh-CN/guides/first-request", "您的地址", "地址", "使用此地址", "使用示例地址"],
] as const) {
  test(`a reader's address replaces the example's in every example and on the next page, until they take the example back, at ${path}`, async ({ page }) => {
    await page.goto(path);
    const example = page.locator("article pre").filter({ hasText: "/v1/responses" }).first();
    await expect(example).toContainText("curl https://kaeso.example.com/v1/responses");
    await page.getByRole("button", { name: open, exact: true }).click();
    await page.getByRole("textbox", { name: label, exact: true }).fill("ai.acme.example");
    await page.getByRole("button", { name: use, exact: true }).click();
    await expect(example).toContainText("curl https://ai.acme.example/v1/responses");
    await expect(page.locator("article")).not.toContainText("https://kaeso.example.com");
    await page.reload();
    await expect(example).toContainText("curl https://ai.acme.example/v1/responses");
    await page.getByRole("button", { name: open, exact: true }).click();
    await expect(page.getByRole("textbox", { name: label, exact: true })).toHaveValue("ai.acme.example");
    await page.getByRole("button", { name: reset, exact: true }).click();
    await expect(example).toContainText("curl https://kaeso.example.com/v1/responses");
  });
}
for (const [path, steps, more, file] of [
  ["/guides/first-request", ["1. Set up your tool", "2. Send the request"], "Show all 14 lines", "~/.claude/settings.json"],
  ["/de/guides/first-request", ["1. Ihr Werkzeug einrichten", "2. Die Anfrage senden"], "Alle 14 Zeilen anzeigen", "~/.claude/settings.json"],
  ["/zh-CN/guides/first-request", ["1. 设置您的工具", "2. 发送请求"], "显示全部 14 行", "~/.claude/settings.json"],
] as const) {
  test(`a page of steps numbers them, folds a long reply, and names each tab's file, at ${path}`, async ({ page }) => {
    await page.goto(path);
    await expect(page.locator("article h2").first()).toBeVisible();
    for (const step of steps) await expect(page.getByRole("heading", { level: 2, name: step, exact: true })).toBeVisible();
    const headings = (await page.locator("article h2").allTextContents()).map((h) => h.replace(/#$/, ""));
    expect(headings[0]).not.toMatch(/^\d/);
    expect(headings.at(-1)).not.toMatch(/^\d/);
    await expect(page.getByRole("button", { name: more })).toBeVisible();
    await expect(page.getByText(file, { exact: true })).toBeVisible();
    await page.getByRole("tab", { name: "Codex" }).click();
    await expect(page.getByText("~/.codex/config.toml", { exact: true })).toBeVisible();
  });
}

test.describe("on a narrow phone", () => {
  test.use({ viewport: { width: 360, height: 740 }, hasTouch: true, isMobile: true });

  test("code tabs stay on one line and their bar scrolls sideways, keeping the chosen tab in view", async ({ page }) => {
    await page.goto("/guides/first-request");
    const list = page.getByRole("tablist").first();
    for (const tab of await list.getByRole("tab").all()) {
      const { height, line } = await tab.evaluate((el) => ({ height: el.getBoundingClientRect().height, line: parseFloat(getComputedStyle(el).lineHeight) }));
      expect(height).toBeLessThan(line * 2);
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360);
  });

  test("choosing a tab cut off at either end of the bar scrolls it fully into view", async ({ page }) => {
    await page.goto("/guides/first-request");
    const list = page.getByRole("tablist").first();
    const tabs = list.getByRole("tab");
    expect(await list.evaluate((el) => el.scrollWidth > el.clientWidth)).toBe(true);
    const inView = (tab: typeof tabs) =>
      tab.evaluate((el) => {
        const bar = (el.closest('[role="tablist"]') ?? el).getBoundingClientRect();
        const box = el.getBoundingClientRect();
        return box.left >= bar.left - 0.5 && box.right <= bar.right + 0.5;
      });
    // Chosen without the browser's own scroll into view, as a reader's choice elsewhere on the page would do.
    await list.evaluate((el) => (el.scrollLeft = 0));
    await tabs.last().evaluate((el: HTMLElement) => el.click());
    await expect.poll(() => inView(tabs.last())).toBe(true);
    await list.evaluate((el) => (el.scrollLeft = 4));
    await tabs.first().evaluate((el: HTMLElement) => el.click());
    await expect(tabs.first()).toHaveAttribute("aria-selected", "true");
    await expect.poll(() => inView(tabs.first())).toBe(true);
  });
});

for (const [where, width] of [
  ["folded under its title", 700],
  ["beside the text", 1440],
] as const) {
  test(`a page's headings show their whole focus ring, ${where}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/guides/keys-and-limits");
    const headings = page.getByRole("navigation", { name: "On this page" }).filter({ visible: true });
    if (width < 1280) await headings.getByRole("button", { name: "On this page" }).click();
    await page.keyboard.press("Tab");
    for (const link of [headings.getByRole("link").first(), headings.getByRole("link").last()]) {
      await link.focus();
      await atRest(page);
      const cut = await link.evaluate((el) => {
        const { outlineStyle, outlineWidth, outlineOffset } = getComputedStyle(el);
        const reach = outlineStyle === "none" ? NaN : parseFloat(outlineWidth) + parseFloat(outlineOffset);
        const own = el.getBoundingClientRect();
        const sides: string[] = Number.isNaN(reach) ? ["no ring"] : [];
        for (let box = el.parentElement; box && box.tagName !== "ARTICLE" && box.tagName !== "MAIN"; box = box.parentElement) {
          const { overflowX, overflowY } = getComputedStyle(box);
          const edge = box.getBoundingClientRect();
          if (overflowX !== "visible" && own.left - reach < edge.left - 0.5) sides.push("left");
          if (overflowX !== "visible" && own.right + reach > edge.right + 0.5) sides.push("right");
          if (overflowY !== "visible" && own.top - reach < edge.top - 0.5) sides.push("top");
          if (overflowY !== "visible" && own.bottom + reach > edge.bottom + 0.5) sides.push("bottom");
        }
        return sides;
      });
      expect(cut, (await link.textContent()) ?? "").toEqual([]);
    }
  });
}
