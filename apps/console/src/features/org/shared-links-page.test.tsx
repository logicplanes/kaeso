import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import type { SharedLinkView } from "~/api/generated/types";
import { SHARE_URL, sharedLink, sharedView } from "~/test/fixtures/share";
import { asPhone } from "~/test/phone";
import { ADMIN_ORG_RIGHTS, ORG, project, signedIn, whoAmI, withRights } from "~/test/fixtures";
import { member, notifications, paged, security } from "~/test/fixtures/org";
import { apiError, noContent, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { kindLabel } from "./shared-links-page";

const PATH = `/settings/orgs/${ORG}/shared-links`;
const LINKS = "orgs/:org/shared-links";

function linksApi(list: SharedLinkView[]) {
  let current = list;
  on("GET", "orgs/:org/members", paged([member(), member({ user: { id: "usr_grace", name: "Grace Hopper", email: "grace@example.com" } })]));
  on("GET", LINKS, () => page(current));
  on("DELETE", `${LINKS}/:link`, ({ params }: { params: Record<string, string> }) => {
    current = current.filter((l) => l.id !== params["link"]);
    return noContent();
  });
}

describe("the organization's shared links", () => {
  it("lists the links that still work and revokes one", async () => {
    signedIn();
    linksApi([
      sharedLink(),
      sharedLink({
        id: "shl_2",
        kind: "member",
        title: "Grace's usage",
        project: null,
        audience: "members",
        created_by: "usr_grace",
        expires_at: null,
        views: 1,
        last_opened_at: null,
      }),
      sharedLink({ id: "shl_3", title: "Old project", project: "proj_gone" }),
      sharedLink({ id: "shl_4", title: "October snapshot", project: null, live: false, days: null, from: "2026-10-01", to: "2026-10-31" }),
      sharedLink({ id: "shl_5", kind: "budget", title: "Checkout budgets", days: null }),
      sharedLink({ id: "shl_6", title: "Live without days", days: null }),
      sharedLink({ id: "shl_7", title: "Snapshot without days", live: false, days: null }),
    ]);
    const { user } = await renderApp(PATH);

    const list = await screen.findByRole("grid", { name: "Shared links" });
    await waitFor(() => expect(within(list).getAllByText(/^Actions|Opened|Not opened/)).toHaveLength(7));
    const row = (title: string) => within(list).getByText(title).closest("[role=row]") as HTMLElement;
    expect(list).toHaveTextContent(/^Anyone with the link6.*Only members1/);
    expect(row("October spend")).toHaveTextContent("Analytics · Checkout assistant · Last 30 days · Ada Okafor (you)");
    expect(row("October spend")).toHaveTextContent(/Opened 3 times, last .*Until 13 Nov 2026/);
    expect(row("October snapshot")).toHaveTextContent("Analytics · 1 Oct 2026 to 31 Oct 2026 · Ada Okafor (you)");
    expect(row("Checkout budgets")).toHaveTextContent("Budget status · Checkout assistant · Ada Okafor (you)");
    expect(row("Live without days")).toHaveTextContent("Analytics · Checkout assistant · Ada Okafor (you)");
    expect(row("Snapshot without days")).toHaveTextContent("Analytics · Checkout assistant · Ada Okafor (you)");
    expect(row("Old project")).toHaveTextContent("Analytics · … · Last 30 days");
    expect(row("Grace's usage")).toHaveTextContent("Member stats · Last 30 days · Grace Hopper");
    expect(row("Grace's usage")).toHaveTextContent("Not opened yetNo end date");

    await user.click(within(list).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "Revoke" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Revoke link?" });
    expect(dialog).toHaveTextContent("opened 3 times");
    await user.click(within(dialog).getByRole("button", { name: "Revoke link" }));
    await waitFor(() => expect(requests("DELETE", `${LINKS}/:link`).map((r) => r.path)).toEqual([`/platform/v1/orgs/${ORG}/shared-links/shl_1`]));
    expect(await notifications().findByText("October spend no longer works")).toBeInTheDocument();
    await waitFor(() => expect(within(list).queryByText("October spend")).not.toBeInTheDocument());
  });

  it("names an archived project", async () => {
    signedIn();
    on("GET", "orgs/:org/projects", page([project({ id: "proj_old", name: "Summer sale", archived_at: "2026-10-01T00:00:00Z" })]));
    linksApi([sharedLink({ title: "Last summer", project: "proj_old" })]);
    await renderApp(PATH);
    const row = (await screen.findByText("Last summer")).closest("[role=row]") as HTMLElement;
    await waitFor(() => expect(row).toHaveTextContent("Analytics · Summer sale · Last 30 days"));
  });

  it("opens a link to change it from its row", async () => {
    signedIn();
    linksApi([sharedLink()]);
    on("GET", "orgs/:org/security", security({ shared_links: { allow: "anyone", max_days: 90 } }));
    on("GET", `${LINKS}/:link/preview`, sharedView());
    on("PATCH", `${LINKS}/:link`, sharedLink());
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByText("October spend"));
    const change = await screen.findByRole("dialog", { name: "Change the link" });
    await user.click(within(change).getByRole("combobox", { name: "Who can open it" }));
    await user.click(await screen.findByRole("option", { name: "Members of this organization" }));
    await user.click(within(change).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", `${LINKS}/:link`)[0]?.body).toMatchObject({ audience: "members" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Change the link" })).not.toBeInTheDocument());
  });

  it("closes without a change, and gives a link from before addresses were kept a new one on a phone", async () => {
    asPhone();
    signedIn();
    linksApi([sharedLink({ can_copy: false, expires_at: null })]);
    on("GET", "orgs/:org/security", security({ shared_links: { allow: "members", max_days: null } }));
    on("GET", `${LINKS}/:link/preview`, sharedView());
    on("POST", `${LINKS}/:link/renew`, { link: sharedLink(), url: SHARE_URL });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByText("October spend"));
    const change = await screen.findByRole("dialog", { name: "Change the link" });
    expect(within(change).getByRole("combobox", { name: "How long it works" })).toHaveTextContent("No end date");
    await user.click(within(change).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Change the link" })).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "New address for October spend" }));
    await user.click(await screen.findByRole("button", { name: "Copy new address" }));
    await waitFor(async () => expect(await navigator.clipboard.readText()).toBe(SHARE_URL));
  });

  it.each([
    [
      { kind: "member", project: null, member: "usr_lin", title: "Lin Park's usage" },
      { kind: "member", member: "Lin Park" },
      "Member names",
      "A member's usage",
    ],
    [{ project: null, title: "Northwind Labs usage" }, { project: null }, "The organization's name", "Usage"],
  ])("takes the name out of a title nobody gave when it is hidden: %o", async (link, shows, name, title) => {
    signedIn();
    linksApi([sharedLink(link)]);
    on("GET", "orgs/:org/security", security({ shared_links: { allow: "anyone", max_days: null } }));
    on("GET", `${LINKS}/:link/preview`, sharedView({ ...shows, title: link.title }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByText(link.title));
    const change = await screen.findByRole("dialog", { name: "Change the link" });
    await waitFor(() => expect(within(change).getByText(/^What the other person sees/)).toBeInTheDocument());
    await user.click(within(change).getByRole("checkbox", { name }));
    expect(within(change).getByRole("textbox", { name: "Title" })).toHaveValue(title);
  });

  it("only lists the links on a read-only demo", async () => {
    signedIn({ session: whoAmI({ demo: true }) });
    linksApi([sharedLink()]);
    const { user } = await renderApp(PATH);
    const list = await screen.findByRole("grid", { name: "Shared links" });
    await user.click(await within(list).findByText("October spend"));
    expect(within(list).queryByRole("button", { name: /October spend/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("finds one of many by its title, its project or who made it, and offers no search for a few", async () => {
    signedIn();
    linksApi([
      ...Array.from({ length: 9 }, (_, i) => sharedLink({ id: `shl_${i}`, title: `Week ${i}` })),
      sharedLink({ id: "shl_g", title: "Board", created_by: "usr_grace" }),
    ]);
    const { user } = await renderApp(PATH);
    const search = await screen.findByRole("searchbox", { name: "Search shared links" });
    await user.type(search, "week 3");
    expect(screen.getByText("Week 3")).toBeInTheDocument();
    expect(screen.queryByText("Week 4")).not.toBeInTheDocument();
    await user.clear(search);
    await user.type(search, "grace");
    expect(await screen.findByText("Board")).toBeInTheDocument();
    expect(screen.queryByText("Week 3")).not.toBeInTheDocument();
    await user.clear(search);
    await user.type(search, "nothing");
    expect(await screen.findByText("No links match “nothing”")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /^Clear/ }));
    expect(await screen.findByText("Week 3")).toBeInTheDocument();
  });

  it("stands in two lines under its title on a phone", async () => {
    asPhone();
    signedIn();
    linksApi([sharedLink()]);
    await renderApp(PATH);
    const row = (await screen.findByText("October spend")).closest("[role=row]");
    expect(row).toHaveTextContent(/Until 13 Nov 2026 · Opened 3 times/);
    expect(screen.queryByRole("searchbox", { name: "Search shared links" })).not.toBeInTheDocument();
  });

  it("calls them one's own without the right to manage them", async () => {
    withRights(ADMIN_ORG_RIGHTS.filter((r) => r !== "usage.share.manage"));
    linksApi([sharedLink()]);
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Your links" })).toBeInTheDocument();
    expect((await screen.findByText("October spend")).closest("[role=row]")).not.toHaveTextContent("Ada Okafor");
  });

  it("says when there are none, or they couldn't load", async () => {
    signedIn();
    linksApi([]);
    await renderApp(PATH);
    expect(await screen.findByText("No shared links")).toBeInTheDocument();
  });

  it("says when the list couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    on("GET", LINKS, apiError(503, "unavailable", "The gateway failed."));
    await renderApp(PATH);
    expect(await screen.findByText("The shared links couldn't load")).toBeInTheDocument();
  });

  it("names each kind of link", () => {
    expect(["analytics", "member", "budget", "project_card"].map(kindLabel)).toEqual(["Analytics", "Member stats", "Budget status", "Project summary"]);
  });
});

describe("the organization's shared links policy", () => {
  it("chooses who links reach and how long they last", async () => {
    signedIn();
    let current = security({ shared_links: { allow: "members", max_days: 90 } });
    on("GET", "orgs/:org/security", () => current);
    on("PUT", "orgs/:org/security/shared-links", ({ body }: { body: { allow: string; max_days: number | null } }) => {
      current = { ...current, shared_links: body };
      return body;
    });
    const { user } = await renderApp(`/settings/orgs/${ORG}/security`);

    const allow = await screen.findByRole("combobox", { name: "Allow shared links" });
    expect(allow).toHaveTextContent("Members only");
    await user.click(allow);
    await user.click(await screen.findByRole("option", { name: "Anyone with the link" }));
    expect(await notifications().findByText("Shared links saved")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Allow shared links" })).toHaveTextContent("Anyone with the link"));
    await user.click(screen.getByRole("combobox", { name: "Longest expiry" }));
    await user.click(await screen.findByRole("option", { name: "No limit" }));
    await waitFor(() => expect(requests("PUT", "orgs/:org/security/shared-links")).toHaveLength(2));
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Longest expiry" })).toHaveTextContent("No limit"));
    await user.click(screen.getByRole("combobox", { name: "Longest expiry" }));
    await user.click(await screen.findByRole("option", { name: "After 7 days" }));
    await waitFor(() =>
      expect(requests("PUT", "orgs/:org/security/shared-links").map((r) => r.body)).toEqual([
        { allow: "anyone", max_days: 90 },
        { allow: "anyone", max_days: null },
        { allow: "anyone", max_days: 7 },
      ]),
    );
  });

  it("says who can change it to those who can't", async () => {
    withRights(ADMIN_ORG_RIGHTS.filter((r) => r !== "usage.share.manage"));
    on("GET", "orgs/:org/security", security());
    await renderApp(`/settings/orgs/${ORG}/security`);
    expect(await screen.findByRole("combobox", { name: "Allow shared links" })).toBeDisabled();
    expect(screen.getByText(/Manage shared links/)).toBeInTheDocument();
  });
});
