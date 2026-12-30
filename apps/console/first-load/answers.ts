import { fileURLToPath } from "node:url";
import { test as base, type Page } from "@playwright/test";
import { createServer } from "vite";
import { file } from "./build";

export const ORIGIN = "http://localhost:4999";
const root = fileURLToPath(new URL("..", import.meta.url));

// src/test/first-load.ts, which this project's TypeScript settings can't read.
export interface Answers {
  serve: (origin: string, signedIn: boolean) => void;
  answer: (url: string, method: string, body: string | null) => Promise<{ status: number; headers: Record<string, string>; body: string }>;
  missing: () => string[];
  OLDER_MAC_APP: string;
  olderMacApp: () => unknown;
}

// The fixtures are the unit tests' own, so Vite reads them as it does there.
export const test = base.extend<object, { answers: Answers }>({
  answers: [
    // Playwright reads the fixtures a fixture needs from this pattern.
    // eslint-disable-next-line no-empty-pattern
    async ({}, use) => {
      const server = await createServer({
        root,
        configFile: false,
        logLevel: "error",
        appType: "custom",
        server: { middlewareMode: true, hmr: false, ws: false, watch: null },
        optimizeDeps: { noDiscovery: true },
        resolve: { alias: { "~": `${root}src` } },
      });
      await use((await server.ssrLoadModule("/src/test/first-load.ts")) as Answers);
      await server.close();
    },
    { scope: "worker" },
  ],
});

/** Gives a tab the built console and its data, the way a signed-in person or someone still to sign in gets them. */
export async function served(tab: Page, answers: Answers, signedIn = true): Promise<void> {
  answers.serve(ORIGIN, signedIn);
  await tab.context().route("**/*", async (route) => {
    const request = route.request();
    const { pathname, origin } = new URL(request.url());
    if (origin !== ORIGIN) return route.abort();
    if (!pathname.startsWith("/platform/")) return route.fulfill(file(pathname)).catch(() => {});
    if (pathname.endsWith("/auth/password")) {
      answers.serve(ORIGIN, true);
      return route.fulfill({ status: 204 });
    }
    return route.fulfill(await answers.answer(request.url(), request.method(), request.postData())).catch(() => {});
  });
}

/** Changes the session a tab is given, after `served`. */
export async function sessionAs<Session extends object>(tab: Page, answers: Answers, change: (session: Session) => Partial<Session>): Promise<void> {
  await tab.context().route(/\/auth\/session$/, async (route) => {
    const { body, ...answer } = await answers.answer(route.request().url(), "GET", null);
    const session = JSON.parse(body) as Session;
    await route.fulfill({ ...answer, body: JSON.stringify({ ...session, ...change(session) }) });
  });
}
