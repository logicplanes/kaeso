import type { Locator, Page } from "@playwright/test";
import { expect, test, OWNER, signInAsOwner } from "./support";

test.describe.configure({ mode: "serial" });

const PROJECT = "Navigation";
const OTHER_ORG = "Navigation Labs";

// In-page code is a string: the e2e tsconfig has no DOM types. Counts the frames that paint a skeleton and the frames in a
// row with no Platform API request open, and remembers the frame and the sidebar a step starts with.
const WATCH = `(() => {
  const nav = (window.kaesoNav = { skeletonFrames: 0, open: 0, quietFrames: 0, frame: null, sidebar: null });
  const ask = window.fetch;
  window.fetch = (input, init) => {
    const url = String(input instanceof Request ? input.url : input);
    if (!url.includes("/platform/v1/")) return ask(input, init);
    nav.open++;
    return ask(input, init).finally(() => nav.open--);
  };
  const shown = (el) => el.getClientRects().length > 0 && getComputedStyle(el).visibility !== "hidden";
  const tick = () => {
    if ([...document.querySelectorAll(".animate-skeleton")].some(shown)) nav.skeletonFrames++;
    nav.quietFrames = nav.open ? 0 : nav.quietFrames + 1;
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
})()`;
const MARK = `(() => {
  const nav = window.kaesoNav;
  nav.skeletonFrames = 0;
  nav.frame = document.querySelector("[data-app-frame]");
  nav.sidebar = document.querySelector("[data-sidebar-root]");
})()`;
const SEEN = `(() => {
  const nav = window.kaesoNav;
  return { frame: nav.frame === document.querySelector("[data-app-frame]"), sidebar: nav.sidebar === document.querySelector("[data-sidebar-root]"), skeletonFrames: nav.skeletonFrames };
})()`;

type Seen = { frame: boolean; sidebar: boolean; skeletonFrames: number };

// The app for Mac's shell as far as its tabs need it: a new window whose messages to the app go nowhere. The `tabs` project
// installs it after signing in, since the app signs in through the browser.
const WINDOW_TABS = `window.kaesoShell = Object.freeze({ platform: "macos", tabs: { saved: null }, post: () => {} })`;
const inTabs = () => test.info().project.metadata["tabs"] === true;

async function drawTabs(page: Page): Promise<void> {
  if (inTabs()) await page.addInitScript({ content: WINDOW_TABS });
}

async function tabsDrawn(page: Page): Promise<void> {
  if (inTabs()) await expect(page.getByRole("tablist", { name: "Tabs" })).toBeVisible();
}

// A tab keeps a history of its own, which the app's back and forward buttons step through.
async function go(page: Page, action: "back" | "forward"): Promise<void> {
  if (!inTabs()) {
    await (action === "back" ? page.goBack() : page.goForward());
    return;
  }
  await page.evaluate(`dispatchEvent(new CustomEvent("kaeso:shell", { detail: { type: "history", action: "${action}" } }))`);
}

const orgOf = (page: Page) => /\/orgs\/([^/]+)/.exec(new URL(page.url()).pathname)?.[1] ?? "";
const nav = (page: Page) => page.getByRole("navigation", { name: "Console" });
const heading = (page: Page, name: string) => page.getByRole("heading", { level: 1, name, exact: true });
const rows = (page: Page) =>
  page
    .getByRole("grid", { name: "Requests" })
    .getByRole("row")
    .filter({ hasNot: page.getByRole("columnheader"), has: page.locator("time") });

async function projectWithRequests(page: Page, org: string): Promise<string> {
  const headers = { origin: new URL(page.url()).origin };
  const api = `/platform/v1/orgs/${org}`;
  const listed = (await (await page.request.get(`${api}/projects`)).json()) as { data: { id: string; name: string }[] };
  const known = listed.data.find((p) => p.name === PROJECT)?.id;
  if (known) return known;
  const credentials = (await (await page.request.get(`${api}/credentials`)).json()) as { data: { provider: string }[] };
  if (!credentials.data.some((c) => c.provider === "openai")) {
    const res = await page.request.post(`${api}/credentials`, {
      headers,
      data: { provider: "openai", name: "Mock", secret: "sk-proj-mock-0000000000000000openai" },
    });
    expect(res.ok()).toBe(true);
  }
  const project = ((await (await page.request.post(`${api}/projects`, { headers, data: { name: PROJECT } })).json()) as { id: string }).id;
  const base = `${api}/projects/${project}`;
  expect((await page.request.post(`${base}/models/batch`, { headers, data: { provider: "openai", model_ids: ["gpt-6-sol"] } })).ok()).toBe(true);
  const key = (await (await page.request.post(`${base}/keys`, { headers, data: { name: "Walk key", access: "inference" } })).json()) as { secret: string };
  for (let i = 0; i < 3; i++) {
    const res = await page.request.post("/v1/chat/completions", {
      headers: { authorization: `Bearer ${key.secret}` },
      data: { model: "gpt-6-sol", messages: [{ role: "user", content: `Navigate ${i}` }] },
    });
    expect(res.status()).toBe(200);
  }
  await expect(async () => {
    const logs = (await (await page.request.get(`${base}/logs`)).json()) as { data: unknown[] };
    expect(logs.data.length).toBe(3);
  }).toPass({ timeout: 30_000 });
  return project;
}

async function secondOrg(page: Page): Promise<void> {
  const memberships = (await (await page.request.get("/platform/v1/me/memberships")).json()) as { data: { org_name: string }[] };
  if (memberships.data.some((m) => m.org_name === OTHER_ORG)) return;
  const res = await page.request.post("/platform/v1/me/orgs", { headers: { origin: new URL(page.url()).origin }, data: { name: OTHER_ORG } });
  expect(res.ok()).toBe(true);
}

// Every answer is in, and a skeleton's 150 ms delay would have passed since.
async function settled(page: Page): Promise<void> {
  await expect.poll(() => page.evaluate("window.kaesoNav.quietFrames")).toBeGreaterThan(20);
}

// One step: what it does, the page it lands on, and whether the sidebar is the app's own on both sides of it.
async function step(page: Page, act: () => Promise<void>, lands: Locator, { sameSidebar = true } = {}): Promise<Seen> {
  await page.evaluate(MARK);
  await act();
  await expect(lands).toBeVisible();
  await settled(page);
  const seen = (await page.evaluate(SEEN)) as Seen;
  expect(seen.frame, "the frame stayed mounted").toBe(true);
  if (sameSidebar) expect(seen.sidebar, "the sidebar stayed mounted").toBe(true);
  return seen;
}

test("moving around keeps the frame and the sidebar, and a page seen before opens without a skeleton", async ({ page }) => {
  await page.addInitScript({ content: WATCH });
  await signInAsOwner(page);
  const org = orgOf(page);
  const project = await projectWithRequests(page, org);
  await secondOrg(page);
  await drawTabs(page);
  await page.goto(`/orgs/${org}`);
  await expect(heading(page, "Overview")).toBeVisible();
  await tabsDrawn(page);
  await settled(page);
  const link = (href: string) => nav(page).locator(`a[href="${href}"]`);

  const firstVisits: [string, () => Promise<void>, Locator, { sameSidebar?: boolean }?][] = [
    ["analytics", () => nav(page).getByRole("link", { name: "Analytics", exact: true }).click(), heading(page, "Analytics")],
    ["the project", () => link(`/orgs/${org}/projects/${project}`).click(), nav(page).getByRole("group", { name: PROJECT })],
    ["its request logs", () => link(`/orgs/${org}/projects/${project}/logs`).click(), rows(page).nth(2)],
    [
      "a request",
      async () => {
        await rows(page).first().locator("time").first().click();
        await expect(page).toHaveURL(/[?&]log=/);
      },
      page.getByRole("dialog"),
    ],
    ["back from the request", () => go(page, "back"), heading(page, "Overview")],
    ["all projects", () => nav(page).getByRole("link", { name: "All projects" }).click(), heading(page, "Projects")],
    ["providers", () => nav(page).getByRole("link", { name: "Providers", exact: true }).click(), heading(page, "Providers")],
    [
      "settings",
      () => nav(page).getByRole("group", { name: "Administration" }).getByRole("link", { name: "Settings" }).click(),
      heading(page, "General"),
      { sameSidebar: false },
    ],
    ["members", () => page.getByRole("navigation").getByRole("link", { name: "Members", exact: true }).first().click(), heading(page, "Members")],
    ["back to the app", () => page.getByRole("link", { name: "Back to app" }).click(), heading(page, "Overview"), { sameSidebar: false }],
  ];
  for (const [, act, lands, options] of firstVisits) await step(page, act, lands, options);

  // Every answer now comes late, as over a slow network, so a page that asked before showing would show its skeleton.
  await page.route("**/platform/v1/**", async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 400));
    await route.fallback();
  });
  const returns: [string, () => Promise<void>, Locator][] = [
    ["its request logs again", () => link(`/orgs/${org}/projects/${project}/logs`).click(), rows(page).nth(2)],
    ["back", () => go(page, "back"), heading(page, "Overview")],
    ["forward", () => go(page, "forward"), rows(page).nth(2)],
    ["all projects again", () => nav(page).getByRole("link", { name: "All projects" }).click(), heading(page, "Projects")],
    ["analytics again", () => nav(page).getByRole("link", { name: "Analytics", exact: true }).click(), heading(page, "Analytics")],
    [
      "providers from the palette",
      async () => {
        await page.keyboard.press("ControlOrMeta+k");
        await page.keyboard.type("Providers");
        await page
          .getByRole("dialog", { name: /command/i })
          .getByRole("option", { name: /Providers/ })
          .first()
          .click();
      },
      heading(page, "Providers"),
    ],
  ];
  for (const [name, act, lands] of returns) {
    const seen = await step(page, act, lands);
    expect(seen.skeletonFrames, `${name}: frames with a skeleton`).toBe(0);
  }

  await step(
    page,
    async () => {
      await nav(page).getByRole("button", { name: OWNER.org }).click();
      await page
        .getByRole("menuitem", { name: OTHER_ORG })
        .or(page.getByRole("menuitemradio", { name: OTHER_ORG }))
        .first()
        .click();
    },
    nav(page).getByRole("button", { name: OTHER_ORG }),
  );
  const back = await step(
    page,
    async () => {
      await nav(page).getByRole("button", { name: OTHER_ORG }).click();
      await page
        .getByRole("menuitem", { name: OWNER.org })
        .or(page.getByRole("menuitemradio", { name: OWNER.org }))
        .first()
        .click();
    },
    nav(page).getByRole("button", { name: OWNER.org }),
  );
  expect(back.skeletonFrames, "the first organization again: frames with a skeleton").toBe(0);
});

test("Back and Forward return a page to where it was scrolled, and a new page opens at its top", async ({ page }) => {
  await page.addInitScript({ content: WATCH });
  await signInAsOwner(page);
  const org = orgOf(page);
  const project = await projectWithRequests(page, org);
  await page.setViewportSize({ width: 1440, height: 320 });
  await drawTabs(page);
  await page.goto(`/orgs/${org}/projects/${project}`);
  await expect(heading(page, "Overview")).toBeVisible();
  await tabsDrawn(page);
  // Before its answers are in, the overview is only as tall as its skeleton, and leaving it cancels them, so Back would
  // draw it loading again and the place scrolled to would be past its end.
  await expect(page.getByRole("list", { name: "Latest requests" }).getByRole("button").first()).toBeVisible();
  await settled(page);
  const body = page.locator("main [data-frame-body]").filter({ visible: true });
  const top = () => body.evaluate((el) => (el as unknown as { scrollTop: number }).scrollTop);
  await body.evaluate((el) => {
    const box = el as unknown as { scrollTop: number; scrollHeight: number };
    box.scrollTop = box.scrollHeight;
  });
  await expect.poll(top).toBeGreaterThan(0);
  const scrolled = await top();

  await nav(page).locator(`a[href="/orgs/${org}/projects/${project}/keys"]`).click();
  await expect(heading(page, "API keys")).toBeVisible();
  expect(await top()).toBe(0);
  await go(page, "back");
  await expect(heading(page, "Overview")).toBeVisible();
  await expect.poll(top).toBe(scrolled);
  await go(page, "forward");
  await expect(heading(page, "API keys")).toBeVisible();
  expect(await top()).toBe(0);
  await go(page, "back");
  await expect(heading(page, "Overview")).toBeVisible();
  await expect.poll(top).toBe(scrolled);
});

const LONG_NAME = "Northwind Laboratories for Applied Research and Developments";

// A phone the size of an iPhone 15: touch and a mobile viewport, without motion so a menu is measured where it rests.
async function onPhone(page: Page, locale = "en-US"): Promise<Page> {
  const browser = page.context().browser();
  if (!browser) throw new Error("no browser");
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    isMobile: true,
    reducedMotion: "reduce",
    locale,
    storageState: await page.context().storageState(),
  });
  return context.newPage();
}

async function boxOf(locator: Locator): Promise<{ x: number; y: number; width: number; height: number }> {
  const box = await locator.boundingBox();
  if (!box) throw new Error("not on screen");
  return box;
}

test("on a phone, the bar shows the organization at its left and opens the sidebar's menu from the foot of the screen", async ({ page }) => {
  await signInAsOwner(page);
  const org = orgOf(page);
  const memberships = (await (await page.request.get("/platform/v1/me/memberships")).json()) as { data: { org_id: string; org_name: string }[] };
  const name = memberships.data.find((m) => m.org_id === org)?.org_name ?? OWNER.org;
  const phone = await onPhone(page);
  await phone.goto(`/orgs/${org}/projects`);
  const bar = phone.locator("[data-phone-bar]");
  const switcher = bar.getByRole("button", { name, exact: true });
  const toggle = bar.getByRole("button", { name: "Open navigation" });
  await expect(switcher).toHaveAccessibleDescription("Switch or open settings");
  await expect(bar.getByRole("img")).toHaveCount(0);
  const [own, end] = [await boxOf(switcher), await boxOf(toggle)];
  expect(Math.round(end.x + end.width), "the navigation button's drawing, 8px inside it, ends on the 16px gutter").toBe(390 - 16 + 8);
  expect(Math.abs(own.y + own.height / 2 - (end.y + end.height / 2)), "both on one line").toBeLessThanOrEqual(1);
  const avatar = await boxOf(switcher.locator("span").first());
  expect(avatar.x, "the picture starts on the gutter").toBe(16);

  await switcher.tap();
  const menu = phone.getByRole("menu");
  await expect(menu.getByRole("menuitem", { name: "Organization settings" })).toBeVisible();
  await expect
    .poll(
      async () => {
        const at = await boxOf(menu);
        return [Math.round(at.x), Math.round(at.width), Math.round(at.y + at.height)];
      },
      { message: "the menu stands at the foot of the screen, from edge to edge" },
    )
    .toEqual([0, 390, 844]);
  await phone.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);

  await switcher.tap();
  await phone.getByRole("menu").getByRole("menuitem", { name: "Organization settings" }).tap();
  await expect(phone).toHaveURL(new RegExp(`/settings/orgs/${org}/general$`));
  await bar.getByRole("link", { name: "Back to app" }).tap();
  await expect(phone).toHaveURL(new RegExp(`/orgs/${org}$`));
  await expect(switcher).toBeVisible();
  await phone.context().close();
});

for (const [locale, description] of [
  ["en-US", "Switch or open settings"],
  ["de-DE", "Wechseln oder Einstellungen öffnen"],
  ["zh-CN", "切换或打开设置"],
] as const) {
  test(`on a phone in ${locale}, a long organization name ends in an ellipsis before the navigation button`, async ({ page }) => {
    await signInAsOwner(page);
    const org = orgOf(page);
    const phone = await onPhone(page, locale);
    await phone.route("**/platform/v1/auth/session", async (route) => {
      const response = await route.fetch();
      const who = (await response.json()) as { memberships: { org_id: string; org_name: string }[] };
      for (const m of who.memberships) if (m.org_id === org) m.org_name = LONG_NAME;
      await route.fulfill({ response, json: who });
    });
    await phone.goto(`/orgs/${org}/projects`);
    const bar = phone.locator("[data-phone-bar]");
    const switcher = bar.getByRole("button", { name: LONG_NAME, exact: true });
    await expect(switcher).toHaveAccessibleDescription(description);
    const text = switcher.getByText(LONG_NAME, { exact: true });
    await expect(text).toHaveCSS("text-overflow", "ellipsis");
    expect(await text.evaluate((el) => (el as unknown as { scrollWidth: number }).scrollWidth > (el as unknown as { clientWidth: number }).clientWidth)).toBe(
      true,
    );
    const [own, end, whole] = [await boxOf(switcher), await boxOf(bar.locator('button[aria-haspopup="dialog"]')), await boxOf(bar)];
    expect((await boxOf(switcher.locator("span").first())).x).toBe(16);
    expect(own.y + own.height, "one line, inside the bar").toBeLessThanOrEqual(whole.y + whole.height);
    expect(own.x + own.width, "the name stops 8px before the navigation button").toBeLessThanOrEqual(end.x - 8 + 0.5);
    expect(Math.round(end.x + end.width)).toBe(390 - 16 + 8);
    expect(await phone.evaluate("document.documentElement.scrollWidth")).toBeLessThanOrEqual(390);
    await phone.context().close();
  });
}
