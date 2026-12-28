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

const head = (page: Page) => page.getByRole("region", { name: "Version" });
const mode = (page: Page, name: "Automatically" | "Manually") => page.getByRole("radiogroup", { name: "How updates install" }).getByRole("radio", { name });

test("up to date: the version and when it was checked lead, and Check now finds nothing newer", async ({ page }) => {
  const { running } = await openUpdates(page, { releases: "none" });
  await page.getByRole("button", { name: "Check now" }).click();
  await expect(toastText(page, "Kaeso is up to date")).toBeVisible();
  await expect(head(page).getByText(running, { exact: true })).toBeVisible();
  await expect(head(page).getByText("Up to date", { exact: true })).toBeVisible();
  await expect(head(page).getByText("Checked just now")).toBeVisible();
  await expect(page.getByText("No updates yet")).toBeVisible();
  await expect(page.getByRole("button", { name: "Update now" })).toHaveCount(0);
});

test("check failed: the reason shows and nothing changes", async ({ page }) => {
  await openUpdates(page, { releases: "error" });
  await lookNow(page);
  await expect(head(page).getByText(/answered 502$/)).toBeVisible();
});

test("a new release says when it installs by itself, unless you update now", async ({ page }) => {
  const { running, versions } = await openUpdates(page, { releases: "patch" });
  await lookNow(page);
  await expect(head(page).getByText(`${running} to ${versions.patch}`)).toBeAttached();
  await expect(head(page).getByText(/^Installs by itself /)).toBeVisible();
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toHaveCount(0);
  await expect(page.getByRole("switch", { name: "Anonymous usage report" })).toBeVisible();
  await expect(page.getByRole("switch", { name: "Feedback from the console" })).toBeVisible();
  await page.getByRole("button", { name: "Release notes" }).click();
  await expect(page.getByRole("dialog").getByRole("region", { name: `Release notes of ${versions.patch}` })).toBeVisible();
});

// What the release server says is short; a release of its own length is put into the gateway's answer.
const LONG = `${"A sentence of its notes that says what is new and why. ".repeat(4)}

### Highlights

- **One.** ${"What it brings, in a line or two. ".repeat(3)}
- **Two.** ${"What it brings, in a line or two. ".repeat(3)}
- **Three.** ${"What it brings, in a line or two. ".repeat(3)}`;

type Offer = { latest: { notes: string } | null; releases: { notes: string }[] };

for (const [length, notes] of [
  ["short", undefined],
  ["long", LONG],
] as const)
  test(`Update now installs after a confirmation, follows each step on the page and lands in the history, with ${length} notes`, async ({ page }) => {
    if (notes)
      await page.route("**/platform/v1/instance/updates", async (route) => {
        const response = await route.fetch();
        const offer = (await response.json()) as Offer;
        for (const release of [offer.latest, ...offer.releases]) if (release) release.notes = notes;
        await route.fulfill({ response, json: offer });
      });
    const { running, versions } = await openUpdates(page, { releases: "patch" });
    await lookNow(page);
    const height = async () => (await head(page).boundingBox())?.height ?? 0;
    const out = await height();
    await page.getByRole("button", { name: "Update now" }).click();
    await page
      .getByRole("dialog", { name: `Update to Kaeso ${versions.patch}?` })
      .getByRole("button", { name: "Update now" })
      .click();
    // It may grow once, for the steps the person asked for. From then on nothing under it moves.
    await expect(page.getByRole("list", { name: "Steps" })).toBeVisible();
    const steps = await height();
    expect(steps).toBeGreaterThanOrEqual(out - 1);
    await expect(page.getByText(`Updated just now from ${running}`)).toBeVisible({ timeout: 30_000 });
    expect(await height()).toBeCloseTo(steps, 0);
    await page.getByRole("button", { name: "Reload the console" }).click();
    await expect(page.getByRole("heading", { level: 1, name: "Updates" })).toBeVisible();
    const history = page.getByRole("list", { name: "Updates so far" });
    await expect(history.getByRole("listitem").filter({ hasText: versions.patch }).filter({ hasText: "Ada Okafor" }).first()).toBeVisible();
  });

test("manual updates: nothing installs by itself, a release waits with Update now and the New mark", async ({ page }) => {
  await openUpdates(page, { releases: "patch" });
  await mode(page, "Manually").click();
  await expect(toastText(page, "You now install each update yourself")).toBeVisible();
  await expect(page.getByText("Update window", { exact: true })).toHaveCount(0);
  await lookNow(page);
  await expect(head(page).getByText("Waits for you; nothing installs by itself")).toBeVisible();
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Update now" })).toBeVisible();
  await mode(page, "Automatically").click();
  await expect(toastText(page, "Updates now install automatically")).toBeVisible();
  await expect(page.getByText("Update window", { exact: true })).toBeVisible();
});

test("rolled back: the page says first that the old version runs again, and that the window skips the release", async ({ page }) => {
  const { running, versions } = await openUpdates(page, { releases: "patch", outcome: "rolled_back" });
  await lookNow(page);
  await updateNowThroughTheApi(page, versions.patch);
  await expect(head(page).getByText(`${running} runs again, unchanged`)).toBeVisible({ timeout: 30_000 });
  await expect(head(page).getByText("The new version didn't start")).toBeVisible();
  await expect(head(page).getByText(`Nothing tries ${versions.patch} again; a newer release installs as usual`)).toBeVisible();
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toBeVisible();
});

test("needs attention: a gateway that may have migrated is left for a person", async ({ page }) => {
  const { running, versions } = await openUpdates(page, { releases: "patch", outcome: "needs_attention" });
  await lookNow(page);
  await updateNowThroughTheApi(page, versions.patch);
  await expect(head(page).getByText("Needs attention", { exact: true })).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText(`So Kaeso ${running} wasn't started again; follow the upgrade guide.`)).toBeVisible();
  await expect(page.getByText(/unchanged/)).toHaveCount(0);
});

test("major release: it waits for an admin, with the upgrade guide instead of a button", async ({ page }) => {
  const { versions } = await openUpdates(page, { releases: "major" });
  await lookNow(page);
  await expect(page.getByText("Waits for you; it never installs by itself")).toBeVisible();
  await expect(page.getByText("It can change what your apps rely on. Read the upgrade guide first, then update with the installer.")).toBeVisible();
  await expect(head(page)).toContainText(`curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version ${versions.major}`);
  await expect(page.getByRole("link", { name: /Upgrade guide/ })).toBeVisible();
  await expect(page.locator(`nav[aria-label="Settings"]`).getByText("New", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Update now" })).toHaveCount(0);
});

test("manual steps: a release that asks for them is never installed by the updater", async ({ page }) => {
  await openUpdates(page, { releases: "manual" });
  await lookNow(page);
  await expect(page.getByText("A release on the way asks for it. The upgrade guide says which, then update with the installer.")).toBeVisible();
});

test("updater away: how to start it again, and no commands to update by hand", async ({ page }) => {
  await openUpdates(page, { releases: "patch", updater: "down" });
  await lookNow(page);
  await expect(head(page).getByText("The updater doesn't answer", { exact: true })).toBeVisible();
  await expect(page.getByText("Start it again, in the install's folder")).toBeVisible();
  await expect(head(page)).toContainText("docker compose up -d --wait");
  await expect(page.getByText("releases/download/", { exact: false })).toHaveCount(0);
});

test("settings: pre-releases are offered and the update window moves", async ({ page }) => {
  await openUpdates(page, { releases: "patch" });
  await page.getByRole("switch", { name: "Pre-releases too" }).click();
  await expect(toastText(page, "Pre-releases are offered too")).toBeVisible();
  await lookNow(page);
  await expect(head(page).getByText("Pre-release", { exact: true })).toBeVisible();
  const day = farWeekday(4);
  await choose(page, "Day", `Every ${day.charAt(0).toUpperCase() + day.slice(1)}`);
  await expect(toastText(page, "Update window saved")).toBeVisible();
  await choose(page, "Time", "05:00");
  await expect(page.getByRole("combobox", { name: "Time" })).toHaveText("05:00");
  await expect(head(page).getByText(/^Installs by itself .*05:00$/)).toBeVisible();
});
