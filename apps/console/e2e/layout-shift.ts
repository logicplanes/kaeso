import type { Browser, BrowserContext, Cookie, Page } from "@playwright/test";
import { expect, test, firstProjectOf, NEW_PASSWORD, OWNER } from "./support";

// The largest burst of shifts nobody asked for (web.dev's CLS: gaps under 1 s, at most 5 s), per page and width, every
// column header that moved or changed width after it was drawn, and every heading of a settings page that moved.
const MOST = 0.01;

const WIDTHS = {
  desktop: { viewport: { width: 1440, height: 900 } },
  phone: { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true },
};

// In-page code is a string: the e2e tsconfig has no DOM types.
const OBSERVE = `(() => {
  const shifts = (window.kaesoShifts = []);
  const describe = (node) => {
    const el = node && node.nodeType === 1 ? node : node && node.parentElement;
    if (!el) return "?";
    const text = (el.textContent || "").trim().replace(/\\s+/g, " ").slice(0, 60);
    return "<" + el.tagName.toLowerCase() + (el.getAttribute("aria-label") ? ' aria-label="' + el.getAttribute("aria-label") + '"' : "") + ">" + (text ? ' "' + text + '"' : "");
  };
  new PerformanceObserver((list) => {
    for (const e of list.getEntries()) {
      shifts.push({
        t: Math.round(e.startTime),
        value: e.value,
        sources: (e.sources || []).map((s) => describe(s.node) + " moved " + Math.round(s.currentRect.y - s.previousRect.y) + "px down, " + Math.round(s.currentRect.x - s.previousRect.x) + "px right"),
      });
    }
  }).observe({ type: "layout-shift", buffered: true });
  // A table's column headers are its sort buttons: each one's left edge and width when it's first drawn, and how far it
  // moved or changed since. Moving sideways isn't a layout shift, so CLS doesn't see it.
  const headers = (window.kaesoHeaders = {});
  const look = () => {
    for (const h of document.querySelectorAll("[role=columnheader]")) {
      const r = h.getBoundingClientRect();
      if (!r.width) continue;
      const grid = h.closest("[role=grid],[role=table]");
      const key = ((grid && grid.getAttribute("aria-label")) || "table") + " › " + (h.getAttribute("data-col") || (h.textContent || "").trim());
      const seen = headers[key];
      if (!seen) headers[key] = { x: Math.round(r.left), w: Math.round(r.width), moved: 0 };
      else seen.moved = Math.max(seen.moved, Math.abs(Math.round(r.left) - seen.x), Math.abs(Math.round(r.width) - seen.w));
    }
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
  // A settings page's headings: where each is first drawn, over rows still loading, and how far it moved since. The page
  // takes the place of its loading shape as new elements, so CLS doesn't see that either.
  const headings = (window.kaesoHeadings = {});
  const lookAtHeadings = () => {
    for (const h of document.querySelectorAll("[data-frame-body] section h2")) {
      if (!h.textContent) continue;
      const top = Math.round(h.getBoundingClientRect().top + window.scrollY);
      const seen = (headings[h.textContent] ??= { top, moved: 0 });
      seen.moved = Math.max(seen.moved, Math.abs(top - seen.top));
    }
    requestAnimationFrame(lookAtHeadings);
  };
  requestAnimationFrame(lookAtHeadings);
})()`;

type Shift = { t: number; value: number; sources: string[] };
// How far a column header may move or change width after it's drawn, in pixels.
const HEADER_MOST = 2;
// How far a settings page's heading may move: the fonts arrive late and may break three texts above it into another number of lines.
const HEADING_MOST = 60;
// An organization's Security page has more rows once single sign-on is connected, and which emails there are comes with the
// notification settings, so their loading shapes can't know either; Updates lists a history of any length.
const HEADINGS_MAY_MOVE = ["organization security", "notifications", "instance updates"];

function largestBurst(shifts: Shift[]): { value: number; shifts: Shift[] } {
  let best = { value: 0, shifts: [] as Shift[] };
  let window: Shift[] = [];
  for (const s of shifts) {
    const first = window[0];
    const last = window[window.length - 1];
    window = first && last && s.t - last.t < 1000 && s.t - first.t < 5000 ? [...window, s] : [s];
    const value = window.reduce((a, x) => a + x.value, 0);
    if (value > best.value) best = { value, shifts: window };
  }
  return best;
}

function pathHash(url: string): number {
  let h = 0;
  for (const c of new URL(url).pathname) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return h;
}

// A slow connection: every Platform API answer comes 300 to 1,500 ms late, in an order the request's path decides, and the
// fonts after the first frame; the CPU runs twice as slow (CI serves the console from Vite's dev server, module by module).
async function slowly(context: BrowserContext, page: Page): Promise<void> {
  await context.route("**/platform/v1/**", async (route) => {
    await new Promise((done) => setTimeout(done, 300 + (pathHash(route.request().url()) % 7) * 200));
    await route.continue();
  });
  await context.route(/\.woff2(\?|$)/, async (route) => {
    await new Promise((done) => setTimeout(done, 1500));
    await route.continue();
  });
  const cdp = await context.newCDPSession(page);
  await cdp.send("Emulation.setCPUThrottlingRate", { rate: 2 });
}

interface Owner {
  cookies: Cookie[];
  paths: Record<string, string>;
}

async function signInWithPages(browser: Browser): Promise<Owner> {
  const context = await browser.newContext();
  try {
    const page = await context.newPage();
    await page.goto("/sign-in");
    const origin = new URL(page.url()).origin;
    const headers = { origin };
    expect((await page.request.post("/platform/v1/auth/password", { headers, data: { email: OWNER.email, password: NEW_PASSWORD } })).ok()).toBe(true);
    const memberships = (await (await page.request.get("/platform/v1/me/memberships")).json()) as { data: { org_id: string; org_name: string }[] };
    const org = (memberships.data.find((m) => m.org_name === OWNER.org) ?? memberships.data[0])?.org_id ?? "";
    const project = await firstProjectOf(page, org);
    const api = `/platform/v1/orgs/${org}`;
    // Each CI part runs on a stack of its own, so this spec brings the provider key, model and requests its pages show.
    const credentials = (await (await page.request.get(`${api}/credentials`)).json()) as { data: { provider: string }[] };
    if (!credentials.data.some((c) => c.provider === "openai"))
      expect(
        (
          await page.request.post(`${api}/credentials`, { headers, data: { provider: "openai", name: "Mock", secret: "sk-proj-mock-0000000000000000openai" } })
        ).ok(),
      ).toBe(true);
    const models = (await (await page.request.get(`${api}/projects/${project}/models`)).json()) as { data: { model_id: string }[] };
    if (!models.data.some((m) => m.model_id === "gpt-5.4-mini"))
      expect((await page.request.post(`${api}/projects/${project}/models`, { headers, data: { provider: "openai", model_id: "gpt-5.4-mini" } })).ok()).toBe(
        true,
      );
    const created = await page.request.post(`${api}/projects/${project}/keys`, { headers, data: { name: "layout-shift", access: "inference" } });
    expect(created.ok()).toBe(true);
    const { secret } = (await created.json()) as { secret: string };
    for (const content of ["One", "Two", "Three [mock:error=server-error]"])
      await page.request.post("/v1/chat/completions", {
        headers: { authorization: `Bearer ${secret}` },
        data: { model: "gpt-5.4-mini", messages: [{ role: "user", content }] },
      });
    // Before the first request an overview says what is to do first: of an organization and a project with nothing in them, and of a
    // project where only the request is missing.
    const made = async (path: string, data: object) => {
      const answer = await page.request.post(path, { headers, data });
      expect(answer.ok(), path).toBe(true);
      return (await answer.json()) as { id: string };
    };
    const freshName = "Not used yet";
    const known = memberships.data.find((m) => m.org_name === freshName)?.org_id;
    const fresh = known ?? (await made("/platform/v1/me/orgs", { name: freshName })).id;
    const empty = (await made(`/platform/v1/orgs/${fresh}/projects`, { name: "Empty" })).id;
    const ready = (await made(`${api}/projects`, { name: "Ready" })).id;
    await made(`${api}/projects/${ready}/models`, { provider: "openai", model_id: "gpt-5.4-mini" });
    await made(`${api}/projects/${ready}/keys`, { name: "ready", access: "inference" });
    // What a link opens for somebody without an account.
    const shared = async (of: string, its: string) => {
      const at = `/platform/v1/orgs/${of}`;
      expect((await page.request.put(`${at}/security/shared-links`, { headers, data: { allow: "anyone", max_days: 90 } })).ok()).toBe(true);
      const link = { kind: "analytics", project: its, audience: "anyone", days: 30, show_costs: true, metric: "cost", expires_in_days: 30 };
      const answer = await page.request.post(`${at}/shared-links`, { headers, data: link });
      expect(answer.ok(), "a shared link").toBe(true);
      return new URL(((await answer.json()) as { url: string }).url).pathname;
    };
    const p = `/orgs/${org}/projects/${project}`;
    const paths = {
      "organization overview": `/orgs/${org}`,
      "project overview": p,
      "overview of an unused organization": `/orgs/${fresh}`,
      "overview of an empty project": `/orgs/${fresh}/projects/${empty}`,
      "overview of a project ready for its first request": `/orgs/${org}/projects/${ready}`,
      "analytics of an empty project": `/orgs/${fresh}/projects/${empty}/analytics`,
      analytics: `${p}/analytics`,
      "analytics by member": `${p}/analytics/members`,
      "analytics as a list": `${p}/analytics?view=list`,
      "organization analytics": `/orgs/${org}/analytics`,
      "shared page": await shared(org, project),
      "shared page of an empty project": await shared(fresh, empty),
      "request logs": `${p}/logs`,
      "API keys": `${p}/keys`,
      models: `${p}/models`,
      "model aliases": `${p}/models?tab=aliases`,
      limits: `${p}/limits`,
      tools: `${p}/tools`,
      "project members": `${p}/members`,
      "organization members": `/settings/orgs/${org}/members`,
      providers: `/orgs/${org}/providers`,
      projects: `/orgs/${org}/projects`,
      "organization logging": `/settings/orgs/${org}/logging`,
      "organization general": `/settings/orgs/${org}/general`,
      "organization security": `/settings/orgs/${org}/security`,
      "project settings": `${p}/settings`,
      "instance general": "/settings/instance/general",
      "instance system": "/settings/instance/system",
      "instance logging": "/settings/instance/logging",
      "instance updates": "/settings/instance/updates",
      profile: "/settings/account/profile",
      "account security": "/settings/account/security",
      notifications: "/settings/account/notifications",
      about: "/settings/about",
    };
    return { cookies: await context.cookies(), paths };
  } finally {
    await context.close();
  }
}

// Counts the page's open requests and when the last one started or ended.
function traffic(page: Page): { open: number; last: number } {
  const seen = { open: 0, last: Date.now() };
  page.on("request", () => ((seen.open += 1), (seen.last = Date.now())));
  page.on("requestfinished", () => ((seen.open -= 1), (seen.last = Date.now())));
  page.on("requestfailed", () => ((seen.open -= 1), (seen.last = Date.now())));
  return seen;
}

// Settled: no request open or started for a second, and nothing on the page says it is busy.
async function settled(page: Page, seen: { open: number; last: number }): Promise<void> {
  await expect
    .poll(async () => seen.open <= 0 && Date.now() - seen.last > 1000 && (await page.locator("[aria-busy=true]").count()) === 0, {
      timeout: 60_000,
      intervals: [250],
    })
    .toBe(true);
}

async function measure(
  browser: Browser,
  width: keyof typeof WIDTHS,
  path: string,
  cookies: Cookie[] = [],
): Promise<{ value: number; shifts: Shift[]; headers: string[]; headings: string[] }> {
  const context = await browser.newContext({ ...WIDTHS[width], reducedMotion: "no-preference" });
  try {
    await context.addCookies(cookies);
    await context.addInitScript(OBSERVE);
    const page = await context.newPage();
    await slowly(context, page);
    const seen = traffic(page);
    await page.goto(path);
    await settled(page, seen);
    await expect(page.getByRole("heading", { level: 1 }).first()).toBeVisible();
    const shifts = (await page.evaluate("window.kaesoShifts")) as Shift[];
    const headers = (await page.evaluate("window.kaesoHeaders")) as Record<string, { moved: number }>;
    const moved = Object.entries(headers)
      .filter(([, h]) => h.moved > HEADER_MOST)
      .map(([name, h]) => `column header ${name} moved ${h.moved}px`);
    const headings = Object.entries((await page.evaluate("window.kaesoHeadings")) as Record<string, { moved: number }>)
      .filter(([, h]) => h.moved > HEADING_MOST)
      .map(([name, h]) => `heading ${name} moved ${h.moved}px`);
    return { ...largestBurst(shifts), headers: moved, headings };
  } finally {
    await context.close();
  }
}

const report = (burst: { value: number; shifts: Shift[] }) => burst.shifts.map((s) => `${s.value.toFixed(4)} at ${s.t} ms: ${s.sources.join("; ")}`).join("\n");

// One width per spec file, so the CI parts can run them side by side.
export function pagesHoldStill(width: keyof typeof WIDTHS): void {
  test.use({ reducedMotion: "no-preference" });
  let owner: Owner = { cookies: [], paths: {} };
  test.beforeAll(async ({ browser }) => {
    owner = await signInWithPages(browser);
  });
  test(`pages hold still while they load slowly on a ${width}`, async ({ browser }) => {
    test.setTimeout(600_000);
    const failures: string[] = [];
    const signIn = await measure(browser, width, "/sign-in");
    if (signIn.value >= MOST) failures.push(`sign-in: ${signIn.value.toFixed(4)}\n${report(signIn)}`);
    for (const [name, path] of Object.entries(owner.paths)) {
      const burst = await measure(browser, width, path, owner.cookies);
      if (burst.value >= MOST) failures.push(`${name}: ${burst.value.toFixed(4)}\n${report(burst)}`);
      if (burst.headers.length) failures.push(`${name}: ${burst.headers.join("; ")}`);
      if (burst.headings.length && !HEADINGS_MAY_MOVE.includes(name)) failures.push(`${name}: ${burst.headings.join("; ")}`);
    }
    expect(failures, failures.join("\n\n")).toEqual([]);
  });
}
