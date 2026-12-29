import { expect, test, FIRST_PROJECT, NEW_PASSWORD, OWNER, PASSWORD, clearMail, enterEmail, expectSignedIn, mailLink, signInWithPassword } from "./support";
import { setupLinkToken } from "./stack";

test.describe.configure({ mode: "serial" });

test("setup creates the first user and organization", async ({ page }) => {
  await clearMail();
  await page.goto(`/setup#token=${setupLinkToken()}`);
  await expect(page).toHaveURL(/\/setup$/);
  await expect(page.getByRole("heading", { name: "Set up Kaeso" })).toBeVisible();
  await page.getByLabel("Name", { exact: true }).fill(OWNER.name);
  await page.getByLabel("Email").fill(OWNER.email);
  await page.getByLabel("Password", { exact: true }).fill("short");
  await expect(page.getByText("7 more characters to go.")).toBeVisible();
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByLabel("Organization name").fill(OWNER.org);
  await page.getByRole("button", { name: "Set up Kaeso" }).click();
  await expectSignedIn(page);
  await expect(page).toHaveURL(/\/orgs\/[^/]+$/);
  await expect(page).toHaveTitle(`Overview · ${OWNER.org} · Kaeso`);
  await expect(page.getByRole("button", { name: OWNER.org, description: "Switch or create an organization", exact: true })).toBeVisible();

  const main = page.getByRole("main");
  // A provider key is the first step; a project can be there before it.
  await expect(main.getByRole("link", { name: "Add provider key" })).toHaveAttribute("href", /\/orgs\/[^/]+\/providers\?add=true$/);
  await page.goto(`${new URL(page.url()).pathname}/projects`);
  await expect(main.getByText("No projects yet")).toBeVisible();
  await main.getByRole("button", { name: "Create project" }).last().click();
  const create = page.getByRole("dialog", { name: "Create project" });
  await create.getByLabel("Name").fill(FIRST_PROJECT);
  await create.getByRole("button", { name: "Create project" }).click();
  await expect(page).toHaveURL(/\/orgs\/[^/]+\/projects\/[^/]+$/);
  await expect(page.getByRole("navigation", { name: "Console" }).getByText(FIRST_PROJECT, { exact: true })).toBeVisible();
});

test("the setup page of a set-up install says so and leads to sign-in", async ({ page }) => {
  await page.goto(`/setup#token=${setupLinkToken()}`);
  await expect(page.getByRole("heading", { name: "Kaeso is set up" })).toBeVisible();
  await expect(page.getByLabel("Organization name")).toHaveCount(0);
  await page.getByRole("link", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/\/sign-in$/);
});

test("sign out, a wrong password, then sign in", async ({ page }) => {
  await signInWithPassword(page, OWNER.email, PASSWORD);
  await expectSignedIn(page);
  await page.getByRole("button", { description: "Settings and sign out" }).click();
  const rows = page.getByRole("menu").getByRole("menuitem");
  await expect(rows.last()).toHaveText("Sign out");
  const gaps = await rows.evaluateAll((all) => {
    const boxes = all.map((row) => (row as unknown as { getBoundingClientRect(): { top: number; bottom: number } }).getBoundingClientRect());
    return boxes.slice(1).map((box, i) => Math.round(box.top - (boxes[i]?.bottom ?? Number.NaN)));
  });
  expect(gaps.length).toBeGreaterThan(0);
  expect(gaps, "every row of the account menu stands directly under the one before").toEqual(gaps.map(() => 0));
  await page.getByRole("menuitem", { name: "Sign out" }).click();
  await expect(page).toHaveURL(/\/sign-in/);
  await enterEmail(page, OWNER.email);
  await page.getByLabel("Password", { exact: true }).fill("not the password at all");
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await expect(page.getByLabel("Password", { exact: true })).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByLabel("Password", { exact: true })).toHaveAccessibleDescription("The email or password is wrong.");
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await expectSignedIn(page);
});

test("a protected page sends you to sign in and back", async ({ page }) => {
  await page.goto("/orgs/org_doesnotexist/projects/proj_doesnotexist");
  await expect(page).toHaveURL(/\/sign-in\?next=/);
  await expect(page.getByRole("heading", { name: "Sign in", exact: true })).toBeVisible();
  await expect(page.getByLabel("Password", { exact: true })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Create an account" })).toHaveCount(0);
});

test("a sign-in link from the email signs you in", async ({ page }) => {
  await clearMail();
  await page.goto("/sign-in");
  await enterEmail(page, OWNER.email);
  await page.getByRole("button", { name: "Email me a sign-in link" }).click();
  await expect(page.getByRole("heading", { name: "Check your email" })).toBeVisible();
  const link = await mailLink(OWNER.email, /\/auth\/magic-link#token=/);
  await page.goto(new URL(link).pathname + new URL(link).hash);
  await expect(page.getByRole("heading", { name: `Sign in as ${OWNER.email}` })).toBeVisible();
  await expect(page).not.toHaveURL(/token=/);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await expectSignedIn(page);
});

test("a password reset ends with a new password", async ({ page }) => {
  await clearMail();
  await page.goto("/sign-in");
  await enterEmail(page, OWNER.email);
  await page.getByRole("link", { name: "Forgot your password?" }).click();
  await expect(page.getByRole("heading", { name: "Reset your password" })).toBeVisible();
  await expect(page.getByLabel("Email")).toHaveValue(OWNER.email);
  await page.getByRole("button", { name: "Email me a link" }).click();
  await expect(page.getByRole("heading", { name: "Check your email" })).toBeVisible();
  const link = await mailLink(OWNER.email, /\/auth\/password-reset#token=/);
  await page.goto("about:blank");
  await page.goto(new URL(link).pathname + new URL(link).hash);
  await expect(page.locator('input[autocomplete="username"]')).toHaveValue(OWNER.email);
  await page.getByLabel("New password").fill(NEW_PASSWORD);
  await page.getByRole("button", { name: "Set password" }).click();
  await expect(page.getByText("Password changed; sign in with the new one")).toBeVisible();
  await enterEmail(page, OWNER.email);
  await page.getByLabel("Password", { exact: true }).fill(NEW_PASSWORD);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await expectSignedIn(page);
});

test("an unknown page inside the console says so", async ({ page }) => {
  await signInWithPassword(page, OWNER.email, NEW_PASSWORD);
  await expectSignedIn(page);
  await page.goto("/no/such/page");
  await expect(page.getByText("This page doesn't exist")).toBeVisible();
});
