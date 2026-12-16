import { execFileSync, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, extname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { chromium, webkit } from "@playwright/test";
import { fontsLoaded, noSkeleton, overflow, remember, twoFrames } from "./shots-page.mjs";
import { LANGUAGES, ORIGIN, USAGE, WIDTHS, builtFile, fileName, fill, isUrl, pages, parseOptions, table, variants } from "./shots-plan.mjs";
import { STACKS, urls } from "./stack.mjs";

const CONSOLE = join(dirname(fileURLToPath(import.meta.url)), "..");
const REPOSITORY = join(CONSOLE, "../..");
const CACHE = join(CONSOLE, ".shots");
const GATEWAY = process.env.KAESO_GATEWAY_URL ?? urls(STACKS.dev).gateway;
const PUBLIC_URL = process.env.KAESO_PUBLIC_URL ?? STACKS.dev.publicUrl;
const ENGINES = { webkit, chromium };
const WAIT = 10_000;
const STREAM = 3_000;
// WebKit logs the viewport's interactive-widget key as an error (https://bugs.webkit.org/show_bug.cgi?id=259770), as e2e/support.ts knows.
const UNKNOWN_VIEWPORT_KEY = /^Viewport argument key "interactive-widget" not recognized and ignored\./;
const API = ["/platform/", "/v1/", "/mcp", "/oauth/", "/ingest/", "/.well-known/oauth-"];

const here = (path) => resolve(process.env.INIT_CWD ?? process.cwd(), path);

function run(command, args, cwd) {
  console.log(`shots: ${command} ${args.join(" ")}`);
  execFileSync(command, args, { cwd, stdio: ["ignore", "inherit", "inherit"] });
}

function buildConsole(root) {
  run("pnpm", ["build:packages"], root);
  run("pnpm", ["--filter", "kaeso-console", "build"], root);
  return join(root, "apps/console/dist");
}

function buildRef(ref) {
  // The commit this branch starts from, so changes that reached the ref since then don't show as this branch's.
  const sha = execFileSync("git", ["merge-base", "HEAD", ref], { cwd: REPOSITORY, encoding: "utf8" }).trim();
  const dist = join(CACHE, `dist-${sha.slice(0, 12)}`);
  if (existsSync(dist)) return dist;
  const tree = mkdtempSync(join(tmpdir(), "kaeso-shots-"));
  const cleanUp = () => {
    spawnSync("git", ["worktree", "remove", "--force", tree], { cwd: REPOSITORY, stdio: "ignore" });
    rmSync(tree, { recursive: true, force: true });
    spawnSync("git", ["worktree", "prune"], { cwd: REPOSITORY, stdio: "ignore" });
  };
  const interrupted = () => {
    cleanUp();
    process.exit(130);
  };
  process.once("SIGINT", interrupted);
  try {
    run("git", ["worktree", "add", "--detach", tree, sha], REPOSITORY);
    run("pnpm", ["install", "--frozen-lockfile", "--prefer-offline"], tree);
    const partial = `${dist}.partial`;
    rmSync(partial, { recursive: true, force: true });
    cpSync(buildConsole(tree), partial, { recursive: true });
    renameSync(partial, dist);
  } finally {
    process.off("SIGINT", interrupted);
    cleanUp();
  }
  return dist;
}

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".webmanifest": "application/manifest+json",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".webp": "image/webp",
  ".ico": "image/x-icon",
  ".woff2": "font/woff2",
  ".txt": "text/plain; charset=utf-8",
};

// An event stream stays open, so it is answered with what arrives in its first seconds: enough for its snapshot.
async function body(response) {
  if (!(response.headers.get("content-type") ?? "").includes("text/event-stream")) return Buffer.from(await response.arrayBuffer());
  const reader = response.body.getReader();
  const chunks = [];
  const until = Date.now() + STREAM;
  for (;;) {
    const left = until - Date.now();
    const next = left > 0 ? await Promise.race([reader.read(), new Promise((done) => setTimeout(() => done({ done: true }), left))]) : { done: true };
    if (next.done) break;
    chunks.push(next.value);
  }
  await reader.cancel().catch(() => undefined);
  return Buffer.concat(chunks);
}

// A built console is answered from its folder as the console's Caddy would, its API calls by the gateway. WebKit
// sends no cookies with requests answered here, so every request carries the session itself.
async function answer(route, side, cookie) {
  const request = route.request();
  const url = new URL(request.url());
  if (API.some((prefix) => url.pathname.startsWith(prefix))) {
    const { host: _host, "content-length": _length, "accept-encoding": _encoding, ...asked } = request.headers();
    const headers = { ...asked, cookie, ...(asked.origin ? { origin: PUBLIC_URL } : {}) };
    const response = await fetch((side.url ?? GATEWAY) + url.pathname + url.search, {
      method: request.method(),
      headers,
      body: request.postDataBuffer() ?? undefined,
      redirect: "manual",
      signal: AbortSignal.timeout(WAIT),
    });
    const { "content-length": _, "content-encoding": __, ...kept } = Object.fromEntries(response.headers);
    return route.fulfill({ status: response.status, headers: kept, body: await body(response) });
  }
  if (side.url) return route.fulfill({ response: await route.fetch({ url: side.url + url.pathname + url.search, timeout: WAIT }) });
  const file = builtFile(side.dist, url.pathname);
  return route.fulfill({ status: 200, contentType: TYPES[extname(file)] ?? "application/octet-stream", body: readFileSync(file) });
}

async function platform(method, path, cookie, body) {
  const res = await fetch(`${GATEWAY}/platform/v1/${path}`, {
    method,
    headers: { origin: PUBLIC_URL, ...(cookie ? { cookie } : {}), ...(body ? { "content-type": "application/json" } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  if (!res.ok) throw new Error(`shots: ${method} ${path} answered ${res.status} ${await res.text()}; is the seeded stack running (pnpm stack:up, pnpm seed)?`);
  return { res, json: res.status === 204 ? null : await res.json() };
}

async function signIn(email, password) {
  const { res } = await platform("POST", "auth/password", undefined, { email, password });
  const cookie = res.headers
    .getSetCookie()
    .map((c) => c.split(";")[0])
    .find((c) => /kaeso_session=./.test(c));
  if (!cookie) throw new Error("shots: signing in set no session cookie");
  return cookie;
}

async function seededIds(cookie, projectName) {
  const memberships = (await platform("GET", "me/memberships", cookie)).json.data;
  const home = memberships.find((m) => m.projects?.some((p) => p.name === projectName)) ?? memberships[0];
  return { org: home?.org_id, project: (home?.projects.find((p) => p.name === projectName) ?? home?.projects[0])?.id };
}

async function settle(page) {
  await page.waitForLoadState("networkidle", { timeout: WAIT }).catch(() => undefined);
  await page.evaluate(fontsLoaded);
  await page
    .waitForFunction(noSkeleton, undefined, { timeout: WAIT })
    .catch(() => console.warn(`shots: ${page.url()} still shows a skeleton after ${WAIT / 1000} s`));
  await page.evaluate(twoFrames);
}

async function shoot(engine, side, source, cookie, ids, list, variant, options) {
  const size = WIDTHS[variant.width];
  const context = await engine.newContext({
    viewport: { width: size.width, height: size.height },
    deviceScaleFactor: 2,
    isMobile: size.mobile,
    hasTouch: size.mobile,
    colorScheme: variant.theme,
    locale: LANGUAGES[variant.language].browser,
    timezoneId: "UTC",
    reducedMotion: "reduce",
  });
  await context.addInitScript(remember, [variant.language, variant.theme]);
  // Pages show the example address instead of a local one; the gateway refuses changes from any origin but its own.
  await context.route(`${ORIGIN}/**`, (route) => answer(route, source, cookie).catch(() => route.abort().catch(() => undefined)));
  for (const item of list) {
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (m) => m.type() === "error" && !UNKNOWN_VIEWPORT_KEY.test(m.text()) && errors.push(m.text()));
    await page.goto(ORIGIN + fill(item.path, ids));
    await settle(page);
    if (item.prepare) {
      await item.prepare(page, { ...variant, side });
      await settle(page);
    }
    const file = fileName(item, variant);
    const wider = await page.evaluate(overflow);
    if (wider > 0) console.warn(`shots: ${side}/${file} is ${wider}px wider than the window`);
    for (const e of errors) console.warn(`shots: ${side}/${file}: ${e}`);
    await page.screenshot({ path: join(options.out, side, file), fullPage: options.fullPage, animations: "disabled", caret: "hide" });
    await page.close();
  }
  await context.close();
}

async function main() {
  const options = parseOptions(process.argv.slice(2));
  if (options.help) {
    console.log(USAGE);
    return;
  }
  options.out = here(options.out ?? join(CACHE, "out"));
  const plan = options.plan ? (await import(pathToFileURL(here(options.plan)).href)).default : [];
  const list = pages(options.paths, plan);

  const cookie = await signIn(options.email, options.password);
  const ids = await seededIds(cookie, options.project);
  const session = (await platform("GET", "auth/session", cookie)).json;

  const before = isUrl(options.before) ? { url: options.before.replace(/\/+$/, "") } : { dist: buildRef(options.before) };
  const after = options.after ? { url: options.after.replace(/\/+$/, "") } : { dist: buildConsole(REPOSITORY) };
  if (session.locale && session.locale !== "auto") await platform("PATCH", "me", cookie, { locale: "auto" });
  try {
    rmSync(join(options.out, "pictures.md"), { force: true });
    for (const side of ["before", "after"]) {
      rmSync(join(options.out, side), { recursive: true, force: true });
      mkdirSync(join(options.out, side), { recursive: true });
    }
    for (const browser of options.browsers) {
      const engine = await ENGINES[browser].launch();
      try {
        for (const variant of variants({ ...options, browsers: [browser] })) {
          await shoot(engine, "before", before, cookie, ids, list, variant, options);
          await shoot(engine, "after", after, cookie, ids, list, variant, options);
        }
      } finally {
        await engine.close();
      }
    }
  } finally {
    if (session.locale && session.locale !== "auto") await platform("PATCH", "me", cookie, { locale: session.locale });
    await platform("POST", "auth/logout", cookie);
  }
  writeFileSync(join(options.out, "pictures.md"), table(list, options));
  console.log(`shots: ${join(options.out, "pictures.md")}`);
}

main().catch((e) => {
  console.error(e instanceof Error ? e.message : e);
  process.exit(1);
});
