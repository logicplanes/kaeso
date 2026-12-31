import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import { ORG, OTHER_PROJECT, PROJECT, membership, myMembership, myProject, signedIn, whoAmI } from "~/test/fixtures";
import { apiError, noContent, on, requests } from "~/test/network";
import { notifications } from "~/test/fixtures/org";
import { renderApp } from "~/test/render";
import { atFixtureTime } from "~/test/clock";

atFixtureTime();

const PATH = "/settings/account/memberships";
const CONTOSO = "org_contoso";

function twoOrgs(
  contoso: Partial<Parameters<typeof myMembership>[0]> = {},
  northwind: Partial<Parameters<typeof myMembership>[0]> = {},
  everyProject: string[] = [],
) {
  return signedIn({
    session: whoAmI({ memberships: [membership({ project_rights: everyProject }), membership({ org_id: CONTOSO, org_name: "Contoso" })] }),
    memberships: [
      myMembership(northwind),
      myMembership({ org_id: CONTOSO, org_name: "Contoso", role: { id: "member", kind: "builtin", name: "Member" }, projects: [], ...contoso }),
    ],
  });
}

describe("memberships", () => {
  it("lists each organization with its role and projects", async () => {
    twoOrgs();
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Contoso" })).toBeInTheDocument();
    const northwind = screen.getByRole("group", { name: "Projects in Northwind Labs" });
    expect(within(northwind).getByText("Owner")).toBeInTheDocument();
    expect(within(northwind).getByRole("link", { name: /Checkout assistant/ })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`);
    expect(within(northwind).getByRole("link", { name: /Support triage/ })).toHaveAttribute("href", `/orgs/${ORG}/projects/${OTHER_PROJECT}`);
    const contoso = screen.getByRole("group", { name: "Projects in Contoso" });
    expect(within(contoso).getByText("Member")).toBeInTheDocument();
    expect(within(contoso).getByText("You belong to none of its projects.")).toBeInTheDocument();
  });

  it("pictures each project in its own colour with its first letter, as the sidebar and the switcher do", async () => {
    twoOrgs();
    await renderApp(PATH);
    const northwind = await screen.findByRole("group", { name: "Projects in Northwind Labs" });
    const tile = (name: RegExp) => within(northwind).getByRole("link", { name }).querySelector<HTMLElement>("[aria-hidden]");
    await waitFor(() => expect(tile(/Checkout assistant/)?.style.backgroundColor).toMatch(/^var\(--k-swatch-\d+\)$/));
    expect(tile(/Checkout assistant/)).toHaveTextContent(/^C$/);
    expect(tile(/Support triage/)?.style.backgroundColor).toMatch(/^var\(--k-swatch-\d+\)$/);
    expect(tile(/Support triage/)?.style.backgroundColor).not.toBe(tile(/Checkout assistant/)?.style.backgroundColor);
  });

  it("marks an organization scheduled for deletion and offers no leaving", async () => {
    twoOrgs({
      org_state: "scheduled_for_deletion",
      org_deletion_due_at: "2026-10-22T12:00:00Z",
      projects: [myProject({ id: "proj_c", avatar_url: "/a.webp" })],
    });
    await renderApp(PATH);
    const contoso = await screen.findByRole("group", { name: "Projects in Contoso" });
    expect(within(contoso).getByText("Scheduled for deletion")).toBeInTheDocument();
    expect(within(contoso).getByText("Read-only until 22 Oct 2026; an owner can restore it.")).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Leave organization" })).toHaveLength(1);
  });

  it("says how long a deleted organization stays read-only without a date", async () => {
    twoOrgs({ org_state: "scheduled_for_deletion", org_deletion_due_at: null });
    await renderApp(PATH);
    expect(await screen.findByText("Read-only until it's deleted; an owner can restore it.")).toBeInTheDocument();
  });

  it("says when the person belongs to no organization", async () => {
    signedIn({ session: whoAmI({ memberships: [] }), memberships: [] });
    await renderApp(PATH);
    expect(await screen.findByText("You don't belong to an organization")).toBeInTheDocument();
  });

  it("leaves an organization after confirming", async () => {
    twoOrgs();
    on("DELETE", "me/memberships/:org", noContent);
    const { user } = await renderApp(PATH);
    await screen.findByRole("heading", { name: "Contoso" });
    const buttons = screen.getAllByRole("button", { name: "Leave organization" });
    await user.click(buttons[1] as HTMLElement);
    const confirm = await screen.findByRole("alertdialog", { name: "Leave organization?" });
    await user.click(within(confirm).getByRole("button", { name: "Leave organization" }));
    expect(await notifications().findByText("You left Contoso")).toBeInTheDocument();
    expect(requests("DELETE", "me/memberships/:org").map((r) => r.params.org)).toEqual([CONTOSO]);
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  it("counts the projects someone leaves only when their role reaches no others", async () => {
    twoOrgs();
    const { user } = await renderApp(PATH);
    await screen.findByRole("heading", { name: "Contoso" });
    await user.click(screen.getAllByRole("button", { name: "Leave organization" })[0] as HTMLElement);
    expect(await screen.findByRole("alertdialog")).toHaveTextContent(
      /You leave Northwind Labs and 2 projects; your keys there are archived, and their limits go\./,
    );
  });

  it("gives no number of projects to someone whose role reaches every one", async () => {
    twoOrgs({}, {}, ["project.view"]);
    const { user } = await renderApp(PATH);
    await screen.findByRole("heading", { name: "Contoso" });
    await user.click(screen.getAllByRole("button", { name: "Leave organization" })[0] as HTMLElement);
    expect(await screen.findByRole("alertdialog")).toHaveTextContent(
      "You leave Northwind Labs and its projects; your keys there are archived, and their limits go.",
    );
  });

  it("stays a member when leaving is refused", async () => {
    twoOrgs();
    on("DELETE", "me/memberships/:org", apiError(409, "conflict", "Transfer ownership of Northwind Labs first."));
    const { user } = await renderApp(PATH);
    await screen.findByRole("heading", { name: "Contoso" });
    await user.click(screen.getAllByRole("button", { name: "Leave organization" })[0] as HTMLElement);
    const confirm = await screen.findByRole("alertdialog", { name: "Leave organization?" });
    await user.click(within(confirm).getByRole("button", { name: "Leave organization" }));
    expect((await notifications().findAllByText("Transfer ownership of Northwind Labs first.")).length).toBeGreaterThan(0);
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(screen.getByRole("heading", { name: "Northwind Labs" })).toBeInTheDocument();
  });

  it("says why the only owner can't leave, and lets the others leave", async () => {
    twoOrgs({}, { last_owner: true });
    const { user } = await renderApp(PATH);
    await screen.findByRole("heading", { name: "Contoso" });
    const [northwind, contoso] = screen.getAllByRole("button", { name: "Leave organization" });
    expect(northwind).toBeDisabled();
    expect(
      within(screen.getByRole("group", { name: "Emails about Northwind Labs" })).getByText("You're its only owner; make someone else an owner first."),
    ).toBeVisible();
    await user.click(northwind as HTMLElement);
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    expect(contoso).toBeEnabled();
    expect(
      within(screen.getByRole("group", { name: "Emails about Contoso" })).getByText("You lose its projects, and your keys there are archived."),
    ).toBeVisible();
  });

  it("closes the confirmation without leaving", async () => {
    twoOrgs();
    const { user } = await renderApp(PATH);
    await screen.findByRole("heading", { name: "Contoso" });
    await user.click(screen.getAllByRole("button", { name: "Leave organization" })[0] as HTMLElement);
    const confirm = await screen.findByRole("alertdialog", { name: "Leave organization?" });
    await user.click(within(confirm).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(requests("DELETE", "me/memberships/:org")).toHaveLength(0);
  });

  it("stops and restarts emails about one organization", async () => {
    twoOrgs({ notifications_muted: true });
    on("PUT", "me/memberships/:org/notifications", ({ body }: { body: { muted: boolean } }) => body);
    const { user } = await renderApp(PATH);
    const northwind = within(await screen.findByRole("group", { name: "Emails about Northwind Labs" })).getByRole("switch", {
      name: "Email me about this organization",
    });
    const emails = screen.getAllByRole("group", { name: /^Emails about / });
    expect(emails.map((g) => g.getAttribute("aria-label"))).toEqual(["Emails about Northwind Labs", "Emails about Contoso"]);
    expect(northwind).toBeChecked();
    const contoso = within(screen.getByRole("group", { name: "Emails about Contoso" })).getByRole("switch");
    expect(contoso).not.toBeChecked();
    expect(within(screen.getByRole("group", { name: "Emails about Contoso" })).getByText("Security emails arrive either way.")).toBeInTheDocument();

    await user.click(northwind);
    expect(await notifications().findByText("Emails about Northwind Labs stopped")).toBeInTheDocument();
    expect(northwind).not.toBeChecked();
    await user.click(contoso);
    expect(await notifications().findByText("Emails about Contoso back on")).toBeInTheDocument();
    expect(contoso).toBeChecked();
    expect(requests("PUT", "me/memberships/:org/notifications").map((r) => r.body)).toEqual([{ muted: true }, { muted: false }]);
  });
});
