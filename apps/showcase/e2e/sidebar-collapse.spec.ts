import { expect, test, type Locator, type Page } from "@playwright/test";
import { holdClock, open, settle } from "./support";

const STORED = "kaeso:docs-sidebar:collapsed";

const sidebar = (page: Page) => page.locator("nav[data-sidebar-root]").first();
const collapse = (page: Page) => sidebar(page).locator("[data-sidebar-collapse]");
const expand = (page: Page, name = "Expand sidebar") => page.getByRole("button", { name, exact: true });

async function box(target: Locator) {
  const b = await target.boundingBox();
  if (!b) throw new Error("not laid out");
  return b;
}

// What a person sees at the control's centre: the control itself, not a page's bar painted over it.
async function onTop(control: Locator) {
  return control.evaluate((el) => {
    const r = el.getBoundingClientRect();
    const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    return !!hit && el.contains(hit);
  });
}

async function collapseFromSidebar(page: Page) {
  await collapse(page).click();
  await expect(page.locator("html")).toHaveAttribute("data-sidebar-collapsed", "");
  await settle(page);
}

for (const [path, name] of [
  ["/", "Expand sidebar"],
  ["/components/button", "Expand sidebar"],
  ["/404", "Expand sidebar"],
  ["/de", "Seitenleiste ausklappen"],
  ["/zh-CN/installation", "展开侧边栏"],
] as const) {
  test(`after collapsing on ${path}, a control in the header row opens the sidebar again`, async ({ page }) => {
    await open(page, path);
    const was = await box(collapse(page));
    await collapseFromSidebar(page);

    const control = expand(page, name);
    await expect(control).toBeVisible();
    expect(await onTop(control), "no bar of the page covers the control").toBe(true);
    const at = await box(control);
    expect([at.width, at.height]).toEqual([was.width, was.height]);
    expect(at.y).toBe(was.y);
    const bar = page.locator("main header.k-bar");
    if (await bar.count()) {
      const b = await box(bar);
      expect(at.y + at.height / 2, "centred in the page's bar").toBeCloseTo(b.y + b.height / 2, 0);
    }

    await control.click();
    await expect(page.locator("html")).not.toHaveAttribute("data-sidebar-collapsed", "");
    await expect(sidebar(page)).toBeInViewport();
    await expect(control).toBeHidden();
  });
}

test("the control has a tooltip naming it and its shortcut, for whoever comes to it and not for a focus the app moved", async ({ page }) => {
  await open(page, "/");
  const control = expand(page);
  const tip = page.getByRole("tooltip");
  const named = async () => {
    await expect(tip).toContainText("Expand sidebar");
    await expect(tip.locator("kbd")).toContainText("[");
  };
  await sidebar(page).locator("a").first().focus();
  await page.keyboard.press("[");
  await expect(control).toBeFocused();
  await settle(page);
  await expect(tip).toHaveCount(0);

  await page.keyboard.press("Tab");
  await expect(control).not.toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(control).toBeFocused();
  await named();

  await page.keyboard.press("Tab");
  await expect(tip.filter({ hasText: "Expand sidebar" })).toHaveCount(0);
  await control.hover();
  await named();
});

test("a reload with the sidebar collapsed still shows the control on top, and it still opens the sidebar", async ({ page }) => {
  await open(page, "/");
  await collapseFromSidebar(page);
  expect(await page.evaluate((key) => localStorage.getItem(key), STORED)).toBe("true");

  await open(page, "/");
  await expect(page.locator("html")).toHaveAttribute("data-sidebar-collapsed", "");
  const control = expand(page);
  await expect(control).toBeVisible();
  expect(await onTop(control)).toBe(true);
  await control.click();
  await expect(page.locator("html")).not.toHaveAttribute("data-sidebar-collapsed", "");
  expect(await page.evaluate((key) => localStorage.getItem(key), STORED)).toBe("false");
});

test("the control keeps working after moving to another page while collapsed", async ({ page }) => {
  await open(page, "/components/button");
  await collapseFromSidebar(page);
  await sidebar(page).locator('a[href="/"]').first().evaluate((a: HTMLAnchorElement) => a.click());
  await page.waitForURL((u) => u.pathname === "/");
  await settle(page);
  const control = expand(page);
  await expect(control).toBeVisible();
  expect(await onTop(control)).toBe(true);
  await control.click();
  await expect(page.locator("html")).not.toHaveAttribute("data-sidebar-collapsed", "");
});

test("[ opens the sidebar again from the control, and focus shows a ring", async ({ page }) => {
  await open(page, "/");
  await sidebar(page).locator("a").first().focus();
  await page.keyboard.press("[");
  const control = expand(page);
  await expect(control).toBeFocused();
  const ring = await control.evaluate((el) => {
    const probe = document.createElement("span");
    probe.style.color = "var(--k-focus)";
    document.body.append(probe);
    const focus = getComputedStyle(probe).color;
    probe.remove();
    const cs = getComputedStyle(el);
    return cs.outlineStyle !== "none" && parseFloat(cs.outlineWidth) > 0 && cs.outlineColor === focus;
  });
  expect(ring, "keyboard focus is visible").toBe(true);
  await page.keyboard.press("[");
  await expect(page.locator("html")).not.toHaveAttribute("data-sidebar-collapsed", "");
});

test.describe("peek", () => {
  const PEEK_DELAY = 750;
  const sheet = (page: Page) => page.getByRole("dialog", { name: "Navigation" });

  test("resting the pointer on the control peeks the sidebar, and it closes when the pointer goes elsewhere", async ({ page }) => {
    await open(page, "/");
    await collapseFromSidebar(page);
    await page.clock.install();
    await expand(page).hover();
    await page.clock.runFor(PEEK_DELAY);
    await expect(sheet(page).getByRole("link", { name: "Overview" })).toBeVisible();
    await page.mouse.move(1000, 600);
    await expect(sheet(page)).toHaveCount(0);
    await expect(page.locator("html")).toHaveAttribute("data-sidebar-collapsed", "");
  });

  test("a press before the delay opens the sidebar and never peeks", async ({ page }) => {
    await open(page, "/");
    await collapseFromSidebar(page);
    await holdClock(page);
    const at = await box(expand(page));
    await page.mouse.move(at.x + at.width / 2, at.y + at.height / 2);
    await page.clock.runFor(PEEK_DELAY - 100);
    await page.mouse.down();
    await page.clock.runFor(200);
    await page.mouse.up();
    await expect(page.locator("html")).not.toHaveAttribute("data-sidebar-collapsed", "");
    await page.clock.runFor(PEEK_DELAY);
    await expect(sheet(page)).toHaveCount(0);
  });

  test("a pointer that leaves before the delay never peeks", async ({ page }) => {
    await open(page, "/");
    await collapseFromSidebar(page);
    await holdClock(page);
    await expand(page).hover();
    await page.clock.runFor(PEEK_DELAY - 100);
    await expect(sheet(page)).toHaveCount(0);
    await page.mouse.move(1000, 600);
    await page.clock.runFor(PEEK_DELAY);
    await expect(sheet(page)).toHaveCount(0);
  });
});

test.describe("narrow layout", () => {
  test.use({ viewport: { width: 900, height: 800 } });

  test("with the sidebar collapsed, the menu button is there and opens the navigation", async ({ page }) => {
    await page.addInitScript((key) => localStorage.setItem(key, "true"), STORED);
    for (const path of ["/", "/components/button"]) {
      await open(page, path);
      await expect(expand(page)).toBeHidden();
      const menu = page.locator("[data-open-nav]");
      await expect(menu).toBeVisible();
      expect(await onTop(menu)).toBe(true);
      await menu.click();
      await expect(page.getByRole("dialog", { name: "Navigation" })).toBeVisible();
      await page.keyboard.press("Escape");
      await expect(page.getByRole("dialog")).toHaveCount(0);
    }
  });
});

test.describe("with motion", () => {
  test.use({ reducedMotion: "no-preference" });

  test("hover fills the control and a press scales it to 0.96, then it rests again", async ({ page }) => {
    await open(page, "/");
    await collapseFromSidebar(page);
    const control = expand(page);
    const look = () => control.evaluate((el) => ({ bg: getComputedStyle(el).backgroundColor, transform: getComputedStyle(el).transform }));
    const rest = await look();
    const at = await box(control);
    await page.mouse.move(at.x + at.width / 2, at.y + at.height / 2);
    await expect.poll(async () => (await look()).bg).not.toBe(rest.bg);
    await page.mouse.move(720, 600);
    await page.mouse.move(at.x + at.width / 2, at.y + at.height / 2);
    await page.mouse.down();
    await expect.poll(async () => (await look()).transform).toBe("matrix(0.96, 0, 0, 0.96, 0, 0)");
    await page.mouse.up();
    await expect(page.locator("html")).not.toHaveAttribute("data-sidebar-collapsed", "");
    await expect(control).toBeHidden();
  });
});
