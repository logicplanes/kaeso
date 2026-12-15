import { readFileSync } from "node:fs";
import type { Page } from "@playwright/test";
import { expect, signInAsOwner, test } from "./support";

// The app for Mac lays its window buttons over the sidebar's top band; its stylesheet is what makes room for them.
const SHELL_CSS = readFileSync(new URL("../../desktop/Kaeso/Web/shell.css", import.meta.url), "utf8");

const MAC_SHELL = `(() => {
  const css = ${JSON.stringify(SHELL_CSS)};
  const apply = () => {
    const root = document.documentElement;
    if (!root) return false;
    root.setAttribute("data-shell", "macos");
    root.setAttribute("data-shell-sidebar", "translucent");
    root.style.setProperty("--k-shell-titlebar", "52px");
    root.style.setProperty("--k-shell-leading", "86px");
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    return true;
  };
  if (!apply()) {
    const watch = new MutationObserver(() => apply() && watch.disconnect());
    watch.observe(document, { childList: true, subtree: true });
  }
})()`;

const MEASURE = `(() => {
  const list = document.querySelector("[data-sidebar-root] [data-sidebar-list]");
  const foot = list.nextElementSibling.getBoundingClientRect();
  const rows = [...list.querySelectorAll("a, button")].map((row) => ({ name: row.textContent.trim(), bottom: row.getBoundingClientRect().bottom }));
  const hidden = rows.filter((row) => row.bottom > Math.min(foot.top, list.getBoundingClientRect().bottom) + 0.5).map((row) => row.name);
  return { rows: rows.length, hidden, scrolls: list.scrollHeight > list.clientHeight + 1, budget: !!list.parentElement.querySelector("circle") };
})()`;

type Fit = { rows: number; hidden: string[]; scrolls: boolean; budget: boolean };

async function setUp(page: Page) {
  await signInAsOwner(page);
  const headers = { origin: new URL(page.url()).origin };
  const org = /\/orgs\/([^/]+)/.exec(new URL(page.url()).pathname)?.[1] ?? "";
  const created = await page.request.post(`/platform/v1/orgs/${org}/projects`, { headers, data: { name: "Sidebar fit" } });
  expect(created.ok()).toBe(true);
  const project = ((await created.json()) as { id: string }).id;
  const budget = await page.request.post(`/platform/v1/orgs/${org}/projects/${project}/limits`, {
    headers,
    data: { level: "project", kind: "spend_budget", amount: "90", period: "month" },
  });
  expect(budget.ok()).toBe(true);
  return { org, project, headers };
}

test("the longest navigation fits above the foot at 1440x900 and in the app for Mac's default window, every section open, in every language", async ({
  page,
  browser,
}) => {
  const { org, project, headers } = await setUp(page);
  const path = `/orgs/${org}/projects/${project}`;
  try {
    for (const locale of ["en", "de", "zh-CN"]) {
      expect((await page.request.patch("/platform/v1/me", { headers, data: { locale } })).ok()).toBe(true);
      for (const [where, last, least] of [
        [path, `${path}/settings`, 15],
        [`/orgs/${org}`, `/settings/orgs/${org}/general`, 10],
      ] as const)
        for (const window of [
          { name: "browser", viewport: { width: 1440, height: 900 }, mac: false },
          { name: "app for Mac", viewport: { width: 1320, height: 860 }, mac: true },
        ]) {
          const context = await browser.newContext({ viewport: window.viewport, storageState: await page.context().storageState() });
          if (window.mac) await context.addInitScript({ content: MAC_SHELL });
          const tab = await context.newPage();
          await tab.goto(where);
          const nav = tab.getByRole("navigation", { name: /^(Console|Konsole|控制台)$/ });
          if (where === path) await expect(nav.locator("circle").first()).toBeAttached();
          await expect(nav.locator(`a[href="${last}"]`)).toBeVisible();
          for (const fold of await nav.locator("[data-sidebar-list] button[aria-expanded]:not([aria-haspopup])").all())
            await expect(fold).toHaveAttribute("aria-expanded", "true");
          const fit = (await tab.evaluate(MEASURE)) as Fit;
          const at = `${locale}, ${window.name}, ${where === path ? "project" : "organization"}`;
          if (where === path) expect(fit.budget, at).toBe(true);
          expect(fit.rows, at).toBeGreaterThanOrEqual(least);
          expect(fit.hidden, `${at}: rows under the foot`).toEqual([]);
          expect(fit.scrolls, `${at}: the list scrolls`).toBe(false);
          await context.close();
        }
    }
  } finally {
    await page.request.patch("/platform/v1/me", { headers, data: { locale: "en" } });
    await page.request.post(`/platform/v1/orgs/${org}/projects/${project}/archive`, { headers });
  }
});

test("on a phone the sidebar's foot scrolls with its list instead of covering it", async ({ page, browser }) => {
  const { org, project, headers } = await setUp(page);
  try {
    const context = await browser.newContext({
      viewport: { width: 390, height: 844 },
      isMobile: true,
      hasTouch: true,
      storageState: await page.context().storageState(),
    });
    const tab = await context.newPage();
    await tab.goto(`/orgs/${org}/projects/${project}`);
    await tab.locator("[data-phone-bar] button[aria-haspopup='dialog']").first().tap();
    const sheet = tab.locator("[data-nav-sheet] [data-sidebar-root]");
    await expect(sheet.getByRole("link", { name: "Settings", exact: true })).toBeAttached();
    const layout = (await tab.evaluate(`(() => {
      const nav = document.querySelector("[data-nav-sheet] [data-sidebar-root]");
      const list = nav.querySelector("[data-sidebar-list]");
      const foot = nav.lastElementChild;
      return { listScrolls: list.scrollHeight > list.clientHeight + 1, footAfterList: foot.getBoundingClientRect().top >= list.getBoundingClientRect().bottom - 0.5 };
    })()`)) as { listScrolls: boolean; footAfterList: boolean };
    expect(layout.listScrolls).toBe(false);
    expect(layout.footAfterList).toBe(true);
    await sheet.getByRole("link", { name: "Settings", exact: true }).scrollIntoViewIfNeeded();
    await expect(sheet.getByRole("link", { name: "Settings", exact: true })).toBeInViewport();
    await context.close();
  } finally {
    await page.request.post(`/platform/v1/orgs/${org}/projects/${project}/archive`, { headers });
  }
});

test("a section folds from its name, hides its pages and stays folded after a reload", async ({ page }) => {
  const { org, project, headers } = await setUp(page);
  try {
    await page.goto(`/orgs/${org}/projects/${project}`);
    const nav = page.getByRole("navigation", { name: "Console" });
    const fold = nav.getByRole("button", { name: "Gateway", exact: true });
    await expect(fold).toHaveAttribute("aria-expanded", "true");
    await expect(nav.getByRole("link", { name: "API keys", exact: true })).toBeVisible();
    await fold.click();
    await expect(fold).toHaveAttribute("aria-expanded", "false");
    await expect(nav.getByRole("link", { name: "API keys", exact: true })).toBeHidden();
    await page.reload();
    await expect(nav.getByRole("button", { name: "Gateway", exact: true })).toHaveAttribute("aria-expanded", "false");
    await expect(nav.getByRole("link", { name: "API keys", exact: true })).toBeHidden();
    await nav.getByRole("button", { name: "Gateway", exact: true }).press("Enter");
    await expect(nav.getByRole("link", { name: "API keys", exact: true })).toBeVisible();
  } finally {
    await page.request.post(`/platform/v1/orgs/${org}/projects/${project}/archive`, { headers });
  }
});
