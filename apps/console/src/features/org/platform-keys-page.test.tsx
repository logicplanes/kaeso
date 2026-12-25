import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import { ORG, asAdmin, membership, org, signedIn, whoAmI, withRights } from "~/test/fixtures";
import { createdPlatformKey, fill, hoverReason, notifications, paged, platformKey } from "~/test/fixtures/org";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { cachedText } from "~/test/cache";

const PATH = `/settings/orgs/${ORG}/platform-keys`;
const DAY = 86_400_000;
const fromNow = (ms: number) => new Date(Date.now() + ms).toISOString();
const keyQueries = () => requests("GET", "orgs/:org/platform-keys").map((r) => r.query.get("include_archived"));

async function cellOf(name: string) {
  const grid = await screen.findByRole("grid", { name: "Platform keys" });
  return within(grid).findByRole("gridcell", { name: new RegExp(name) });
}

async function openCreate() {
  const view = await renderApp(PATH);
  await screen.findByText("No active platform keys");
  await view.user.click(screen.getAllByRole("button", { name: "Create platform key" })[0] as HTMLElement);
  const dialog = await screen.findByRole("dialog", { name: "Create platform key" });
  return { ...view, dialog };
}

describe("platform keys", () => {
  it("lists the active keys, and every key under All, with their expiry and last use", async () => {
    signedIn();
    on(
      "GET",
      "orgs/:org/platform-keys",
      paged([
        platformKey({ last_used_at: new Date(Date.now() - 5 * 60_000).toISOString() }),
        platformKey({ id: "opk_ci", name: "CI deploy", state: "disabled", expires_at: fromNow(3 * DAY) }),
      ]),
    );
    const { user } = await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Platform keys", level: 1 })).toBeInTheDocument();
    const terraform = await cellOf("Terraform");
    expect(terraform).toHaveTextContent("kso_org_…a1b2");
    expect(terraform).toHaveTextContent("Never expires");
    expect(terraform).toHaveTextContent("Used 5 min ago");
    expect(within(screen.getByRole("grid", { name: "Platform keys" })).queryByRole("gridcell", { name: /CI deploy/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "All" }));
    const ci = await cellOf("CI deploy");
    expect(ci).toHaveTextContent("Expires in 3 days");
    expect(ci).toHaveTextContent("Never used");
    expect(keyQueries()).toEqual(["false", "true"]);
  });

  it("lists only the archived keys under Archived", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", ({ query }: { query: URLSearchParams }) =>
      paged(
        query.get("include_archived") === "true" ? [platformKey(), platformKey({ id: "opk_old", name: "Old script", state: "archived" })] : [platformKey()],
      ),
    );
    const { user } = await renderApp(PATH);
    await cellOf("Terraform");
    expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual(["Active", "Archived", "All"]);
    await user.click(screen.getByRole("tab", { name: "Archived" }));
    expect(await cellOf("Old script")).toBeInTheDocument();
    expect(within(screen.getByRole("grid", { name: "Platform keys" })).queryByRole("gridcell", { name: /Terraform/ })).not.toBeInTheDocument();
  });

  it("says when no platform key is archived", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    const { user } = await renderApp(PATH);
    await cellOf("Terraform");
    await user.click(screen.getByRole("tab", { name: "Archived" }));
    expect(await screen.findByText("No archived platform keys")).toBeInTheDocument();
  });

  it("says when there are no active keys, and none at all under All", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([]));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("No active platform keys")).toBeInTheDocument();
    expect(screen.getByText("Create one for scripts that manage the organization; archived keys are under Archived.")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "All" }));
    expect(await screen.findByText("No platform keys yet")).toBeInTheDocument();
    expect(screen.getByText("Create one for scripts that manage the organization through the Platform API.")).toBeInTheDocument();
    expect(keyQueries()).toEqual(["false", "true"]);
  });

  it("says where the other keys are when none is active", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey({ state: "disabled" })]));
    await renderApp(PATH);
    expect(await screen.findByText("No active platform keys")).toBeInTheDocument();
    expect(screen.getByText("Disabled and expired keys are under All.")).toBeInTheDocument();
  });

  it("says when the keys couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", apiError(403, "forbidden", "Platform keys are off on this install."));
    await renderApp(PATH);
    expect(await screen.findByText("The platform keys couldn't load")).toBeInTheDocument();
  });

  it("hides the page from people who can't view platform keys", async () => {
    withRights(["org.view"], { role: "auditor" });
    await renderApp(PATH);
    expect(await screen.findByText("You can't see the platform keys here")).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/platform-keys")).toHaveLength(0);
  });

  it("offers no actions and no creating without the rights", async () => {
    withRights(["org.view", "platform_keys.view"], { role: "auditor" });
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    await renderApp(PATH);
    expect(await cellOf("Terraform")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Actions for Terraform" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create platform key" })).not.toBeInTheDocument();
  });

  it("offers no actions on an archived key", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey({ state: "archived" })]));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("tab", { name: "All" }));
    expect(await cellOf("Terraform")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Actions for Terraform" })).not.toBeInTheDocument();
  });

  it("disables an active key", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("POST", "orgs/:org/platform-keys/:key/disable", platformKey({ state: "disabled" }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    expect(screen.queryByRole("menuitem", { name: "Enable" })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("menuitem", { name: "Disable" }));
    expect(await notifications().findByText("Terraform disabled")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/platform-keys/opk_terraform/disable")).toHaveLength(1);
    on("POST", "orgs/:org/platform-keys/:key/enable", platformKey());
    await user.click(notifications().getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(requests("POST", "orgs/:org/platform-keys/opk_terraform/enable")).toHaveLength(1));
  });

  it("enables a disabled key", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey({ state: "disabled" })]));
    on("POST", "orgs/:org/platform-keys/:key/enable", platformKey());
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("tab", { name: "All" }));
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    await user.click(await screen.findByRole("menuitem", { name: "Enable" }));
    expect(await notifications().findByText("Terraform enabled")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/platform-keys/opk_terraform/enable")).toHaveLength(1);
  });

  it("undoes enabling a key from the toast", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey({ state: "disabled" })]));
    on("POST", "orgs/:org/platform-keys/:key/enable", platformKey());
    on("POST", "orgs/:org/platform-keys/:key/disable", platformKey({ state: "disabled" }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("tab", { name: "All" }));
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    await user.click(await screen.findByRole("menuitem", { name: "Enable" }));
    await notifications().findByText("Terraform enabled");
    await user.click(notifications().getByRole("button", { name: "Undo" }));
    expect(await notifications().findByText("Terraform disabled")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/platform-keys/opk_terraform/disable")).toHaveLength(1);
  });

  it("offers only archiving for an expired key", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey({ state: "expired", expires_at: fromNow(-DAY) })]));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("tab", { name: "All" }));
    expect(await cellOf("Terraform")).toHaveTextContent("Expired");
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    expect(await screen.findByRole("menuitem", { name: "Archive" })).toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: "Disable" })).not.toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: "Enable" })).not.toBeInTheDocument();
  });

  it("archives a key once confirmed", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("POST", "orgs/:org/platform-keys/:key/archive", platformKey({ state: "archived" }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    await user.click(await screen.findByRole("menuitem", { name: "Archive" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Archive platform key?" });
    expect(confirm).toHaveTextContent(/This can't be undone; its history stays\./);
    await user.click(within(confirm).getByRole("button", { name: "Archive key" }));
    expect(await notifications().findByText("Terraform archived")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/platform-keys/opk_terraform/archive")).toHaveLength(1);
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  it("closes the confirmation and says why when archiving is refused", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("POST", "orgs/:org/platform-keys/:key/archive", apiError(409, "conflict", "The key is in use by a running job."));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    await user.click(await screen.findByRole("menuitem", { name: "Archive" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Archive platform key?" });
    await user.click(within(confirm).getByRole("button", { name: "Archive key" }));
    expect((await notifications().findAllByText("The key is in use by a running job.")).length).toBeGreaterThan(0);
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  it("keeps a key that is being disabled from making another key's archive look busy", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey(), platformKey({ id: "opk_ci", name: "CI deploy" })]));
    on("POST", "orgs/:org/platform-keys/:key/disable", () => new Promise(() => undefined));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    await user.click(await screen.findByRole("menuitem", { name: "Disable" }));
    await waitFor(() => expect(requests("POST", "orgs/:org/platform-keys/:key/disable")).toHaveLength(1));

    await user.click(screen.getByRole("button", { name: "Actions for CI deploy" }));
    await user.click(await screen.findByRole("menuitem", { name: "Archive" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Archive platform key?" });
    expect(within(confirm).getByRole("button", { name: "Archive key" })).not.toHaveAttribute("aria-busy");
    expect(within(confirm).getByRole("button", { name: "Cancel" })).toBeEnabled();
  });

  it("cancels archiving", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    await user.click(await screen.findByRole("menuitem", { name: "Archive" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Archive platform key?" });
    await user.click(within(confirm).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(requests("POST", "orgs/:org/platform-keys/:key/archive")).toHaveLength(0);
  });
  it("rotates a key, keeps the old one for the chosen grace period and shows the new one once", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("POST", "orgs/:org/platform-keys/:key/rotate", createdPlatformKey({ id: "opk_next", rotated_from: "opk_terraform" }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rotate" }));
    const dialog = await screen.findByRole("dialog", { name: /Rotate platform key/ });
    await user.click(within(dialog).getByRole("combobox", { name: "The old key stops" }));
    await user.click(await screen.findByRole("option", { name: "After 7 days" }));
    await user.click(within(dialog).getByRole("button", { name: "Rotate key" }));
    const reveal = await screen.findByRole("dialog", { name: "Platform key rotated" });
    expect(within(reveal).getByText("Copy the new key now: it's shown once, and the old key stops in 7 days.")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/platform-keys/opk_terraform/rotate").map((r) => r.body)).toEqual([{ grace_hours: 168, expires_in_days: 90 }]);
  });

  it("asks to enable a disabled platform key before rotating it", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey({ state: "disabled" })]));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("tab", { name: "All" }));
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    const rotate = await screen.findByRole("menuitem", { name: /Rotate/ });
    expect(rotate).toHaveAttribute("aria-disabled", "true");
    expect(rotate).toHaveTextContent("Enable the key before you rotate it.");
  });

  it("closes the rotation without rotating, and asks before closing the new key", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("POST", "orgs/:org/platform-keys/:key/rotate", createdPlatformKey());
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rotate" }));
    await screen.findByRole("dialog", { name: /Rotate platform key/ });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Rotate platform key/ })).not.toBeInTheDocument());
    expect(requests("POST", "orgs/:org/platform-keys/:key/rotate")).toHaveLength(0);

    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rotate" }));
    const dialog = await screen.findByRole("dialog", { name: /Rotate platform key/ });
    await user.click(await within(dialog).findByRole("button", { name: "Rotate key" }));
    expect(await screen.findByRole("dialog", { name: "Platform key rotated" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await user.click(within(await screen.findByRole("alertdialog", { name: "Did you copy the key?" })).getByRole("button", { name: "Close without copying" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Platform key rotated" })).not.toBeInTheDocument());
  });

  it("says when a replaced key stops and offers no second rotation", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey({ replaced_by: "opk_next", expires_at: fromNow(3 * 3_600_000) })]));
    const { user } = await renderApp(PATH);
    expect(await cellOf("Terraform")).toHaveTextContent("Replaced; stops in 3 h");
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    expect(await screen.findByRole("menuitem", { name: "Disable" })).toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: "Rotate" })).not.toBeInTheDocument();
  });

  it("offers no rotation without the right to create keys", async () => {
    withRights(["org.view", "platform_keys.view", "platform_keys.revoke"], { role: "admin" });
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Actions for Terraform" }));
    await screen.findByRole("menu");
    expect(screen.queryByRole("menuitem", { name: /Rotate/ })).not.toBeInTheDocument();
  });
});

describe("creating a platform key", () => {
  it("creates a key that expires in 90 days and shows its secret once", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([]));
    on("POST", "orgs/:org/platform-keys", createdPlatformKey({ name: "Billing sync" }));
    const { user, dialog } = await openCreate();
    await hoverReason(user, within(dialog).getByRole("button", { name: "Create key" }), "Give the key a name");
    await fill(user, within(dialog).getByRole("textbox", { name: "Name" }), " Billing sync ");
    expect(within(dialog).getByRole("combobox", { name: "Expires" })).toHaveTextContent("In 90 days");
    await user.click(within(dialog).getByRole("button", { name: "Create key" }));
    const reveal = await screen.findByRole("dialog", { name: "Platform key created" });
    expect(reveal).toBe(dialog);
    expect(within(reveal).getByText("Copy the key for Billing sync now; it's shown once and Kaeso stores only a hash.")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/platform-keys").map((r) => r.body)).toEqual([{ name: "Billing sync", expires_in_days: 90 }]);
    await user.click(within(reveal).getByRole("button", { name: "Done" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Did you copy the key?" });
    await user.click(within(confirm).getByRole("button", { name: "Go back" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    await user.keyboard("{Escape}");
    await user.click(within(await screen.findByRole("alertdialog", { name: "Did you copy the key?" })).getByRole("button", { name: "Close without copying" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Platform key created" })).not.toBeInTheDocument());
  });

  it("closes the secret at once after it was copied", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([]));
    on("POST", "orgs/:org/platform-keys", createdPlatformKey());
    const { user, dialog } = await openCreate();
    await fill(user, within(dialog).getByRole("textbox", { name: "Name" }), "Terraform");
    await user.click(within(dialog).getByRole("combobox", { name: "Expires" }));
    await user.click(await screen.findByRole("option", { name: "Never" }));
    await user.click(within(dialog).getByRole("button", { name: "Create key" }));
    const reveal = await screen.findByRole("dialog", { name: "Platform key created" });
    expect(requests("POST", "orgs/:org/platform-keys").map((r) => r.body)).toEqual([{ name: "Terraform" }]);
    expect(within(reveal).getAllByText(/kso_org_secret_value/).length).toBeGreaterThan(0);
    await user.click(within(reveal).getAllByRole("button", { name: /Copy/ })[0] as HTMLElement);
    expect(cachedText()).toContain("kso_org_secret_value");
    await user.click(within(reveal).getByRole("button", { name: "Done" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Platform key created" })).not.toBeInTheDocument());
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    await waitFor(() => expect(cachedText()).not.toContain("kso_org_secret_value"));
  });

  it("needs a date when the key expires on one, and keeps within the organization's limit", async () => {
    signedIn();
    on("GET", "orgs/:org", org({ max_key_lifetime_days: 30 }));
    on("GET", "orgs/:org/platform-keys", paged([]));
    const { user, dialog } = await openCreate();
    await fill(user, within(dialog).getByRole("textbox", { name: "Name" }), "Terraform");
    expect(await within(dialog).findByText("This organization allows keys for up to 30 days.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Expires" }));
    expect(screen.queryByRole("option", { name: "Never" })).not.toBeInTheDocument();
    expect(screen.queryByRole("option", { name: "In 90 days" })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("option", { name: "On a date" }));
    const create = within(dialog).getByRole("button", { name: "Create key" });
    await hoverReason(user, create, "Choose the expiry date");
    await user.click(create);
    expect(requests("POST", "orgs/:org/platform-keys")).toHaveLength(0);
  });

  it("creates a key from the c shortcut that expires on a chosen day", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([]));
    on("POST", "orgs/:org/platform-keys", createdPlatformKey());
    const { user } = await renderApp(PATH);
    await screen.findByText("No active platform keys");
    await user.keyboard("c");
    const dialog = await screen.findByRole("dialog", { name: "Create platform key" });
    await fill(user, within(dialog).getByRole("textbox", { name: "Name" }), "Terraform");
    await user.click(await within(dialog).findByRole("combobox", { name: "Expires" }));
    await user.click(await screen.findByRole("option", { name: "On a date" }));
    await user.click(within(dialog).getByRole("button", { name: /Expiry date/ }));
    const calendar = await screen.findByRole("dialog", { name: /date/i });
    const days = () =>
      within(calendar)
        .queryAllByRole("button")
        .filter((b) => /, \d{4}$/.test(b.getAttribute("aria-label") ?? "") && !b.hasAttribute("disabled"));
    if (days().length === 0) await user.click(within(calendar).getByRole("button", { name: /next month/i }));
    await user.click(days()[0] as HTMLElement);
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Create key" })).not.toHaveAttribute("aria-disabled", "true"));
    await user.click(within(dialog).getByRole("button", { name: "Create key" }));
    await screen.findByRole("dialog", { name: "Platform key created" });
    expect(requests("POST", "orgs/:org/platform-keys").map((r) => r.body)).toEqual([
      { name: "Terraform", expires_on: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/) },
    ]);
  });

  it("stays open and says why when the key is refused", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([]));
    on("POST", "orgs/:org/platform-keys", apiError(422, "invalid_request", "That name is taken.", { param: "name" }));
    const { user, dialog } = await openCreate();
    await fill(user, within(dialog).getByRole("textbox", { name: "Name" }), "Terraform");
    await user.click(within(dialog).getByRole("button", { name: "Create key" }));
    expect((await notifications().findAllByText("That name is taken.")).length).toBeGreaterThan(0);
    expect(screen.getByRole("dialog", { name: "Create platform key" })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    await user.click(within(await screen.findByRole("alertdialog", { name: "Close without saving?" })).getByRole("button", { name: "Close without saving" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Create platform key" })).not.toBeInTheDocument());
  });
});

describe("a platform key's details", () => {
  it("opens a key's details from its row, with who created it and the key that replaced it", async () => {
    signedIn();
    const old = platformKey({ replaced_by: "opk_new", expires_at: fromNow(3 * DAY), last_used_at: fromNow(-5 * 60_000) });
    const fresh = platformKey({
      id: "opk_new",
      redacted: "kso_org_…c3d4",
      rotated_from: "opk_terraform",
      created_by: { kind: "org_platform_key", id: "opk_terraform" },
    });
    on("GET", "orgs/:org/platform-keys", paged([old, fresh]));
    on("GET", "orgs/:org/platform-keys/:key", ({ params }: { params: Record<string, string> }) => (params.key === "opk_new" ? fresh : old));
    const { user, router } = await renderApp(PATH);
    await user.click(await cellOf("kso_org_…a1b2"));
    const sheet = await screen.findByRole("dialog", { name: "Terraform" });
    await waitFor(() => expect(router.state.location.search).toEqual({ key: "opk_terraform" }));
    expect(sheet).toHaveTextContent("Ada Okafor (you)");
    expect(sheet).toHaveTextContent("expires in 3 days");
    expect(sheet).toHaveTextContent("5 min ago");
    expect(within(sheet).getByText("opk_terraform").closest("dd")).toHaveClass("mono");
    expect(within(sheet).getByRole("button", { name: "Actions for Terraform" })).toBeInTheDocument();
    const replaced = await within(sheet).findByRole("link", { name: "kso_org_…c3d4" });
    expect(replaced).toHaveAttribute("href", `${PATH}?key=opk_new`);

    await user.click(replaced);
    await waitFor(() => expect(router.state.location.search).toEqual({ key: "opk_new" }));
    const next = await screen.findByRole("dialog", { name: "Terraform" });
    expect(await within(next).findByRole("link", { name: "kso_org_…a1b2" })).toHaveAttribute("href", `${PATH}?key=opk_terraform`);
    expect(next).toHaveTextContent("Platform key Terraform");
    expect(next).toHaveTextContent("ExpiresNeverLast usedNever");
  });

  it("disables a key from its details", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("GET", "orgs/:org/platform-keys/:key", platformKey());
    on("POST", "orgs/:org/platform-keys/:key/disable", platformKey({ state: "disabled" }));
    const { user, router } = await renderApp(`${PATH}?key=opk_terraform`);
    const sheet = await screen.findByRole("dialog", { name: "Terraform" });
    await user.click(await within(sheet).findByRole("button", { name: "Actions for Terraform" }));
    await user.click(await screen.findByRole("menuitem", { name: "Disable" }));
    expect(await notifications().findByText("Terraform disabled")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("says when the key in the address is gone, and goes back to the list", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("GET", "orgs/:org/platform-keys/:key", apiError(404, "not_found", "No such platform key."));
    const { user, router } = await renderApp(`${PATH}?key=opk_gone`);
    const sheet = await screen.findByRole("dialog", { name: "Platform key" });
    expect(await within(sheet).findByText("This platform key doesn't exist or was removed.")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Back to platform keys" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(screen.queryByRole("dialog", { name: "Platform key" })).not.toBeInTheDocument();
  });

  it("says when a key's details couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("GET", "orgs/:org/platform-keys/:key", apiError(500, "internal", "Kaeso failed."));
    await renderApp(`${PATH}?key=opk_terraform`);
    expect(await screen.findByText("Couldn't load this platform key.")).toBeInTheDocument();
  });
});

describe("a platform key's allowed networks", () => {
  const PUT = "orgs/:org/platform-keys/:key/allowed-networks";

  it("warns before saving a list that leaves the person's own address out", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("GET", "orgs/:org/platform-keys/:key", platformKey());
    on("GET", "me/address", { address: "2001:db8::7" });
    on("PUT", PUT, platformKey({ allowed_networks: ["203.0.113.0/24"] }));
    const { user } = await renderApp(`${PATH}?key=opk_terraform`);
    expect(await screen.findByText("No list of its own; the organization's networks apply.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Edit allowed networks" }));
    await user.type(screen.getByRole("textbox", { name: "Networks" }), "203.0.113.0/24");
    await waitFor(() => expect(requests("GET", "me/address")).toHaveLength(1));
    await user.click(screen.getByRole("button", { name: "Save" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Save a list without your address?" });
    expect(requests("PUT", PUT)).toHaveLength(0);
    await user.click(within(dialog).getByRole("button", { name: "Save anyway" }));
    expect(await notifications().findByText("Allowed networks saved")).toBeInTheDocument();
    expect(requests("PUT", PUT).map((r) => r.body)).toEqual([{ allowed_networks: ["203.0.113.0/24"] }]);
  });

  it("saves a list that holds the person's address without asking", async () => {
    signedIn();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("GET", "orgs/:org/platform-keys/:key", platformKey());
    on("GET", "me/address", { address: "2001:db8::7" });
    on("PUT", PUT, platformKey({ allowed_networks: ["2001:db8::/32"] }));
    const { user } = await renderApp(`${PATH}?key=opk_terraform`);
    await user.click(await screen.findByRole("button", { name: "Edit allowed networks" }));
    await user.type(screen.getByRole("textbox", { name: "Networks" }), "2001:db8::/32");
    await waitFor(() => expect(requests("GET", "me/address")).toHaveLength(1));
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Allowed networks saved")).toBeInTheDocument();
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });
});

describe("platform keys for a member without every Admin right", () => {
  const REFUSAL = "You need every right of the Admin role, which the key acts with; ask an owner or admin.";
  const keyKeeper = (canMint: boolean) =>
    signedIn({
      session: whoAmI({
        memberships: [
          membership({
            role: { id: "role_keys", kind: "custom", name: "Key keeper" },
            preset: null,
            rights: ["org.view", "members.view", "platform_keys.view", "platform_keys.create", "platform_keys.revoke"],
            project_rights: [],
            can_mint_platform_keys: canMint,
          }),
        ],
      }),
    });

  it("disables creating, rotating and the allowed networks with what the member lacks, and keeps the rest", async () => {
    keyKeeper(false);
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("GET", "orgs/:org/platform-keys/:key", platformKey());
    const { user } = await renderApp(PATH);
    await cellOf("Terraform");
    const create = screen.getByRole("button", { name: "Create platform key" });
    expect(create).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, create, REFUSAL);
    await user.keyboard("c");
    expect(screen.queryByRole("dialog", { name: "Create platform key" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Actions for Terraform" }));
    expect(await screen.findByRole("menuitem", { name: "Disable" })).not.toHaveAttribute("aria-disabled");
    expect(screen.getByRole("menuitem", { name: "Archive" })).not.toHaveAttribute("aria-disabled");
    const rotate = screen.getByRole("menuitem", { name: /Rotate/ });
    expect(rotate).toHaveAttribute("aria-disabled", "true");
    expect(rotate).toHaveTextContent(REFUSAL);
    await user.click(rotate);
    expect(screen.queryByRole("dialog", { name: /Rotate platform key/ })).not.toBeInTheDocument();
    await user.keyboard("{Escape}");

    await user.click(await cellOf("Terraform"));
    const sheet = await screen.findByRole("dialog", { name: "Terraform" });
    const edit = await within(sheet).findByRole("button", { name: "Edit allowed networks" });
    expect(edit).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, edit, REFUSAL);
    await user.click(edit);
    expect(within(sheet).queryByRole("textbox", { name: "Networks" })).not.toBeInTheDocument();
    expect(requests("POST", "orgs/:org/platform-keys")).toHaveLength(0);
  });

  it("offers everything once the API says the member holds every Admin right, whatever the role is called", async () => {
    keyKeeper(true);
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("GET", "orgs/:org/platform-keys/:key", platformKey());
    const { user } = await renderApp(`${PATH}?key=opk_terraform`);
    const sheet = await screen.findByRole("dialog", { name: "Terraform" });
    expect(await within(sheet).findByRole("button", { name: "Edit allowed networks" })).not.toHaveAttribute("aria-disabled");
    await user.click(within(sheet).getByRole("button", { name: "Actions for Terraform" }));
    expect(await screen.findByRole("menuitem", { name: "Rotate" })).not.toHaveAttribute("aria-disabled");
  });

  it("leaves an Admin every action", async () => {
    asAdmin();
    on("GET", "orgs/:org/platform-keys", paged([platformKey()]));
    on("GET", "orgs/:org/platform-keys/:key", platformKey());
    const { user } = await renderApp(`${PATH}?key=opk_terraform`);
    const sheet = await screen.findByRole("dialog", { name: "Terraform" });
    expect(await within(sheet).findByRole("button", { name: "Edit allowed networks" })).not.toHaveAttribute("aria-disabled");
    await user.click(within(sheet).getByRole("button", { name: "Actions for Terraform" }));
    expect(await screen.findByRole("menuitem", { name: "Rotate" })).not.toHaveAttribute("aria-disabled");
    await user.keyboard("{Escape}");
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    expect(screen.getByRole("button", { name: "Create platform key" })).not.toHaveAttribute("aria-disabled");
  });

  it("hides editing an archived key's networks without a reason", async () => {
    keyKeeper(false);
    on("GET", "orgs/:org/platform-keys", paged([platformKey({ state: "archived" })]));
    on("GET", "orgs/:org/platform-keys/:key", platformKey({ state: "archived" }));
    await renderApp(`${PATH}?key=opk_terraform`);
    const sheet = await screen.findByRole("dialog", { name: "Terraform" });
    expect(await within(sheet).findByText("No list of its own; the organization's networks apply.")).toBeInTheDocument();
    expect(within(sheet).queryByRole("button", { name: "Edit allowed networks" })).not.toBeInTheDocument();
  });
});
