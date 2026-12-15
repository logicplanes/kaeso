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

// The rail never scrolls; the panel's tree, in its default state (the current project open, the others folded), fits
// above the window's bottom without scrolling.
const MEASURE = `(() => {
  const root = document.querySelector("[data-sidebar-root]");
  const list = root.querySelector("[data-sidebar-list]");
  const rail = root.querySelector("[data-sidebar-rail]");
  const rows = [...list.querySelectorAll("[data-sidebar-row]")].map((row) => ({ name: row.textContent.trim(), bottom: row.getBoundingClientRect().bottom }));
  const hidden = rows.filter((row) => row.bottom > list.getBoundingClientRect().bottom + 0.5).map((row) => row.name);
  const railOut = [...rail.querySelectorAll("a, button")].filter((el) => el.getBoundingClientRect().bottom > window.innerHeight + 0.5).length;
  return { rows: rows.length, hidden, scrolls: list.scrollHeight > list.clientHeight + 1, budget: !!rail.querySelector("circle"), railOut };
})()`;

type Fit = { rows: number; hidden: string[]; scrolls: boolean; budget: boolean; railOut: number };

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

test("the tree's first view fits beside the rail at 1440x900 and in the app for Mac's default window, in every language", async ({ page, browser }) => {
  const { org, project, headers } = await setUp(page);
  const path = `/orgs/${org}/projects/${project}`;
  try {
    for (const locale of ["en", "de", "zh-CN"]) {
      expect((await page.request.patch("/platform/v1/me", { headers, data: { locale } })).ok()).toBe(true);
      for (const [where, last, least] of [
        [path, `${path}/models`, 15],
        [`/orgs/${org}`, `/orgs/${org}/projects`, 10],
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
          for (const name of [/^(Organization|Organisation|组织)$/, /^(Projects|Projekte|项目)$/])
            await expect(nav.locator("[data-sidebar-list]").getByRole("button", { name })).toHaveAttribute("aria-expanded", "true");
          const fit = (await tab.evaluate(MEASURE)) as Fit;
          const at = `${locale}, ${window.name}, ${where === path ? "project" : "organization"}`;
          if (where === path) expect(fit.budget, at).toBe(true);
          expect(fit.rows, at).toBeGreaterThanOrEqual(least);
          expect(fit.hidden, `${at}: rows under the window's bottom`).toEqual([]);
          expect(fit.scrolls, `${at}: the tree scrolls`).toBe(false);
          expect(fit.railOut, `${at}: the rail's squares past the window's bottom`).toBe(0);
          await context.close();
        }
    }
  } finally {
    await page.request.patch("/platform/v1/me", { headers, data: { locale: "en" } });
    await page.request.post(`/platform/v1/orgs/${org}/projects/${project}/archive`, { headers });
  }
});

test("on a phone the sheet holds the rail and the panel side by side; the rail stays while the panel scrolls", async ({ page, browser }) => {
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
    await expect(sheet.getByRole("link", { name: "All projects", exact: true })).toBeAttached();
    const layout = (await tab.evaluate(`(() => {
      const nav = document.querySelector("[data-nav-sheet] [data-sidebar-root]");
      const rail = nav.querySelector("[data-sidebar-rail]").getBoundingClientRect();
      const panel = nav.querySelector("[data-sidebar-list]").parentElement.getBoundingClientRect();
      return { side: rail.right <= panel.left + 0.5, within: panel.right <= window.innerWidth, railFits: rail.bottom <= window.innerHeight + 0.5 };
    })()`)) as { side: boolean; within: boolean; railFits: boolean };
    expect(layout).toEqual({ side: true, within: true, railFits: true });
    await sheet.getByRole("link", { name: "All projects", exact: true }).scrollIntoViewIfNeeded();
    await expect(sheet.getByRole("link", { name: "All projects", exact: true })).toBeInViewport();
    await expect(sheet.getByRole("link", { name: "Settings", exact: true })).toBeInViewport();
    await context.close();
  } finally {
    await page.request.post(`/platform/v1/orgs/${org}/projects/${project}/archive`, { headers });
  }
});

test("a section folds from its name, hides its pages and stays folded after a reload; the arrows walk the tree", async ({ page }) => {
  const { org, project, headers } = await setUp(page);
  try {
    await page.goto(`/orgs/${org}/projects/${project}`);
    const nav = page.getByRole("navigation", { name: "Console" });
    const fold = nav.getByRole("button", { name: "Organization", exact: true });
    await expect(fold).toHaveAttribute("aria-expanded", "true");
    await expect(nav.getByRole("link", { name: "Providers", exact: true })).toBeVisible();
    await fold.click();
    await expect(fold).toHaveAttribute("aria-expanded", "false");
    await expect(nav.getByRole("link", { name: "Providers", exact: true })).toBeHidden();
    await page.reload();
    await expect(nav.getByRole("button", { name: "Organization", exact: true })).toHaveAttribute("aria-expanded", "false");
    await expect(nav.getByRole("link", { name: "Providers", exact: true })).toBeHidden();
    await nav.getByRole("button", { name: "Organization", exact: true }).press("ArrowRight");
    await expect(nav.getByRole("link", { name: "Providers", exact: true })).toBeVisible();
    await page.keyboard.press("ArrowRight");
    await expect(nav.getByRole("link", { name: "Providers", exact: true })).toBeFocused();
    await page.keyboard.press("ArrowLeft");
    await expect(nav.getByRole("button", { name: "Organization", exact: true })).toBeFocused();
  } finally {
    await page.request.post(`/platform/v1/orgs/${org}/projects/${project}/archive`, { headers });
  }
});
