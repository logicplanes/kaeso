// The pages of a console, with a gateway of another release behind them: which can't be drawn with its answers.
import { createRequire } from "node:module";

const project = (org, id) => `/orgs/${org}/projects/${id}`;

/** One page of each kind, with what the project of `side-by-side.mjs` holds. */
export const pagesOf = ({ org, project: id }) => [
  `/orgs/${org}`,
  `/orgs/${org}/analytics`,
  `/orgs/${org}/analytics?period=today&view=list`,
  `/orgs/${org}/providers`,
  ...["", "/analytics", "/logs", "/keys", "/models", "/limits", "/members", "/playground", "/tools", "/settings"].map((page) => project(org, id) + page),
  ...["profile", "keys", "memberships", "notifications", "security", "sessions"].map((page) => `/settings/account/${page}`),
  ...["general", "members", "limits", "guardrails", "logging", "platform-keys", "webhooks", "shared-links", "security", "audit-log"].map(
    (page) => `/settings/orgs/${org}/${page}`,
  ),
  ...["general", "users", "orgs", "logging", "system", "updates", "audit-log"].map((page) => `/settings/instance/${page}`),
  "/settings/about",
];

// What an answer the page didn't expect ends in. A question the gateway doesn't know yet is no fault: the page says so in its place.
const FAULT = /^(?:TypeError|RangeError|ReferenceError|SyntaxError|Error)\b/;
const REFUSED = "Failed to load resource";
/** What the console's route-error.tsx writes. */
export const BROKEN = "This page couldn't load";

export async function startBrowser() {
  const { chromium } = createRequire(new URL("../../apps/console/package.json", import.meta.url))("@playwright/test");
  return chromium.launch();
}

/**
 * Opens every page at `origin`, whose files come from `files` and whose answers from `gateway`, both `http://` addresses, as the
 * person whose cookie it is. Returns what went wrong, a line for each page.
 */
export async function brokenPages(chromium, { origin, files, gateway, cookie, pages }) {
  const context = await chromium.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", reducedMotion: "reduce" });
  await context.route("**/*", async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    if (url.origin !== origin) return route.abort();
    const behind = url.pathname.startsWith("/platform/") ? gateway : files;
    const response = await fetch(behind + url.pathname + url.search, {
      method: request.method(),
      headers: { ...request.headers(), origin, ...(behind === gateway && { cookie }) },
      body: request.postDataBuffer() ?? undefined,
      redirect: "manual",
      // A stream of events never ends, and no page waits for one.
      signal: AbortSignal.timeout(20_000),
    }).catch(() => null);
    if (!response || response.headers.get("content-type")?.startsWith("text/event-stream")) return route.abort().catch(() => {});
    const { "content-encoding": _, "content-length": __, "set-cookie": ___, ...headers } = Object.fromEntries(response.headers);
    return route.fulfill({ status: response.status, headers, body: Buffer.from(await response.arrayBuffer()) }).catch(() => {});
  });
  const problems = [];
  try {
    for (const path of pages) {
      const page = await context.newPage();
      const faults = new Set();
      const fault = (text) => FAULT.test(text) && !text.includes(REFUSED) && faults.add(text.split("\n")[0].slice(0, 200));
      page.on("pageerror", (error) => fault(String(error)));
      page.on("console", (message) => message.type() === "error" && fault(message.text()));
      try {
        await page.goto(origin + path, { timeout: 30_000 });
        await page.locator("main").waitFor({ timeout: 30_000 });
        await page.waitForLoadState("networkidle", { timeout: 15_000 }).catch(() => {});
        // What comes with the last answer is drawn a frame later.
        await page.evaluate("new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))");
        if (await page.getByText(BROKEN, { exact: true }).count()) faults.add(BROKEN);
      } catch (error) {
        faults.add(error.message.split("\n")[0]);
      }
      if (faults.size) problems.push(`${path}: ${[...faults].join("; ")}`);
      await page.close();
    }
  } finally {
    await context.close();
  }
  return problems;
}
