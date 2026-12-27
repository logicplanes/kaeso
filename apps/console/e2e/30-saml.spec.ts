import { expect, test, enterEmail, expectSignedIn, signInAsOwner, stepTo, submitSteps, toastText } from "./support";
import { STACK_URLS, verifyDomain } from "./stack";

test("an identity provider is connected over SAML, and a new person signs in through it", async ({ page, browser }) => {
  await signInAsOwner(page);
  const org = /\/orgs\/([^/]+)/.exec(new URL(page.url()).pathname)?.[1] ?? "";
  await page.goto(`/settings/orgs/${org}/security`);
  await page
    .getByRole("button", { name: /Connect an identity provider|Edit/ })
    .first()
    .click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  const editing = (await page.getByRole("dialog", { name: "Edit single sign-on" }).count()) > 0;
  await dialog.getByRole("radio", { name: "SAML 2.0" }).click();
  await expect(dialog.getByText(`/platform/v1/auth/saml/${org}/acs`, { exact: false })).toBeVisible();
  const address = dialog.getByRole("textbox", { name: "Metadata URL" });
  await stepTo(dialog, address);
  await address.fill(`${STACK_URLS.idp}/saml/metadata`);
  const emailAttribute = dialog.getByRole("textbox", { name: "Email attribute" });
  await stepTo(dialog, emailAttribute);
  await emailAttribute.fill("email");
  await dialog.getByRole("textbox", { name: "Name attribute" }).fill("displayName");
  const domains = dialog.getByRole("textbox", { name: "Email domains" });
  await stepTo(dialog, domains);
  const domain = dialog.getByRole("button", { name: "Change saml.example" });
  // A second run edits the first run's provider: Enter on a domain that's already chosen would take it out again.
  if ((await domain.count()) === 0) {
    await domains.click();
    await domains.fill("saml.example");
    await domains.press("Enter");
  }
  await expect(domain).toBeVisible();
  await stepTo(dialog, dialog.getByRole("combobox", { name: "People without an invitation" }));
  await dialog.getByRole("combobox", { name: "People without an invitation" }).click();
  await page.getByRole("option", { name: /Join as Member/ }).click();
  await submitSteps(dialog, editing ? "Save" : "Connect");
  await expect(toastText(page, /Identity provider connected|Single sign-on saved/)).toBeVisible();
  // The toast is there while the dialog still leaves, and what is seen of it then has no role: the page itself says it.
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("main").getByText("SAML 2.0", { exact: true })).toBeVisible();
  await expect(page.getByText("Register it at the provider as the reply address.")).toBeVisible();
  verifyDomain("saml.example");
  await page.reload();
  await expect(page.getByText("Its addresses sign in through the provider.").first()).toBeVisible();

  const other = await browser.newContext();
  const visitor = await other.newPage();
  await visitor.goto("/sign-in");
  await enterEmail(visitor, "ada@saml.example");
  await visitor.getByRole("button", { name: "Continue with SSO" }).click();
  await expect(visitor.getByRole("heading", { name: "Mock SAML identity provider" })).toBeVisible();
  await visitor.getByLabel("Email").fill("ada@saml.example");
  await visitor.getByLabel("Name").fill("Ada Lovelace");
  await visitor.getByRole("button", { name: "Sign in" }).click();
  await expectSignedIn(visitor);
  await visitor.goto("/settings/account/sessions");
  await expect(visitor.getByText("SSO", { exact: true }).first()).toBeVisible();
  await other.close();
});
