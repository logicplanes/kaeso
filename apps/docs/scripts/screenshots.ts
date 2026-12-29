import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, type APIRequestContext, type Browser, type Page } from "@playwright/test";
import { LOCALES, type Locale } from "../src/i18n/locales.ts";

const CONSOLE = process.env.KAESO_CONSOLE_URL ?? "http://localhost:3000";
// The console writes its own address into the commands it shows, so the browser opens it under the pages' example address.
const ORIGIN = "https://kaeso.example.com";
const CONTENT = join(dirname(fileURLToPath(import.meta.url)), "../content");
// Under 1080px the sidebar's panel starts hidden, and a picture would show the narrow rail alone.
const VIEWPORT = { width: 1088, height: 712 };
const SCALE = 2;
const QUALITY = 0.86;
const THEMES = ["light", "dark"] as const;
const OWNER = { email: "owner@example.com", password: "correct horse battery staple" };
const PROJECT = "Checkout assistant";
const MEMBER = "Lin Park";
const MODEL = "Claude Sonnet 5.6";
const ALIAS = "sturdy";
const ASKED = "triage";
const SHARE = /^(Share|Teilen|分享)$/;
const BROWSER_LOCALES: Record<Locale, string> = { en: "en-US", de: "de-DE", "zh-CN": "zh-CN" };

type Theme = (typeof THEMES)[number];

interface Seeded {
  org: string;
  project: string;
  logged: { project: string; request: string };
  alias: string | undefined;
  member: string;
}

interface Shot {
  file: string;
  take(page: Page, seeded: Seeded): Promise<void>;
}

function api(request: APIRequestContext) {
  return async <T>(method: string, path: string, data?: unknown): Promise<T> => {
    const res = await request.fetch(`${CONSOLE}/platform/v1/${path}`, { method, headers: { origin: CONSOLE }, ...(data ? { data } : {}) });
    if (!res.ok()) throw new Error(`screenshots: ${method} ${path} answered ${res.status()} ${await res.text()}`);
    return (res.status() === 204 ? undefined : await res.json()) as T;
  };
}

type List<T> = { data: T[] };

async function seeded(request: APIRequestContext): Promise<Seeded> {
  const call = api(request);
  await call("POST", "auth/password", OWNER);
  const home = (await call<List<{ org_id: string; projects: { id: string; name: string }[] }>>("GET", "me/memberships")).data[0];
  const project = home?.projects.find((p) => p.name === PROJECT)?.id;
  if (!home || !project) throw new Error("screenshots: no seeded organization; run `pnpm stack:up` and `pnpm seed` first");
  const org = home.org_id;
  const base = `orgs/${org}/projects/${project}`;
  let logged: { project: string; request: string } | undefined;
  for (const p of home.projects) {
    // Asked through an alias, translated and streamed at a real reply's speed, so its route and its timing say something.
    const logs = await call<List<{ id: string; has_content: boolean; stream: boolean; alias?: string | null }>>(
      "GET",
      `orgs/${org}/projects/${p.id}/logs?limit=100&status=200&min_duration_ms=1500&alias=${ASKED}`,
    );
    const request = logs.data.find((l) => l.has_content && l.stream && l.alias === ASKED)?.id;
    if (request) logged = { project: p.id, request };
    if (logged) break;
  }
  if (!logged) throw new Error(`screenshots: no streamed request through ${ASKED} has its content logged`);
  const aliases = (await call<List<{ id: string; name: string }>>("GET", `${base}/aliases`)).data;
  const members = (await call<List<{ user: { id: string; name: string } }>>("GET", `orgs/${org}/members`)).data;
  const member = members.find((m) => m.user.name === MEMBER)?.user.id;
  if (!member) throw new Error(`screenshots: the seeded organization has no member named ${MEMBER}`);
  // An organization starts with links for its members only; the shared page is one anybody opens.
  await call("PUT", `orgs/${org}/security/shared-links`, { allow: "anyone", max_days: 90 });
  return { org, project, logged, alias: (aliases.find((a) => a.name === ALIAS) ?? aliases[0])?.id, member };
}

// A picture never shows a part that is still loading: a placeholder that stays fails the run.
async function settled(page: Page): Promise<void> {
  const drawn = () => page.waitForFunction(() => !document.querySelector("#boot, .animate-skeleton, [aria-busy='true']"), undefined, { timeout: 15_000 });
  await drawn();
  // An answer the console asked for early and didn't need counts as under way until somebody reads it; a copy, as the page may yet take it.
  await page.evaluate(() => {
    const early = (window as { kaesoEarly?: Map<string, { answer: Promise<Response> }> }).kaesoEarly;
    for (const { answer } of early?.values() ?? []) answer.then((r) => r.clone().arrayBuffer()).catch(() => undefined);
  });
  await page.waitForLoadState("networkidle");
  await drawn();
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

async function open(page: Page, path: string): Promise<void> {
  await page.goto(ORIGIN + path);
  await settled(page);
}

const project = (s: Seeded, page = "") => `/orgs/${s.org}/projects/${s.project}${page}`;
const shot = (file: string, path: (s: Seeded) => string, then?: (page: Page, s: Seeded) => Promise<void>): Shot => ({
  file,
  async take(page, s) {
    await open(page, path(s));
    await then?.(page, s);
  },
});

const SHOTS: Shot[] = [
  {
    file: "console/images/overview",
    async take(page, s) {
      await open(page, `/orgs/${s.org}`);
      // The whole board: as much higher than the other pictures as there is to scroll to.
      const more = await page.evaluate(() =>
        Math.max(
          0,
          ...[...document.querySelectorAll("main, main *")].map((e) =>
            /auto|scroll/.test(getComputedStyle(e).overflowY) ? e.scrollHeight - e.clientHeight : 0,
          ),
        ),
      );
      if (more) await page.setViewportSize({ ...VIEWPORT, height: VIEWPORT.height + more });
    },
  },
  shot(
    "console/images/command-palette",
    (s) => project(s),
    async (page, s) => {
      const opened = [
        ["key", "checkout-web", "keys"],
        ["model", MODEL, "models"],
        ["member", MEMBER, "members"],
        ["service-account", "checkout-worker", "service-accounts"],
      ].map(([kind, label, page]) => ({ kind, id: label, label, href: project(s, `/${page}`) }));
      await page.evaluate((recent) => localStorage.setItem("kaeso:recent", recent), JSON.stringify(opened));
      // Keys count from when the console's frame stands.
      await page.getByRole("navigation").first().waitFor();
      await page.keyboard.press("Meta+k");
      await page.getByRole("dialog").waitFor();
    },
  ),
  shot("console/images/analytics", (s) => project(s, "/analytics")),
  shot("console/images/request-logs", (s) => project(s, "/logs?range=30d")),
  shot(
    "console/images/request",
    (s) => `/orgs/${s.org}/projects/${s.logged.project}/logs?range=30d&log=${s.logged.request}`,
    async (page) => {
      await page.getByRole("dialog").waitFor();
    },
  ),
  shot("console/images/api-keys", (s) => project(s, "/keys")),
  shot("console/images/models", (s) => project(s, "/models")),
  shot("console/images/alias-route", (s) => project(s, `/models/aliases/${encodeURIComponent(s.alias ?? "")}`)),
  shot("console/images/limits", (s) => project(s, "/limits")),
  shot("console/images/members", (s) => `/settings/orgs/${s.org}/members`),
  shot(
    "console/images/view-as",
    (s) => `/settings/orgs/${s.org}/members?member=${s.member}`,
    async (page) => {
      await page
        .getByRole("dialog")
        .getByRole("button", { name: new RegExp(MEMBER) })
        .click();
      await page.getByRole("dialog").waitFor({ state: "detached" });
    },
  ),
  shot("console/images/project-settings", (s) => project(s, "/settings")),
  shot(
    "console/images/share-window",
    (s) => project(s, "/analytics"),
    async (page) => {
      await page.getByRole("button", { name: SHARE }).click();
      await page.getByRole("dialog").getByRole("switch").click();
      await page.locator(".shared-miniature h1").waitFor();
    },
  ),
  {
    file: "console/images/shared-page",
    async take(page, s) {
      const link = {
        kind: "analytics",
        title: "Northwind Labs usage",
        days: 30,
        show_costs: true,
        metric: "cost",
        audience: "anyone",
        expires_in_days: 30,
      };
      const call = api(page.context().request);
      const made = await call<{ link: { id: string }; url: string }>("POST", `orgs/${s.org}/shared-links`, link);
      await open(page, new URL(made.url).pathname);
      // The next picture's window lists the links there are.
      await call("DELETE", `orgs/${s.org}/shared-links/${made.link.id}`);
    },
  },
];

async function webp(browser: Browser, png: Buffer): Promise<Buffer> {
  const page = await browser.newPage();
  try {
    const data = await page.evaluate(
      async ([source, quality]) => {
        const image = new Image();
        image.src = source;
        await image.decode();
        const canvas = document.createElement("canvas");
        canvas.width = image.naturalWidth;
        canvas.height = image.naturalHeight;
        canvas.getContext("2d")?.drawImage(image, 0, 0);
        return canvas.toDataURL("image/webp", quality);
      },
      [`data:image/png;base64,${png.toString("base64")}`, QUALITY] as const,
    );
    return Buffer.from(data.slice(data.indexOf(",") + 1), "base64");
  } finally {
    await page.close();
  }
}

async function capture(browser: Browser, locale: Locale, theme: Theme, only: string): Promise<void> {
  const context = await browser.newContext({
    viewport: VIEWPORT,
    deviceScaleFactor: SCALE,
    colorScheme: theme,
    locale: BROWSER_LOCALES[locale],
    timezoneId: "UTC",
    reducedMotion: "reduce",
  });
  await context.addInitScript(
    ([language, look]) => {
      localStorage.setItem("kaeso:locale", language);
      localStorage.setItem("kaeso:theme", look);
      // What the pictures before this one opened would stand cut off at the sidebar's foot.
      localStorage.removeItem("kaeso:recent");
      Object.defineProperty(Navigator.prototype, "userAgentData", { get: () => ({ platform: "macOS" }) });
    },
    [locale, theme] as const,
  );
  const s = await seeded(context.request);
  const session = await context.cookies(CONSOLE);
  await context.addCookies(
    session.map(({ name, value, httpOnly, sameSite }) => ({ name, value, httpOnly, sameSite, secure: true, domain: new URL(ORIGIN).hostname, path: "/" })),
  );
  await context.route(`${ORIGIN}/**`, async (route) => {
    const request = route.request();
    const headers = { ...request.headers(), ...(request.headers().origin ? { origin: CONSOLE } : {}) };
    try {
      await route.fulfill({ response: await route.fetch({ url: CONSOLE + request.url().slice(ORIGIN.length), headers }) });
    } catch {
      await route.abort().catch(() => undefined);
    }
  });
  for (const { file, take } of SHOTS) {
    if (!file.includes(only)) continue;
    const page = await context.newPage();
    await take(page, s);
    await settled(page);
    const to = join(CONTENT, locale, `${file}${theme === "dark" ? ".dark" : ""}.webp`);
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, await webp(browser, await page.screenshot({ animations: "disabled", caret: "hide" })));
    console.log(to.slice(CONTENT.length + 1));
    await page.close();
  }
  await context.close();
}

const only = process.argv[2] ?? "";
const browser = await chromium.launch();
try {
  for (const locale of LOCALES) for (const theme of THEMES) await capture(browser, locale, theme, only);
} finally {
  await browser.close();
}
