import { defineConfig, devices } from "@playwright/test";

const viewport = { width: 1440, height: 900 };

// The built console without a gateway: every load gets its files and its data from the suite itself.
export default defineConfig({
  testDir: "first-load",
  fullyParallel: true,
  workers: 4,
  retries: 0,
  timeout: 60_000,
  reporter: "list",
  outputDir: "test-results/first-load",
  use: { screenshot: "only-on-failure" },
  projects: [
    { name: "chromium", use: { ...devices["Desktop Chrome"], viewport } },
    { name: "webkit", use: { ...devices["Desktop Safari"], viewport } },
  ],
});
