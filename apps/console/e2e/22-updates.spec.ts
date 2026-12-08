import type { Page } from "@playwright/test";
import { CONSOLE_URL, STACK_URLS } from "./stack";
import { expect, signInAsOwner, test, toastText } from "./support";

test.describe.configure({ mode: "serial" });

type Scenario = {
  releases?: "patch" | "major" | "manual" | "none" | "error";
  updater?: "ready" | "down";
  outcome?: "succeeded" | "rolled_back" | "needs_attention";
};

type Offered = { running: string; versions: { patch: string; minor: string; major: string } };

async function scenario(s: Scenario): Promise<Offered> {
  const res = await fetch(`${STACK_URLS.releases}/__scenario`, { method: "POST", body: JSON.stringify(s) });
  return (await res.json()) as Offered;
}

const WEEKDAYS = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"] as const;

// At least a day away in any time zone, and days since the last one: no update window opens while the suite runs.
function farWeekday(daysAhead: 3 | 4): (typeof WEEKDAYS)[number] {
  return WEEKDAYS[(new Date().getUTCDay() + daysAhead) % 7];
}

// The stack's gateway installs releases by itself like any install, so the window moves days away before a release is
// offered.
async function openUpdates(page: Page, s: Scenario): Promise<Offered> {
  await signInAsOwner(page);
  const res = await page.request.patch("/platform/v1/instance/updates/settings", {
    headers: { origin: CONSOLE_URL },
    data: { channel: "stable", mode: "automatic", schedule: { frequency: "weekly", weekday: farWeekday(3), hour: 3 } },
  });
  expect(res.ok()).toBe(true);
  const offered = await scenario(s);
  await page.goto("/settings/instance/updates");
  await expect(page.getByRole("heading", { level: 1, name: "Updates" })).toBeVisible();
  return offered;
}

test.afterAll(async () => {
  await scenario({});
});

async function lookNow(page: Page): Promise<void> {
  const res = await page.request.post("/platform/v1/instance/updates/check", { headers: { origin: CONSOLE_URL }, data: {} });
  expect(res.ok()).toBe(true);
  await page.reload();
  await expect(page.getByRole("heading", { level: 1, name: "Updates" })).toBeVisible();
}

// The update Update now starts, without its dialog, for the suites about how an update ends.
async function updateNowThroughTheApi(page: Page, version: string): Promise<void> {
  const res = await page.request.post("/platform/v1/instance/updates/apply", { headers: { origin: CONSOLE_URL }, data: { version } });
  expect(res.status()).toBe(202);
  await page.reload();
}

async function choose(page: Page, select: string, option: string): Promise<void> {
  await page.getByRole("combobox", { name: select }).click();
  await page.getByRole("option", { name: new RegExp(`^${option}`) }).click();
}

test("up to date: Check now finds nothing newer, and the next update window is named", async ({ page }) => {
  await openUpdates(page, { releases: "none" });
  await page.getByRole("button", { name: "Check now" }).click();
  await expect(toastText(page, "Kaeso is up to date")).toBeVisible();
  await expect(page.getByText("Up to date", { exact: true })).toBeVisible();
  await expect(page.getByText(/^Next update window /)).toBeVisible();
  await expect(page.getByText("No updates yet")).toBeVisible();
  await expect(page.getByRole("button", { name: "Update now" })).toHaveCount(0);
});

test("check failed: the reason shows and nothing changes", async ({ page }) => {
  await openUpdates(page, { releases: "error" });
  await lookNow(page);
  await expect(page.getByText("The last release check failed; Kaeso tries again shortly.")).toBeVisible();
});

test("a new release installs by itself in the next update window, unless you update now", async ({ page }) => {
  const { versions } = await openUpdates(page, { releases: "patch" });
  await lookNow(page);
  await expect(page.getByText(`${versions.patch} installs next`)).toBeVisible();
  await expect(page.getByText(/^Next update window /)).toBeVisible();
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toHaveCount(0);
  await expect(page.getByRole("switch", { name: "Send the usage report" })).toBeVisible();
  await expect(page.getByRole("switch", { name: "Let people send feedback" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Update now" })).toBeVisible();
});

test("Update now installs after a confirmation with the release's notes, follows each step and lands in the history", async ({ page }) => {
  const { versions } = await openUpdates(page, { releases: "patch" });
  await lookNow(page);
  await page.getByRole("button", { name: "Update now" }).click();
  const confirm = page.getByRole("dialog", { name: `Update to Kaeso ${versions.patch}?` });
  await expect(confirm.getByRole("region", { name: `Release notes of ${versions.patch}` })).toBeVisible();
  await confirm.getByRole("button", { name: "Update now" }).click();
  const done = page.getByRole("dialog", { name: `Kaeso ${versions.patch} is running` });
  await expect(done).toBeVisible({ timeout: 30_000 });
  await done.getByRole("button", { name: "Reload the console" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Updates" })).toBeVisible();
  const history = page.getByRole("table", { name: "History" });
  await expect(history.getByText("Updated")).toBeVisible();
  await expect(history.getByText("Ada Okafor")).toBeVisible();
});

test("manual updates: nothing installs by itself, a release waits with Update now and the New mark", async ({ page }) => {
  const { versions } = await openUpdates(page, { releases: "patch" });
  await choose(page, "How updates install", "Manually");
  await expect(toastText(page, "You now install each update yourself")).toBeVisible();
  await expect(page.getByText("Update window", { exact: true })).toHaveCount(0);
  await lookNow(page);
  await expect(page.getByText(`Kaeso ${versions.patch} waits for you to install it.`)).toBeVisible();
  await expect(page.getByText(`${versions.patch} available`)).toBeVisible();
  await expect(page.getByText(/^Next update window /)).toHaveCount(0);
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Update now" })).toBeVisible();
  await choose(page, "How updates install", "Automatically");
  await expect(toastText(page, "Updates now install automatically")).toBeVisible();
  await expect(page.getByText("Update window", { exact: true })).toBeVisible();
});

test("rolled back: the page says what runs now and that the window skips the release", async ({ page }) => {
  const { running, versions } = await openUpdates(page, { releases: "patch", outcome: "rolled_back" });
  await lookNow(page);
  await updateNowThroughTheApi(page, versions.patch);
  await expect(page.getByText("The new version didn't start.")).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText(`Kaeso ${running} runs again, unchanged.`, { exact: false })).toBeVisible();
  await expect(page.getByText(`Kaeso ${versions.patch} failed, so the update window skips it.`)).toBeVisible();
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toBeVisible();
});

test("needs attention: a gateway that may have migrated is left for a person", async ({ page }) => {
  const { running, versions } = await openUpdates(page, { releases: "patch", outcome: "needs_attention" });
  await lookNow(page);
  await updateNowThroughTheApi(page, versions.patch);
  await expect(page.getByText("Needs attention", { exact: true })).toBeVisible({ timeout: 30_000 });
  await expect(
    page.getByText(`The new gateway may have migrated the database, so Kaeso ${running} wasn't started again; follow the upgrade guide.`),
  ).toBeVisible();
  await expect(page.getByText(`Kaeso ${running} runs again, unchanged.`, { exact: false })).toHaveCount(0);
});

test("major release: it waits for an admin, with the upgrade guide instead of a button", async ({ page }) => {
  const { versions } = await openUpdates(page, { releases: "major" });
  await lookNow(page);
  await expect(page.getByText(`Kaeso ${versions.major} is a new major version; it waits for you.`)).toBeVisible();
  await expect(page.getByText(`Kaeso ${versions.major} is a new major version: read the upgrade guide, then update with the installer.`)).toBeVisible();
  await expect(page.getByText(`curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version ${versions.major}`)).toBeVisible();
  await expect(page.getByRole("link", { name: /Open the upgrade guide/ })).toBeVisible();
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Update now" })).toHaveCount(0);
});

test("manual steps: a release that asks for them is never installed by the updater", async ({ page }) => {
  await openUpdates(page, { releases: "manual" });
  await lookNow(page);
  await expect(page.getByText("A release on the way asks for steps of its own: follow the upgrade guide, then update with the installer.")).toBeVisible();
});

test("updater away: how to start it again, and no commands to update by hand", async ({ page }) => {
  await openUpdates(page, { releases: "patch", updater: "down" });
  await lookNow(page);
  await expect(page.getByText("The updater doesn't answer; check that its container runs.")).toBeVisible();
  await expect(page.getByText("Start the updater again, in the install's folder")).toBeVisible();
  await expect(page.getByText("docker compose up -d --wait", { exact: false })).toBeVisible();
  await expect(page.getByText("releases/download/", { exact: false })).toHaveCount(0);
});

test("settings: pre-releases are offered and the update window moves", async ({ page }) => {
  await openUpdates(page, { releases: "patch" });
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
