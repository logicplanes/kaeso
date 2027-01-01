import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import { componentPages, hydrated } from "./support";

const policy = readFileSync(new URL("../dist/csp.txt", import.meta.url), "utf8").trim();

async function underPolicy(page: Page) {
  const errors: string[] = [];
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  await page.addInitScript(() => {
    const seen: string[] = [];
    Object.defineProperty(window, "__violations", { value: seen });
    document.addEventListener("securitypolicyviolation", (e) => seen.push(`${e.effectiveDirective} ${e.blockedURI} ${e.sample}`));
  });
  await page.route("**/*", async (route) => {
    if (route.request().resourceType() !== "document") return route.continue();
    const response = await route.fetch();
    return route.fulfill({ response, headers: { ...response.headers(), "content-security-policy": policy } });
  });
  return async () => [...(await page.evaluate(() => (window as unknown as { __violations: string[] }).__violations)), ...errors];
}

for (const colorScheme of ["light", "dark"] as const) {
  for (const path of [...componentPages, "/components/response-view/states"]) {
    test(`${path} in the ${colorScheme} theme runs under a strict policy without a violation`, async ({ page }) => {
      await page.emulateMedia({ colorScheme });
      const violations = await underPolicy(page);
      await page.goto(path);
      await hydrated(page);
      expect(await violations()).toEqual([]);
    });
  }
}
