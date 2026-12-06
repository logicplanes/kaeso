import type { Page } from "@playwright/test";
import { CONSOLE_URL, STACK_URLS } from "./stack";
import { expect, signInAsOwner, test, toastText } from "./support";

test.describe.configure({ mode: "serial" });

type Scenario = {
  releases?: "patch" | "major" | "manual" | "none" | "error";
  updater?: "ready" | "down";
  outcome?: "succeeded" | "rolled_back" | "needs_attention";
};

async function scenario(s: Scenario): Promise<{ running: string; versions: { patch: string; minor: string; major: string } }> {
  const res = await fetch(`${STACK_URLS.releases}/__scenario`, { method: "POST", body: JSON.stringify(s) });
  return (await res.json()) as { running: string; versions: { patch: string; minor: string; major: string } };
}

const WEEKDAYS = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"] as const;

// At least a day away in any time zone, and days since the last one: no update window opens while the suite runs.
function farWeekday(daysAhead: 3 | 4): (typeof WEEKDAYS)[number] {
  return WEEKDAYS[(new Date().getUTCDay() + daysAhead) % 7];
}

// The stack's gateway installs releases by itself like any install, so each test starts with the window days away.
async function openUpdates(page: Page): Promise<void> {
  await signInAsOwner(page);
  const res = await page.request.patch("/platform/v1/instance/updates/settings", {
    headers: { origin: CONSOLE_URL },
    data: { channel: "stable", schedule: { frequency: "weekly", weekday: farWeekday(3), hour: 3 } },
  });
  expect(res.ok()).toBe(true);
  await page.goto("/settings/instance/updates");
  await expect(page.getByRole("heading", { level: 1, name: "Updates" })).toBeVisible();
}

async function lookNow(page: Page): Promise<void> {
  const res = await page.request.post("/platform/v1/instance/updates/check", { headers: { origin: CONSOLE_URL }, data: {} });
  expect(res.ok()).toBe(true);
  await page.reload();
  await expect(page.getByRole("heading", { level: 1, name: "Updates" })).toBeVisible();
}

// Nothing in the console starts an update; operators and scripts can, through the Platform API.
async function updateNowThroughTheApi(page: Page, version: string): Promise<void> {
  const res = await page.request.post("/platform/v1/instance/updates/apply", { headers: { origin: CONSOLE_URL }, data: { version } });
  expect(res.status()).toBe(202);
  await page.reload();
}

async function choose(page: Page, select: string, option: string): Promise<void> {
  await page.getByRole("combobox", { name: select }).click();
  await page.getByRole("option", { name: new RegExp(`^${option}`) }).click();
}

const NO_UPDATE_BUTTON = /update|install/i;

test("up to date: a look finds nothing newer, and the next update window is named", async ({ page }) => {
  await scenario({ releases: "none" });
  await openUpdates(page);
  await expect(page.getByRole("button", { name: "Check now" })).toHaveCount(0);
  await lookNow(page);
  await expect(page.getByText("Up to date", { exact: true })).toBeVisible();
  await expect(page.getByText(/^Next update window /)).toBeVisible();
  await expect(page.getByText("No updates yet")).toBeVisible();
  await expect(page.getByRole("button", { name: NO_UPDATE_BUTTON })).toHaveCount(0);
});

test("check failed: the reason shows and nothing changes", async ({ page }) => {
  await scenario({ releases: "error" });
  await openUpdates(page);
  await lookNow(page);
  await expect(page.getByText("The last release check failed; Kaeso tries again shortly.")).toBeVisible();
});

test("a new release installs by itself in the next update window, with nothing to press", async ({ page }) => {
  const { versions } = await scenario({ releases: "patch" });
  await openUpdates(page);
  await lookNow(page);
  await expect(page.getByText(`${versions.patch} installs next`)).toBeVisible();
  await expect(page.getByText(/^Next update window /)).toBeVisible();
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toHaveCount(0);
  await expect(page.getByRole("switch", { name: "Send the usage report" })).toBeVisible();
  await expect(page.getByRole("switch", { name: "Let people send feedback" })).toBeVisible();
  await expect(page.getByRole("button", { name: NO_UPDATE_BUTTON })).toHaveCount(0);
});

test("an update started through the API shows on the page while it runs and lands in the history", async ({ page }) => {
  const { versions } = await scenario({ releases: "patch" });
  await openUpdates(page);
  await lookNow(page);
  await updateNowThroughTheApi(page, versions.patch);
  await expect(page.getByText(`Updating to Kaeso ${versions.patch}`)).toBeVisible();
  await expect(page.getByText(`Updating to Kaeso ${versions.patch}`)).toHaveCount(0, { timeout: 30_000 });
  await page.reload();
  const history = page.getByRole("table", { name: "History" });
  await expect(history.getByText("Updated")).toBeVisible();
  await expect(history.getByText("Ada Okafor")).toBeVisible();
  await expect(page.getByRole("button", { name: NO_UPDATE_BUTTON })).toHaveCount(0);
});

test("rolled back: the page says what runs now and that the window skips the release", async ({ page }) => {
  const { running, versions } = await scenario({ releases: "patch", outcome: "rolled_back" });
  await openUpdates(page);
  await lookNow(page);
  await updateNowThroughTheApi(page, versions.patch);
  await expect(page.getByText("The new version didn't start.")).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText(`Kaeso ${running} runs again, unchanged.`, { exact: false })).toBeVisible();
  await expect(page.getByText(`Kaeso ${versions.patch} failed, so the update window skips it.`)).toBeVisible();
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toBeVisible();
});

test("needs attention: a gateway that may have migrated is left for a person", async ({ page }) => {
  const { running, versions } = await scenario({ releases: "patch", outcome: "needs_attention" });
  await openUpdates(page);
  await lookNow(page);
  await updateNowThroughTheApi(page, versions.patch);
  await expect(page.getByText("Needs attention", { exact: true })).toBeVisible({ timeout: 30_000 });
  await expect(
    page.getByText(`The new gateway may have migrated the database, so Kaeso ${running} wasn't started again; follow the upgrade guide.`),
  ).toBeVisible();
  await expect(page.getByText(`Kaeso ${running} runs again, unchanged.`, { exact: false })).toHaveCount(0);
});

test("major release: it waits for an admin, with the upgrade guide instead of a button", async ({ page }) => {
  const { versions } = await scenario({ releases: "major" });
  await openUpdates(page);
  await lookNow(page);
  await expect(page.getByText(`Kaeso ${versions.major} is a new major version; it waits for you.`)).toBeVisible();
  await expect(page.getByText(`Kaeso ${versions.major} is a new major version: read the upgrade guide, then update with the installer.`)).toBeVisible();
  await expect(page.getByText(`curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version ${versions.major}`)).toBeVisible();
  await expect(page.getByRole("link", { name: /Open the upgrade guide/ })).toBeVisible();
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Update to / })).toHaveCount(0);
});

test("manual steps: a release that asks for them is never installed by the updater", async ({ page }) => {
  await scenario({ releases: "manual" });
  await openUpdates(page);
  await lookNow(page);
  await expect(page.getByText("A release on the way asks for steps of its own: follow the upgrade guide, then update with the installer.")).toBeVisible();
});

test("updater away: how to start it again, and no commands to update by hand", async ({ page }) => {
  await scenario({ releases: "patch", updater: "down" });
  await openUpdates(page);
  await lookNow(page);
  await expect(page.getByText("The updater doesn't answer; check that its container runs.")).toBeVisible();
  await expect(page.getByText("Start the updater again, in the install's folder")).toBeVisible();
  await expect(page.getByText("docker compose up -d --wait", { exact: false })).toBeVisible();
  await expect(page.getByText("releases/download/", { exact: false })).toHaveCount(0);
});

test("settings: pre-releases are offered and the update window moves", async ({ page }) => {
  await scenario({ releases: "patch" });
  await openUpdates(page);
  await choose(page, "Releases", "Stable and pre-releases");
  await expect(toastText(page, "Channel saved")).toBeVisible();
  await lookNow(page);
  await expect(page.getByText("Pre-release", { exact: true })).toBeVisible();
  await expect(page.getByText("Update window", { exact: true })).toBeVisible();
  const day = farWeekday(4);
  await choose(page, "Day", day.charAt(0).toUpperCase() + day.slice(1));
  await expect(toastText(page, "Update window saved")).toBeVisible();
  await choose(page, "Time", "05:00");
  await expect(page.getByRole("combobox", { name: "Time" })).toHaveText("05:00");
  await expect(page.getByText(/^Next update window /)).toBeVisible();
});
