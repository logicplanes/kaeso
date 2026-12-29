import type { Locator, Page, Route } from "@playwright/test";
import { atRest, stands } from "../../../packages/ui/test/stands";
import { expect, test, FIRST_PROJECT, OWNER, signInAsOwner } from "./support";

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
    // At once, not with the next frame: a test that asks before it would take a page for settled whose answers have just been asked for.
    nav.quietFrames = 0;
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

// WebKit cancels what a page still loads the moment another takes its place, and the page being left reports that as an error.
async function signIn(page: Page): Promise<void> {
  await signInAsOwner(page);
  await page.waitForLoadState("networkidle");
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

// One step: what it does and the page it lands on.
async function step(page: Page, act: () => Promise<void>, lands: Locator): Promise<Seen> {
  await page.evaluate(MARK);
  await act();
  await expect(lands).toBeVisible();
  await settled(page);
  const seen = (await page.evaluate(SEEN)) as Seen;
  expect(seen.frame, "the frame stayed mounted").toBe(true);
  expect(seen.sidebar, "the sidebar stayed mounted").toBe(true);
  return seen;
}

test("moving around keeps the frame and the sidebar, and a page seen before opens without a skeleton", async ({ page }) => {
  await page.addInitScript({ content: WATCH });
  await signIn(page);
  const org = orgOf(page);
  const project = await projectWithRequests(page, org);
  await secondOrg(page);
  // A page whose code is still on its way when the next load cuts it off is loaded anew by the router, across that load.
  await expect(heading(page, "Overview")).toBeVisible();
  await settled(page);
  await page.goto(`/orgs/${org}`);
  await expect(heading(page, "Overview")).toBeVisible();
  await settled(page);
  const link = (href: string) => nav(page).locator(`[data-sidebar-panel] a[href="${href}"]`);

  const firstVisits: [string, () => Promise<void>, Locator][] = [
    ["analytics", () => nav(page).getByRole("link", { name: "Analytics", exact: true }).click(), heading(page, "Analytics")],
    ["the project", () => link(`/orgs/${org}/projects/${project}`).click(), nav(page).getByRole("button", { name: PROJECT })],
    ["its request logs", () => link(`/orgs/${org}/projects/${project}/logs`).click(), rows(page).nth(2)],
    [
      "a request",
      async () => {
        await rows(page).first().locator("time").first().click();
        await expect(page).toHaveURL(/[?&]log=/);
      },
      page.getByRole("dialog"),
    ],
    ["back from the request", async () => void (await page.goBack()), heading(page, "Overview")],
    // An area opens where it was left.
    ["home", () => nav(page).getByRole("link", { name: "Home", exact: true }).click(), heading(page, "Analytics")],
    ["all projects", () => nav(page).getByRole("link", { name: "All projects" }).click(), heading(page, "Projects")],
    ["providers", () => nav(page).getByRole("link", { name: "Providers", exact: true }).click(), heading(page, "Providers")],
    ["settings", () => nav(page).getByRole("link", { name: "Settings", exact: true }).click(), heading(page, "Profile")],
    ["members", () => page.getByRole("navigation").getByRole("link", { name: "Members", exact: true }).first().click(), heading(page, "Members")],
    ["the project again", () => page.getByRole("navigation").getByRole("link", { name: "Project", exact: true }).click(), heading(page, "Overview")],
    [
      "members from the pages the pointer brings over the page",
      async () => {
        await page.keyboard.press("[");
        await nav(page).getByRole("link", { name: "Settings", exact: true }).hover();
        await page.locator(`[data-panel-over] a[href="/settings/orgs/${org}/members"]`).click();
      },
      heading(page, "Members"),
    ],
    [
      "the project with its pages shown",
      async () => {
        await page.keyboard.press("[");
        await page.getByRole("navigation").getByRole("link", { name: "Project", exact: true }).click();
      },
      heading(page, "Overview"),
    ],
  ];
  for (const [, act, lands] of firstVisits) await step(page, act, lands);

  // Every answer now comes late, as over a slow network, so a page that asked before showing would show its skeleton.
  await page.route("**/platform/v1/**", async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 400));
    await route.fallback();
  });
  const returns: [string, () => Promise<void>, Locator][] = [
    ["its request logs again", () => link(`/orgs/${org}/projects/${project}/logs`).click(), rows(page).nth(2)],
    ["back", async () => void (await page.goBack()), heading(page, "Overview")],
    ["forward", async () => void (await page.goForward()), rows(page).nth(2)],
    ["home again", () => nav(page).getByRole("link", { name: "Home", exact: true }).click(), heading(page, "Providers")],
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
  await signIn(page);
  const org = orgOf(page);
  const project = await projectWithRequests(page, org);
  await page.setViewportSize({ width: 1440, height: 320 });
  await page.goto(`/orgs/${org}/projects/${project}`);
  await expect(heading(page, "Overview")).toBeVisible();
  // Before its answers are in, the overview is only as tall as its skeleton, and leaving it cancels them, so Back would
  // draw it loading again and the place scrolled to would be past its end.
  await expect(page.getByRole("list", { name: "Latest requests" }).getByRole("link").first()).toBeVisible();
  await settled(page);
  const body = page.locator("main [data-frame-body]");
  const top = () => body.evaluate((el) => (el as unknown as { scrollTop: number }).scrollTop);
  await body.evaluate((el) => {
    const box = el as unknown as { scrollTop: number; scrollHeight: number };
    box.scrollTop = box.scrollHeight;
  });
  await expect.poll(top).toBeGreaterThan(0);
  const scrolled = await top();

  // The page's shape has its name too, and while it stands the page left is still there, hidden.
  const arrived = async (name: string) => {
    await expect(heading(page, name)).toBeVisible();
    await expect(page.locator("main [data-bars-at-once]")).toHaveCount(0);
  };
  await nav(page).locator(`a[href="/orgs/${org}/projects/${project}/keys"]`).click();
  await arrived("API keys");
  expect(await top()).toBe(0);
  await page.goBack();
  await arrived("Overview");
  await expect.poll(top).toBe(scrolled);
  await page.goForward();
  await arrived("API keys");
  expect(await top()).toBe(0);
  await page.goBack();
  await arrived("Overview");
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

test("every window with a mouse has the sidebar's rail, and the panel comes over the page of a small one", async ({ page }) => {
  await signIn(page);
  const org = orgOf(page);
  await page.goto(`/orgs/${org}/projects`);
  const name = page.getByRole("heading", { level: 1, name: "Projects" });
  const rail = page.locator("[data-sidebar-rail]");
  const panel = page.locator("[data-sidebar-panel]");
  for (const [width, height] of [
    [1440, 900],
    [1024, 768],
    [959, 700],
    [700, 700],
    [639, 479],
    [480, 400],
  ] as const) {
    await page.setViewportSize({ width, height });
    await expect(name).toBeVisible();
    expect(await boxOf(rail), `the rail at ${width}px`).toMatchObject({ x: 0, width: 52 });
    expect((await boxOf(page.locator("[data-page-bar]"))).height, `the header at ${width}px`).toBe(52);
    await expect(page.locator("[data-phone-nav], [data-nav-sheet]")).toHaveCount(0);
  }

  await page.setViewportSize({ width: 700, height: 700 });
  const main = await boxOf(page.locator("[data-sidebar-follows]"));
  await page.keyboard.press("[");
  await expect(panel).toHaveAttribute("data-panel-over");
  expect(await boxOf(page.locator("[data-sidebar-follows]")), "the page stays where it is").toEqual(main);
  await page.keyboard.press("Escape");
  await expect(panel).not.toHaveAttribute("data-panel-over");
  const button = page.getByRole("button", { name: "Expand sidebar" });
  await button.click();
  await expect(panel).toHaveAttribute("data-panel-over");
  await page.keyboard.press("Escape");
  await expect(button).toBeFocused();
  // One press, one layer: the palette over the panel goes first.
  await button.click();
  await page.keyboard.press("ControlOrMeta+k");
  const palette = page.getByRole("dialog");
  await expect(palette).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(palette).toHaveCount(0);
  await expect(panel).toHaveAttribute("data-panel-over");
  await page.keyboard.press("Escape");
  await expect(panel).not.toHaveAttribute("data-panel-over");
  // The pointer still rests where it pressed, on the button that opens the panel for whoever rests on it. Nobody moved it.
  await page.waitForTimeout(1000);
  await expect(panel).not.toHaveAttribute("data-panel-over");
  await button.click();
  await panel.getByRole("link", { name: "Providers" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Providers" })).toBeVisible();
  await expect(panel).not.toHaveAttribute("data-panel-over");
  await page.setViewportSize({ width: 1440, height: 900 });
  await expect(panel).not.toHaveAttribute("data-panel-hidden");
});

test("in a small window with a mouse, a dialog stands in the middle and a sheet comes from the right and leaves the rail free", async ({ page }) => {
  await signIn(page);
  const project = `/orgs/${orgOf(page)}/projects/${await projectWithRequests(page, orgOf(page))}`;
  for (const width of [900, 700, 600, 480]) {
    await page.setViewportSize({ width, height: 800 });
    await page.goto(`${project}/keys?create=true`);
    const dialog = page.getByRole("dialog", { name: "Create key" });
    await stands(dialog);
    const box = await boxOf(dialog);
    expect(Math.abs(box.x + box.width / 2 - width / 2), `the dialog at ${width}px is centred`).toBeLessThanOrEqual(1);
    expect(box.x, `the dialog at ${width}px has a margin`).toBeGreaterThanOrEqual(8);
    expect(box.y + box.height, `the dialog at ${width}px isn't at the foot`).toBeLessThan(780);
    const grip = await page.evaluate<string>(`getComputedStyle(document.querySelector("[data-dialog-header]"), "::before").content`);
    expect(grip, `the dialog at ${width}px has no grip to drag it by`).toBe("none");

    await page.goto(`${project}/logs`);
    // An entry, not one of the rows of bars that stand there while the log loads.
    await page.locator("main [role=grid] [role=row][data-row-index]").last().click();
    const sheet = page.locator("[data-side=right][role=dialog]");
    await stands(sheet);
    const [at, rail] = [await boxOf(sheet), await boxOf(page.locator("[data-sidebar-rail]"))];
    expect(at.x, `the sheet at ${width}px starts beside the rail`).toBeGreaterThanOrEqual(rail.x + rail.width);
    expect(at.x + at.width).toBe(width - 8);
  }
});

test("on a tablet held upright, the first press on an area shows its pages, the next one opens it, and one beside them only closes them", async ({ page }) => {
  await signIn(page);
  const org = orgOf(page);
  const browser = page.context().browser();
  if (!browser) throw new Error("no browser");
  const context = await browser.newContext({
    viewport: { width: 820, height: 1180 },
    hasTouch: true,
    isMobile: true,
    reducedMotion: "reduce",
    storageState: await page.context().storageState(),
  });
  const tablet = await context.newPage();
  await tablet.goto(`/orgs/${org}/projects`);
  await expect(tablet.getByRole("heading", { level: 1, name: "Projects" })).toBeVisible();
  const panel = tablet.locator("[data-sidebar-panel]");
  const settings = tablet.locator("[data-sidebar-rail] [data-area=settings]");
  expect(await boxOf(settings)).toMatchObject({ width: 44, height: 44 });
  // The part of the sidebar that listens to the page arrives once the page is idle.
  await tablet.waitForLoadState("networkidle");
  await settings.tap();
  await expect(panel).toHaveAttribute("data-panel-over");
  await expect(tablet).toHaveURL(/\/projects$/);
  await tablet.touchscreen.tap(760, 1100);
  await expect(panel).not.toHaveAttribute("data-panel-over");
  await expect(tablet).toHaveURL(/\/projects$/);
  await settings.tap();
  await expect(panel).toHaveAttribute("data-panel-over");
  await settings.tap();
  await expect(tablet).toHaveURL(/\/settings\//);
  await expect(panel).not.toHaveAttribute("data-panel-over");
  await context.close();
});

for (const [where, options, bring] of [
  ["on a tablet held sideways", { viewport: { width: 1180, height: 820 }, hasTouch: true, isMobile: true }, "tap"],
  ["in a small window with a mouse", { viewport: { width: 700, height: 800 } }, "["],
] as const)
  test(`${where}, choosing a project closes the panel over the page together with the page, and closing the list only closes the list`, async ({ page }) => {
    await signIn(page);
    const org = orgOf(page);
    const project = await projectWithRequests(page, org);
    const browser = page.context().browser();
    if (!browser) throw new Error("no browser");
    const context = await browser.newContext({ ...options, reducedMotion: "reduce", storageState: await page.context().storageState() });
    await context.addInitScript({ content: `if (location.protocol !== "about:") localStorage.setItem("kaeso:kaeso:sidebar:collapsed", "true")` });
    const tab = await context.newPage();
    await tab.goto(`/orgs/${org}/projects`);
    await expect(tab.getByRole("heading", { level: 1, name: "Projects" })).toBeVisible();
    await tab.waitForLoadState("networkidle");
    const panel = tab.locator("[data-sidebar-panel]");
    const press = (l: Locator) => (bring === "tap" ? l.tap() : l.click());
    if (bring === "tap") await tab.locator("[data-sidebar-rail] [data-area=project]").tap();
    else {
      await tab.goto(`/orgs/${org}/projects/${project}/keys`);
      await expect(tab.getByRole("heading", { level: 1, name: "API keys" })).toBeVisible();
      await tab.waitForLoadState("networkidle");
      await tab.keyboard.press("[");
    }
    await expect(panel).toHaveAttribute("data-panel-over");
    const name = panel.locator("[data-sidebar-head] button[aria-haspopup=dialog]");
    const list = tab.getByRole("option");

    await press(name);
    await expect(list.first()).toBeVisible();
    await tab.keyboard.press("Escape");
    await expect(list).toHaveCount(0);
    await expect(panel).toHaveAttribute("data-panel-over");
    const before = tab.url();
    await press(name);
    await expect(list.first()).toBeVisible();
    const { width, height } = options.viewport;
    if (bring === "tap") await tab.touchscreen.tap(width - 200, 200);
    else await tab.mouse.click(width - 20, height - 20);
    await expect(list).toHaveCount(0);
    await expect(panel).toHaveAttribute("data-panel-over");
    expect(tab.url(), "a press beside the list opens nothing under it").toBe(before);

    // At each frame: whether the last page is there, and whether the panel lies over it.
    await tab.evaluate(`(() => {
      const last = document.querySelector("main h1").closest("header");
      window.mixed = 0;
      const look = () => {
        window.mixed += Number(last.isConnected !== !!document.querySelector("[data-panel-over]"));
        requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    })()`);
    await press(name);
    await press(list.filter({ hasText: bring === "tap" ? PROJECT : FIRST_PROJECT }).first());
    await expect(panel).not.toHaveAttribute("data-panel-over");
    await expect(tab).toHaveURL(new RegExp(bring === "tap" ? `/projects/${project}$` : "/keys$"));
    expect(tab.url()).not.toBe(before);
    expect(await tab.evaluate("window.mixed"), "frames with the panel gone and the last page there, or the other way round").toBe(0);
    await context.close();
  });

test("on a phone, one bar of 48px holds the menu button, the page's name over where it is, a settings page's alone, and stays while the tabs scroll away", async ({ page }) => {
  await signIn(page);
  const org = orgOf(page);
  const memberships = (await (await page.request.get("/platform/v1/me/memberships")).json()) as { data: { org_id: string; org_name: string }[] };
  const name = memberships.data.find((m) => m.org_id === org)?.org_name ?? OWNER.org;
  const phone = await onPhone(page);
  await phone.goto(`/orgs/${org}/projects`);
  const bar = phone.locator("[data-page-bar]");
  await expect(bar.getByRole("heading", { level: 1, name: "Projects" })).toBeVisible();
  await expect(bar.getByText(name, { exact: true })).toBeVisible();
  await expect(phone.locator("[data-phone-bar]"), "the frame's own bar makes room for it").toBeHidden();
  const toggle = bar.getByRole("button", { name: "Open navigation" });
  const [whole, button] = [await boxOf(bar), await boxOf(toggle)];
  expect([whole.y, whole.height]).toEqual([0, 48]);
  expect([button.x + button.width / 2, button.y + button.height / 2], "its drawing on the 16px gutter, in the middle of the bar").toEqual([24, 24]);

  const tabs = phone.locator("main").getByRole("tablist");
  expect((await boxOf(tabs)).y, "8px under the bar").toBeGreaterThanOrEqual(48);
  await expect(phone.locator("main [data-frame-body]").getByRole("tablist"), "they scroll away with the page").toBeVisible();

  await toggle.tap();
  const sheet = phone.getByRole("dialog", { name: "Navigation" });
  await expect(sheet).toBeVisible();
  // Behind the open sheet the page is hidden from the accessibility tree, and from a search by role.
  await expect(bar.locator("[data-sidebar-expand]")).toHaveAttribute("aria-expanded", "true");
  await phone.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
  await expect(toggle).toBeFocused();

  await phone.goto("/settings/account/profile");
  await expect(bar.getByRole("heading", { level: 1, name: "Profile" })).toBeVisible();
  await expect(bar.getByText("Account", { exact: true }), "a settings page's name stands alone").toHaveCount(0);
  expect((await boxOf(bar)).height).toBe(48);
  await phone.context().close();
});

test("the settings' list shows the open page from its first frame, and stands still while pages are chosen in it", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 520 });
  await signIn(page);
  const org = orgOf(page);
  await page.goto(`/orgs/${org}/projects`);
  await expect(heading(page, "Projects")).toBeVisible();
  // At each frame: how far the list is scrolled, once it is there with the open page's row.
  await page.evaluate(`(() => {
    const seen = (window.listPlaces = []);
    const look = () => {
      const list = document.querySelector("nav[aria-label=Settings] [data-sidebar-list]");
      const row = list && list.querySelector("[aria-current=page]");
      if (row) {
        const [box, own] = [list.getBoundingClientRect(), row.getBoundingClientRect()];
        seen.push({ at: list.scrollTop, inView: own.top >= box.top && own.bottom <= box.bottom });
      }
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  })()`);
  const places = () => page.evaluate<{ at: number; inView: boolean }[]>("window.listPlaces");
  await page.keyboard.press("ControlOrMeta+k");
  await page.getByRole("dialog").getByRole("combobox").fill("instance updates");
  await page
    .getByRole("option", { name: /^Updates/ })
    .first()
    .click();
  await expect(heading(page, "Updates")).toBeVisible();
  // The heading can stand before the next frame is drawn; a few more show that nothing moves later either.
  await expect.poll(async () => (await places()).length).toBeGreaterThan(10);
  const arrived = await places();
  expect(arrived.filter((p) => !p.inView)).toEqual([]);
  expect(new Set(arrived.map((p) => p.at)).size, "it never moved after it was first seen").toBe(1);
  expect(arrived.at(-1)?.at).toBeGreaterThan(0);

  // Also a row that the list's lower edge cuts.
  const list = page.locator("nav[aria-label=Settings] [data-sidebar-list]");
  const scrolled = () => list.evaluate((l) => (l as unknown as { scrollTop: number }).scrollTop);
  const row = list.locator(`a[href="/settings/orgs/${org}/logging"]`);
  const [whole, view] = [await boxOf(row), await boxOf(list)];
  await list.evaluate((l, by) => void ((l as unknown as { scrollTop: number }).scrollTop += by), Math.round(whole.y - view.y - view.height) + 20);
  const cut = await boxOf(row);
  expect(cut.y + cut.height, "the edge cuts the row").toBeGreaterThan(view.y + view.height);
  const before = await scrolled();
  expect(before).toBeGreaterThan(0);
  await page.mouse.click(cut.x + 40, cut.y + 6);
  await expect(heading(page, "Logging")).toBeVisible();
  await expect(row).toHaveAttribute("aria-current", "page");
  expect(await scrolled()).toBe(before);
  await list.locator(`a[href="/settings/orgs/${org}/shared-links"]`).click();
  await expect(heading(page, "Shared links")).toBeVisible();
  expect(await scrolled()).toBe(before);
});

test("on a phone, back closes what is open before it leaves, also on the first page of a visit, and returns to a list's place", async ({ page }) => {
  await signIn(page);
  const org = orgOf(page);
  const phone = await onPhone(page);
  await phone.goto(`/settings/orgs/${org}/audit-log`);
  await phone.locator("[data-page-bar]").getByRole("button", { name: "Open navigation" }).waitFor();
  await phone
    .locator("main")
    .getByRole("button", { name: /filter/i })
    .first()
    .tap();
  const layer = phone.locator("[data-phone-layer][data-open]");
  await expect(layer).toHaveCount(1);
  await expect.poll(() => phone.evaluate("history.state?.held")).toBe(true);
  await phone.evaluate("history.back()");
  await expect(layer).toHaveCount(0);
  await expect(phone).toHaveURL(new RegExp(`/settings/orgs/${org}/audit-log`));
  await phone.context().close();
});

// Both in one look, and again until the line is laid out: WebKit answers for the style before that, with a width of 0.
async function cutShort(text: Locator): Promise<void> {
  const cut = () =>
    text.evaluate((el) => {
      const { clientWidth, scrollWidth } = el as unknown as { clientWidth: number; scrollWidth: number };
      return clientWidth > 0 && scrollWidth > clientWidth;
    });
  await expect.poll(cut, "the name is longer than its place").toBe(true);
}

for (const locale of ["en-US", "de-DE", "zh-CN"] as const) {
  test(`on a phone in ${locale}, a long organization name ends in an ellipsis inside the bar`, async ({ page }) => {
    await signIn(page);
    const org = orgOf(page);
    const phone = await onPhone(page, locale);
    await phone.route("**/platform/v1/auth/session", async (route) => {
      const response = await route.fetch();
      const who = (await response.json()) as { memberships: { org_id: string; org_name: string }[] };
      for (const m of who.memberships) if (m.org_id === org) m.org_name = LONG_NAME;
      await route.fulfill({ response, json: who });
    });
    await phone.goto(`/orgs/${org}/projects`);
    const bar = phone.locator("[data-page-bar]");
    const text = bar.getByText(LONG_NAME, { exact: true });
    await expect(text).toHaveCSS("text-overflow", "ellipsis");
    await cutShort(text);
    expect((await boxOf(bar)).height).toBe(48);
    expect(await phone.evaluate("document.documentElement.scrollWidth")).toBeLessThanOrEqual(390);
    await phone.context().close();
  });
}

const phoneMenu = (phone: Page) => phone.getByRole("dialog", { name: "Navigation" });
const middleOf = ({ x, y, width, height }: { x: number; y: number; width: number; height: number }) => [Math.round(x + width / 2), Math.round(y + height / 2)];

test("on a phone, the page's own button opens a menu that fills the screen, and what closes it stands in the same place", async ({ page }) => {
  await signIn(page);
  const org = orgOf(page);
  const phone = await onPhone(page);
  await phone.goto(`/orgs/${org}/projects`);
  const toggle = phone.getByRole("main").getByRole("button", { name: "Open navigation" });
  const opener = middleOf(await boxOf(toggle));
  await toggle.tap();
  const menu = phoneMenu(phone);
  await expect(menu).toBeVisible();
  await expect.poll(() => boxOf(menu)).toEqual({ x: 0, y: 0, width: 390, height: 844 });
  expect(middleOf(await boxOf(menu.getByRole("button", { name: "Close navigation" })))).toEqual(opener);

  await menu.getByRole("button", { name: "Settings" }).tap();
  await expect(phone, "an area changes the pages, not the page").toHaveURL(new RegExp(`/orgs/${org}/projects$`));
  await menu.getByRole("link", { name: "Webhooks" }).tap();
  await expect(phone).toHaveURL(new RegExp(`/settings/orgs/${org}/webhooks$`));
  await expect(menu).toBeHidden();

  await toggle.tap();
  await expect(menu).toBeVisible();
  await phone.goBack();
  await expect(menu).toBeHidden();
  await expect(phone, "Back closes the menu and stays on the page").toHaveURL(new RegExp(`/settings/orgs/${org}/webhooks$`));
  await phone.context().close();
});

// From a press on, at each frame: where the menu and the page behind it stand, and what still moves in one of them. The
// pressed control gives way under the finger by itself, and a shape's bars wait for their turn.
const FRAMES = `(() => {
  const seen = (window.menuFrames = []);
  addEventListener("click", ({ target }) => {
    const pressed = target.closest("a, button");
    const look = () => {
      const menu = document.querySelector("[data-nav-sheet]");
      const at = menu.getBoundingClientRect();
      const page = document.querySelector("[data-app-frame] > main");
      seen.push({
        menu: at.right <= 0 ? "gone" : at.left === 0 && at.width === innerWidth && getComputedStyle(menu).opacity === "1" ? "whole" : "on its way",
        behind: page.getBoundingClientRect().left,
        moving: document.getAnimations().filter((a) => {
          const el = a.effect.target;
          return a.playState === "running" && !pressed.contains(el) && !el.closest(".animate-skeleton") && (menu.contains(el) || page.contains(el));
        }).length,
        name: document.querySelector("main h1")?.textContent,
      });
      if (seen.length < 30) requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  }, { capture: true, once: true });
})()`;
type MenuFrame = { menu: string; behind: number; moving: number; name: string };

test("on a phone, the menu is whole in the frame after the tap and gone in the one after a press, and nothing moves in it or behind it", async ({ page }) => {
  await signIn(page);
  const org = orgOf(page);
  const phone = await onPhone(page);
  await phone.emulateMedia({ reducedMotion: "no-preference" });
  await phone.goto(`/orgs/${org}/projects`);
  const toggle = phone.getByRole("main").getByRole("button", { name: "Open navigation" });
  const menu = phoneMenu(phone);
  const framesOf = async (press: () => Promise<void>): Promise<MenuFrame[]> => {
    await phone.evaluate(FRAMES);
    await press();
    await expect.poll(() => phone.evaluate("window.menuFrames.length")).toBe(30);
    return (await phone.evaluate("window.menuFrames")) as MenuFrame[];
  };
  const still = (menuIs: string) => ({ menu: menuIs, behind: 0, moving: 0 });
  // Built before it is asked for, as it is wherever a page stands for a moment.
  await phone.locator("[data-nav-sheet][data-waiting]").waitFor({ state: "attached" });
  await phone.waitForLoadState("networkidle");
  await atRest(phone);

  for (const frame of await framesOf(() => toggle.tap())) expect(frame).toMatchObject(still("whole"));
  for (const frame of await framesOf(() => menu.getByRole("button", { name: "Settings" }).tap())) expect(frame).toMatchObject(still("whole"));
  for (const frame of await framesOf(() => menu.getByRole("button", { name: "Close navigation" }).tap())) expect(frame).toMatchObject(still("gone"));

  await toggle.tap();
  await menu.getByRole("button", { name: "Settings" }).tap();
  const held: Route[] = [];
  let released = false;
  await phone.route(/\?tsr-split=|\/webhooks/, async (route) => {
    if (released) await route.continue();
    else held.push(route);
  });
  await atRest(phone);
  for (const frame of await framesOf(() => menu.getByRole("link", { name: "Webhooks" }).tap()))
    expect(frame).toMatchObject({ ...still("gone"), name: "Webhooks" });
  released = true;
  await Promise.all(held.map((route) => route.continue()));
  await expect(
    phone
      .getByRole("main")
      .getByRole("button", { name: /webhook/i })
      .first(),
  ).toBeVisible();
  await phone.context().close();
});

for (const [locale, navigation, open] of [
  ["en-US", "Navigation", "Open navigation"],
  ["de-DE", "Navigation", "Navigation öffnen"],
  ["zh-CN", "导航", "打开导航"],
] as const) {
  test(`on a phone in ${locale}, a long organization name ends in an ellipsis and every area's word fits`, async ({ page }) => {
    await signIn(page);
    const org = orgOf(page);
    const phone = await onPhone(page, locale);
    await phone.route("**/platform/v1/me/memberships", async (route) => {
      const response = await route.fetch();
      const own = (await response.json()) as { data: { org_id: string; org_name: string }[] };
      for (const m of own.data) if (m.org_id === org) m.org_name = LONG_NAME;
      await route.fulfill({ response, json: own });
    });
    await phone.goto(`/orgs/${org}/projects`);
    await phone.getByRole("main").getByRole("button", { name: open }).tap();
    const menu = phone.getByRole("dialog", { name: navigation });
    const name = menu.locator("header").getByText(LONG_NAME, { exact: true });
    await expect(name).toHaveCSS("text-overflow", "ellipsis");
    await cutShort(name);
    const place = await boxOf(name);
    expect(place.x + place.width).toBeLessThanOrEqual(390 - 16);
    await expect(menu.locator("[data-phone-nav-areas]")).not.toHaveAttribute("data-pictures-only");
    expect(await phone.evaluate("document.documentElement.scrollWidth")).toBeLessThanOrEqual(390);
    await phone.context().close();
  });
}
