import { describe, expect, it, vi } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ALL_ORG_RIGHTS, ORG, exchangeRates, membership, org, signedIn, whoAmI, withRights } from "~/test/fixtures";
import { OTHER_USER, THIRD_USER, hoverReason, member, notifications, roleGrant } from "~/test/fixtures/org";
import { methods } from "~/test/fixtures/public";
import { apiError, json, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { atFixtureTime } from "~/test/clock";

atFixtureTime();

const PATH = `/settings/orgs/${ORG}/general`;

describe("organization general settings", () => {
  it("shows the organization's picture, name, id and creation date", async () => {
    signedIn();
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "General", level: 1 })).toBeInTheDocument();
    expect(await screen.findByRole("textbox", { name: "Organization name" })).toHaveValue("Northwind Labs");
    expect(screen.getByText("Organization id")).toBeInTheDocument();
    expect(screen.getByText(ORG)).toBeInTheDocument();
    expect(screen.getByText("15 Oct 2026")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Upload" })).toBeInTheDocument();
  });

  it("renames the organization with the trimmed name", async () => {
    signedIn();
    on("PATCH", "orgs/:org", ({ body }: { body: { name: string } }) => org({ name: body.name }));
    const { user } = await renderApp(PATH);
    const input = await screen.findByRole("textbox", { name: "Organization name" });
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    await user.clear(input);
    await hoverReason(user, screen.getByRole("button", { name: "Save" }), "Enter a name");
    await user.type(input, "  Contoso  ");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Name saved")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org").map((r) => r.body)).toEqual([{ name: "Contoso" }]);
  });

  it("saves the name when Enter is pressed", async () => {
    signedIn();
    on("PATCH", "orgs/:org", org({ name: "Contoso" }));
    const { user } = await renderApp(PATH);
    const input = await screen.findByRole("textbox", { name: "Organization name" });
    await user.type(input, "{Enter}");
    expect(requests("PATCH", "orgs/:org")).toHaveLength(0);
    await user.clear(input);
    await user.type(input, "Contoso{Enter}");
    await waitFor(() => expect(requests("PATCH", "orgs/:org").map((r) => r.body)).toEqual([{ name: "Contoso" }]));
  });

  it("sends the name once while the rename is on its way", async () => {
    signedIn();
    let answer: (view: unknown) => void = () => {};
    on("PATCH", "orgs/:org", () => new Promise((resolve) => (answer = resolve)));
    const { user } = await renderApp(PATH);
    const input = await screen.findByRole("textbox", { name: "Organization name" });
    await user.clear(input);
    await user.type(input, "Contoso{Enter}{Enter}");
    answer(org({ name: "Contoso" }));
    expect(await notifications().findByText("Name saved")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org")).toHaveLength(1);
  });

  it("shows the API's message when the rename is refused", async () => {
    signedIn();
    on("PATCH", "orgs/:org", apiError(422, "invalid_request", "That name is taken.", { param: "name" }));
    const { user } = await renderApp(PATH);
    const input = await screen.findByRole("textbox", { name: "Organization name" });
    await user.clear(input);
    await user.type(input, "Contoso");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("That name is taken.")).toBeInTheDocument();
  });

  it("sets the currency the organization shows all money in", async () => {
    signedIn();
    let view = org();
    on("GET", "orgs/:org", () => view);
    on("PATCH", "orgs/:org", ({ body }: { body: { currency: string } }) => (view = org({ currency: body.currency })));
    const { user } = await renderApp(PATH);

    const currency = await screen.findByRole("combobox", { name: "Currency" });
    await waitFor(() => expect(currency).toHaveTextContent("USD"));
    // The select is the row's control, at its end, not inside a box wider than itself.
    expect(currency.closest("[data-row-control]")?.firstElementChild).toBe(currency);
    await user.click(currency);
    expect(await screen.findByRole("option", { name: /^USD.*US Dollar/ })).toBeInTheDocument();
    await user.click(await screen.findByRole("option", { name: /^EUR.*Euro/ }));
    expect(await notifications().findByText("Amounts now show in EUR")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Currency" })).toHaveTextContent("EUR"));
    expect(requests("PATCH", "orgs/:org").map((r) => r.body)).toEqual([{ currency: "EUR" }]);
    await waitFor(() => expect(requests("GET", "me/memberships").length).toBeGreaterThan(1));
  });

  it("sets the time zone the organization's limits start over in, and back to the instance's", async () => {
    signedIn();
    let view = org();
    on("GET", "orgs/:org", () => view);
    on("PATCH", "orgs/:org", ({ body }: { body: { limits_time_zone: string | null } }) => (view = org({ limits_time_zone: body.limits_time_zone })));
    const { user } = await renderApp(PATH);
    const zone = await screen.findByRole("combobox", { name: "Time zone for limits" });
    await waitFor(() => expect(zone).toHaveValue("The instance's time zone"));
    await user.click(zone);
    await user.keyboard("Tokyo");
    await waitFor(() => expect(document.querySelectorAll('[role="option"]')).toHaveLength(1));
    await user.keyboard("{Enter}");
    expect(await notifications().findByText("Limits now start over in Asia/Tokyo")).toBeInTheDocument();
    expect(zone).toHaveFocus();
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Time zone for limits" })).toHaveValue("Asia/Tokyo"));
    await user.click(screen.getByRole("combobox", { name: "Time zone for limits" }));
    await user.keyboard("{Control>}a{/Control}instance");
    await waitFor(() => expect(document.querySelectorAll('[role="option"]')).toHaveLength(1));
    await user.keyboard("{Enter}");
    expect(await notifications().findByText("Limits now start over in the instance's time zone")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org").map((r) => r.body)).toEqual([{ limits_time_zone: "Asia/Tokyo" }, { limits_time_zone: null }]);
  });

  it("shows a chosen time zone at once, keeps the focus while it is saved, and goes back when it is refused", async () => {
    signedIn();
    on("GET", "orgs/:org", () => org({ limits_time_zone: "Europe/Berlin" }));
    let refuse!: () => void;
    const asked = new Promise<void>((resolve) => (refuse = resolve));
    on("PATCH", "orgs/:org", async () => {
      await asked;
      return apiError(422, "invalid_request", "Kaeso doesn't know that time zone.", { param: "limits_time_zone" });
    });
    const { user } = await renderApp(PATH);
    const zone = await screen.findByRole("combobox", { name: "Time zone for limits" });
    await user.click(zone);
    await user.keyboard("Tokyo{Enter}");
    await waitFor(() => expect(zone).toHaveAttribute("aria-busy", "true"));
    expect(zone).toHaveValue("Asia/Tokyo");
    expect(zone).toHaveFocus();
    refuse();
    await waitFor(() => expect(zone).toHaveValue("Europe/Berlin"));
    expect(zone).not.toHaveAttribute("aria-busy");
    expect(zone).toHaveFocus();
  });

  it("shows the limits' time zone to those who can't change it", async () => {
    withRights(["org.view"], { role: "admin" });
    on("GET", "orgs/:org", () => org({ limits_time_zone: "Europe/Berlin" }));
    await renderApp(PATH);
    expect(await screen.findByText("Europe/Berlin")).toBeInTheDocument();
  });

  it("names the instance's time zone once the gateway has told it", async () => {
    withRights(["org.view"], { role: "admin" });
    on("GET", "orgs/:org", () => json(org(), { headers: { "kaeso-time-zone": "Asia/Kolkata" } }));
    await renderApp(PATH);
    expect(await screen.findByText("Asia/Kolkata (instance)")).toBeInTheDocument();
  });

  it("keeps the currency when changing it is refused", async () => {
    signedIn();
    on(
      "PATCH",
      "orgs/:org",
      apiError(400, "invalid_request", "Kaeso has no exchange rate for EUR; use a currency from `exchange-rates`.", { param: "currency" }),
    );
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("combobox", { name: "Currency" }));
    await user.click(await screen.findByRole("option", { name: /^EUR/ }));
    expect(await notifications().findByText(/^Kaeso has no exchange rate for EUR/)).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Currency" })).toHaveTextContent("USD"));
  });

  it("offers only dollars until the install has exchange rates, and says why", async () => {
    signedIn();
    on("GET", "me/exchange-rates", exchangeRates({}, true));
    const { user } = await renderApp(PATH);

    const only = await screen.findByRole("combobox", { name: "Currency" });
    await waitFor(() => expect(only).toHaveAttribute("aria-disabled", "true"));
    expect(only).toHaveTextContent("USD");
    await hoverReason(user, only, "No exchange rates yet: Kaeso fetches the ECB's once a working day");
  });

  it("says when the install has exchange rates turned off", async () => {
    signedIn();
    on("GET", "me/exchange-rates", exchangeRates({ fetching: false }, true));
    const { user } = await renderApp(PATH);

    const only = await screen.findByRole("combobox", { name: "Currency" });
    await waitFor(() => expect(only).toHaveAttribute("aria-disabled", "true"));
    await hoverReason(user, only, "Exchange rates are off on this install");
  });

  it("shows the currency without a choice to people without Edit organization", async () => {
    withRights(["org.view"], { role: "admin" });
    on("GET", "orgs/:org", org({ currency: "EUR" }));
    await renderApp(PATH);
    expect(await screen.findByText("EUR · Euro")).toBeInTheDocument();
    expect(screen.queryByRole("combobox", { name: "Currency" })).not.toBeInTheDocument();
  });

  it("locks the name and picture for people without Edit organization", async () => {
    withRights(["org.view"], { role: "admin" });
    const { user } = await renderApp(PATH);
    const input = await screen.findByRole("textbox", { name: "Organization name" });
    expect(input).toBeDisabled();
    expect(screen.getByRole("button", { name: "Upload" })).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, screen.getByRole("button", { name: "Upload" }), "You need Edit organization; ask an owner or admin for it.");
    expect(requests("GET", "orgs/:org/rights/:right/grantors")).toHaveLength(0);
    expect(screen.queryByRole("button", { name: "Transfer ownership" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete organization" })).not.toBeInTheDocument();
  });

  it("hides the page from people who can't view the organization", async () => {
    withRights([], { role: "admin" });
    await renderApp(PATH);
    expect(await screen.findByText("You can't see the general settings here")).toBeInTheDocument();
    expect(screen.getByText("You need View organization; ask an owner or admin for it.")).toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: "Organization name" })).not.toBeInTheDocument();
  });

  it("goes home from the settings of an organization the person doesn't belong to", async () => {
    signedIn();
    await renderApp("/settings/orgs/org_contoso/general");
    expect(await notifications().findByText("That organization doesn't exist or you can't access it")).toBeInTheDocument();
    await waitFor(() => expect(window.location.pathname).not.toContain("org_contoso"));
    expect(screen.queryByRole("heading", { name: "General", level: 1 })).not.toBeInTheDocument();
  });

  it("says when the organization couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org", apiError(403, "forbidden", "The gateway failed."));
    await renderApp(PATH);
    expect(await screen.findByText("The organization couldn't load")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "The organization couldn't load" }).closest("[role=alert]")).toHaveTextContent("The gateway failed.");
    expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
  });

  it("rejects pictures that aren't images and removes the current one", async () => {
    signedIn();
    on("GET", "orgs/:org", org({ avatar_url: "/avatars/org.webp" }));
    on("DELETE", "orgs/:org/avatar", org());
    const { user, container } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Remove" }));
    expect(await notifications().findByText("Picture removed")).toBeInTheDocument();
    expect(requests("DELETE", "orgs/:org/avatar")).toHaveLength(1);
    const picker = container.ownerDocument.querySelector<HTMLInputElement>('input[type="file"]');
    expect(picker).not.toBeNull();
    await userEvent.setup({ applyAccept: false }).upload(picker as HTMLInputElement, new File(["%PDF"], "logo.pdf", { type: "application/pdf" }));
    expect(await notifications().findByText("Choose a PNG, JPEG or WebP image.")).toBeInTheDocument();
  });

  it("uploads a new picture as a square image", async () => {
    signedIn();
    on("PUT", "orgs/:org/avatar", org({ avatar_url: "/avatars/org.webp" }));
    const close = vi.fn();
    vi.stubGlobal(
      "createImageBitmap",
      vi.fn(async () => ({ width: 400, height: 300, close })),
    );
    const draw = vi.fn();
    const context = vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({ drawImage: draw, imageSmoothingQuality: "low" } as never);
    const blob = vi
      .spyOn(HTMLCanvasElement.prototype, "toBlob")
      .mockImplementation((done: BlobCallback) => done(new Blob([new Uint8Array([1, 2, 3])], { type: "image/webp" })));
    try {
      const { user, container } = await renderApp(PATH);
      await screen.findByRole("button", { name: "Upload" });
      const picker = container.ownerDocument.querySelector<HTMLInputElement>('input[type="file"]') as HTMLInputElement;
      await user.upload(picker, new File(["png"], "logo.png", { type: "image/png" }));
      expect(await notifications().findByText("Picture saved")).toBeInTheDocument();
      expect(requests("PUT", "orgs/:org/avatar").map((r) => r.body)).toEqual([{ content_type: "image/webp", data: btoa("\u0001\u0002\u0003") }]);
      expect(draw).toHaveBeenCalledWith(expect.anything(), 50, 0, 300, 300, 0, 0, 256, 256);
    } finally {
      context.mockRestore();
      blob.mockRestore();
      vi.unstubAllGlobals();
    }
  });
});

describe("transferring ownership", () => {
  const members = [
    member(),
    member({ user: { id: OTHER_USER, name: "Grace Hopper", email: "grace@example.com" }, grant: roleGrant("admin", "Admin") }),
    member({ user: { id: THIRD_USER, name: "Linus Park", email: "linus@example.com", state: "suspended" }, grant: roleGrant("member", "Member") }),
  ];

  it("makes an active member an owner in your place", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page(members));
    on("POST", "orgs/:org/ownership-transfer", members[1]);
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Transfer ownership" }));
    const dialog = await screen.findByRole("dialog", { name: "Transfer ownership" });
    expect(within(dialog).getByText("Choose the member who becomes an owner; you become an admin.")).toBeInTheDocument();
    await hoverReason(user, within(dialog).getByRole("button", { name: "Transfer ownership" }), "Choose a member");
    await user.click(within(dialog).getByRole("combobox", { name: "New owner" }));
    expect(screen.queryByRole("option", { name: /Linus Park/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /Ada Okafor/ })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("option", { name: /Grace Hopper/ }));
    expect(await within(dialog).findByText("Grace Hopper becomes an owner and you become an admin.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Transfer ownership" }));
    expect(await notifications().findByText("Grace Hopper is an owner now; you're an admin")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/ownership-transfer").map((r) => r.body)).toEqual([{ user_id: OTHER_USER }]);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Transfer ownership" })).not.toBeInTheDocument());
  });

  it("stays open while the transfer is on its way, so it can't be sent twice", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page(members));
    let respond: (body: unknown) => void = () => undefined;
    on("POST", "orgs/:org/ownership-transfer", () => new Promise((resolve) => (respond = resolve)));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Transfer ownership" }));
    const dialog = await screen.findByRole("dialog", { name: "Transfer ownership" });
    await user.click(within(dialog).getByRole("combobox", { name: "New owner" }));
    await user.click(await screen.findByRole("option", { name: /Grace Hopper/ }));
    await user.click(within(dialog).getByRole("button", { name: "Transfer ownership" }));
    await waitFor(() => expect(requests("POST", "orgs/:org/ownership-transfer")).toHaveLength(1));
    await user.keyboard("{Escape}");
    expect(screen.getByRole("dialog", { name: "Transfer ownership" })).toBe(dialog);
    expect(within(dialog).getByRole("button", { name: "Close" })).toBeDisabled();
    respond(members[1]);
    expect(await notifications().findByText("Grace Hopper is an owner now; you're an admin")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/ownership-transfer")).toHaveLength(1);
  });

  it("transfers with the keyboard only once a member is chosen", async () => {
    const hedy = member({
      user: { id: "usr_hedy", name: "Hedy Lamarr", email: null, avatar_url: "/avatars/hedy.webp" },
      grant: roleGrant("member", "Member"),
    });
    signedIn();
    on("GET", "orgs/:org/members", page([...members, hedy]));
    on("POST", "orgs/:org/ownership-transfer", hedy);
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Transfer ownership" }));
    const dialog = await screen.findByRole("dialog", { name: "Transfer ownership" });
    await user.click(within(dialog).getByRole("combobox", { name: "New owner" }));
    await user.keyboard("{Control>}{Enter}{/Control}");
    expect(requests("POST", "orgs/:org/ownership-transfer")).toHaveLength(0);
    const option = await screen.findByRole("option", { name: /Hedy Lamarr/ });
    expect(option.querySelector('img[src="/avatars/hedy.webp"]')).not.toBeNull();
    await user.click(option);
    expect(await within(dialog).findByText("Hedy Lamarr becomes an owner and you become an admin.")).toBeInTheDocument();
    await user.keyboard("{Control>}{Enter}{/Control}");
    expect(await notifications().findByText("Hedy Lamarr is an owner now; you're an admin")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/ownership-transfer").map((r) => r.body)).toEqual([{ user_id: "usr_hedy" }]);
  });

  it("says the members are loading until they arrive", async () => {
    signedIn();
    let release: () => void = () => undefined;
    on("GET", "orgs/:org/members", () => new Promise((resolve) => (release = () => resolve(page(members)))));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Transfer ownership" }));
    const dialog = await screen.findByRole("dialog", { name: "Transfer ownership" });
    expect(within(dialog).getByRole("combobox", { name: "New owner" })).toHaveAttribute("placeholder", "Loading members…");
    release();
    await waitFor(() => expect(within(dialog).getByRole("combobox", { name: "New owner" })).toHaveAttribute("placeholder", "Choose a member"));
  });

  it("forgets the chosen member when cancelled, so it opens with no one chosen", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page(members));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Transfer ownership" }));
    const dialog = await screen.findByRole("dialog", { name: "Transfer ownership" });
    await user.click(within(dialog).getByRole("combobox", { name: "New owner" }));
    await user.click(await screen.findByRole("option", { name: /Grace Hopper/ }));
    expect(await within(dialog).findByText("Grace Hopper becomes an owner and you become an admin.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Transfer ownership" })).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Transfer ownership" }));
    const again = await screen.findByRole("dialog", { name: "Transfer ownership" });
    expect(within(again).getByText("Choose the member who becomes an owner; you become an admin.")).toBeInTheDocument();
    expect(within(again).getByRole("combobox", { name: "New owner" })).toHaveValue("");
    expect(within(again).getByRole("button", { name: "Transfer ownership" })).toHaveAttribute("aria-disabled", "true");
  });

  it("closes without transferring when cancelled", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page(members));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Transfer ownership" }));
    const dialog = await screen.findByRole("dialog", { name: "Transfer ownership" });
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Transfer ownership" })).not.toBeInTheDocument());
    expect(requests("POST", "orgs/:org/ownership-transfer")).toHaveLength(0);
  });
});

describe("deleting the organization", () => {
  it("schedules the deletion once the name is typed", async () => {
    signedIn();
    on("DELETE", "orgs/:org", org({ state: "scheduled_for_deletion" }));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("Keys stop at once; it stays restorable for 7 days.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete organization" }));
    const dialog = await screen.findByRole("dialog", { name: "Delete organization?" });
    expect(within(dialog).getByText("Every API key of the organization stops working.")).toBeInTheDocument();
    const typed = within(dialog).getByRole("textbox", { name: /^Type .* to confirm$/ });
    await user.type(typed, "Northwind");
    const blocked = within(dialog).getByRole("button", { name: "Delete organization" });
    await hoverReason(user, blocked, "Type Northwind Labs to confirm");
    await user.click(blocked);
    expect(requests("DELETE", "orgs/:org")).toHaveLength(0);
    await user.type(typed, " Labs");
    await user.click(within(dialog).getByRole("button", { name: "Delete organization" }));
    expect(await notifications().findByText("Northwind Labs is scheduled for deletion")).toBeInTheDocument();
    expect(requests("DELETE", "orgs/:org")).toHaveLength(1);
  });

  it("says that nobody is told of the deletion where the install sends no email", async () => {
    signedIn();
    on("GET", "auth/methods", methods({ sends_email: false }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Delete organization" }));
    const dialog = await screen.findByRole("dialog", { name: "Delete organization?" });
    expect(within(dialog).getByText("Nobody is told by email here; it's deleted for good after 7 days.")).toBeInTheDocument();
  });

  it("says why when the deletion is refused, and keeps the dialog with what was typed", async () => {
    signedIn();
    on("DELETE", "orgs/:org", apiError(409, "conflict", "Billing is still open."));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Delete organization" }));
    const dialog = await screen.findByRole("dialog", { name: "Delete organization?" });
    await user.type(within(dialog).getByRole("textbox", { name: /^Type .* to confirm$/ }), "Northwind Labs{Enter}");
    expect(await notifications().findByText("Billing is still open.")).toBeInTheDocument();
    expect(within(dialog).getByRole("textbox", { name: "Type Northwind Labs to confirm" })).toHaveValue("Northwind Labs");
    expect(within(dialog).getByRole("button", { name: "Delete organization" })).toBeEnabled();
  });

  it("forgets what was typed when the dialog is closed", async () => {
    signedIn();
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Delete organization" }));
    const dialog = await screen.findByRole("dialog", { name: "Delete organization?" });
    await user.type(within(dialog).getByRole("textbox", { name: "Type Northwind Labs to confirm" }), "Northwind");
    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Delete organization?" })).not.toBeInTheDocument());
    expect(requests("DELETE", "orgs/:org")).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Delete organization" }));
    const again = await screen.findByRole("dialog", { name: "Delete organization?" });
    expect(within(again).getByRole("textbox", { name: "Type Northwind Labs to confirm" })).toHaveValue("");
  });

  it("isn't offered when the install doesn't allow deleting organizations", async () => {
    withRights(ALL_ORG_RIGHTS, { role: "admin", session: { org_deletion: { allowed: false, grace_days: 7 } } });
    await renderApp(PATH);
    expect(await screen.findByRole("textbox", { name: "Organization name" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete organization" })).not.toBeInTheDocument();
  });

  it("shows the deletion banner instead when the organization is already scheduled", async () => {
    signedIn({ session: whoAmI({ memberships: [membership({ org_state: "scheduled_for_deletion", org_deletion_due_at: "2026-10-22T12:00:00Z" })] }) });
    on("GET", "orgs/:org", org({ state: "scheduled_for_deletion" }));
    await renderApp(PATH);
    expect(await screen.findByText("This organization is scheduled for deletion")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Organization name" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete organization" })).not.toBeInTheDocument();
  });
});

describe("the organization settings entry", () => {
  it("opens the general page", async () => {
    signedIn();
    await renderApp(`/settings/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "General", level: 1 })).toBeInTheDocument();
    expect(window.location.pathname).toBe(PATH);
  });
});

describe("the reason a locked change names", () => {
  it("names who can give the right when the person can see the members", async () => {
    withRights(["org.view", "members.view"], { role: "admin" });
    on("GET", "orgs/:org/members", page([]));
    on("GET", "orgs/:org/rights/:right/grantors", { data: [{ id: "usr_owner", name: "Grace Hopper", email: null, state: "active" }] });
    const { user } = await renderApp(PATH);
    const upload = await screen.findByRole("button", { name: "Upload" });
    await waitFor(() => expect(requests("GET", "orgs/:org/rights/:right/grantors")).toHaveLength(1));
    expect(upload).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, upload, "You need Edit organization; ask Grace Hopper for it.");
  });
});
