import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ORG, PROJECT, membership, myMembership, signedIn, whoAmI } from "~/test/fixtures";
import { me } from "~/test/fixtures/instance-account";
import { projectData, projectPath } from "~/test/fixtures/project";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";

const PROFILE = "/settings/account/profile";

vi.hoisted(() => window.history.replaceState(null, "", "/settings/account/profile"));

describe("opening the console on a settings page", () => {
  it("shows the settings sidebar", async () => {
    signedIn();
    on("GET", "me", me());
    await renderApp(PROFILE);
    const nav = await screen.findByRole("navigation", { name: "Settings" });
    expect(await within(nav).findByRole("link", { name: "Profile" })).toHaveAttribute("aria-current", "page");
  });
});

describe("the bar of a narrow window", () => {
  const bar = () => {
    const found = document.querySelector<HTMLElement>("[data-phone-bar]");
    if (!found) throw new Error("the page has no phone bar");
    return within(found);
  };

  it("holds the organization's switcher at the start and the button that opens the navigation at the end, without the wordmark", async () => {
    signedIn();
    await renderApp(`/orgs/${ORG}/projects`);
    await screen.findByRole("navigation", { name: "Console" });
    const switcher = await bar().findByRole("button", { name: "Northwind Labs" });
    const buttons = bar().getAllByRole("button");
    expect(buttons).toHaveLength(2);
    expect(buttons[0]).toBe(switcher);
    expect(buttons[1]).toHaveAccessibleName("Open navigation");
    expect(switcher).toHaveAccessibleDescription("Switch or open settings");
    expect(bar().queryByRole("link")).not.toBeInTheDocument();
    expect(bar().queryByRole("img")).not.toBeInTheDocument();
  });

  it("opens the same organization menu as the sidebar's switcher", async () => {
    const second = membership({ org_id: "org_globex", org_name: "Globex" });
    signedIn({
      session: whoAmI({ memberships: [membership(), second] }),
      memberships: [myMembership(), myMembership({ org_id: "org_globex", org_name: "Globex" })],
    });
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const items = async () => {
      const menu = await screen.findByRole("menu");
      const all = [...within(menu).getAllByRole("menuitem"), ...within(menu).queryAllByRole("menuitemradio")].map((i) => i.textContent);
      await user.keyboard("{Escape}");
      await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
      return all;
    };
    await user.click(await within(nav).findByRole("button", { name: "Northwind Labs" }));
    const fromSidebar = await items();
    await user.click(bar().getByRole("button", { name: "Northwind Labs" }));
    expect(await items()).toEqual(fromSidebar);
    expect(fromSidebar).toContain("Organization settings");

    await user.click(bar().getByRole("button", { name: "Northwind Labs" }));
    await user.click(within(await screen.findByRole("menu")).getByRole("menuitemradio", { name: "Globex" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/orgs/org_globex"));
    expect(await bar().findByRole("button", { name: "Globex" })).toBeInTheDocument();
  });

  it("keeps a long name whole in the switcher's accessible name", async () => {
    const name = "Northwind Laboratories for Applied Research and Developments";
    signedIn({ session: whoAmI({ memberships: [membership({ org_name: name })] }), memberships: [myMembership({ org_name: name })] });
    await renderApp(`/orgs/${ORG}/projects`);
    const switcher = await bar().findByRole("button", { name });
    expect(within(switcher).getByText(name)).toHaveClass("truncate");
  });

  it("in a project, shows a phone the organization's picture alone, but still says its name", async () => {
    projectData({});
    signedIn();
    await renderApp(projectPath("limits"));
    const inBar = () => bar().getByRole("button", { name: /^Northwind Labs/ });
    expect(inBar()).toHaveClass("switcher-picture");
    expect(inBar()).toHaveAccessibleDescription("Switch or open settings");
  });

  it("in a project, names an organization that is being deleted on a phone too, with the day", async () => {
    projectData({});
    const leaving = { org_state: "scheduled_for_deletion", org_deletion_due_at: "2027-01-05T00:00:00Z" } as const;
    signedIn({ session: whoAmI({ memberships: [membership(leaving)] }), memberships: [myMembership(leaving)] });
    await renderApp(projectPath("limits"));
    const switcher = bar().getByRole("button", { name: /^Northwind Labs/ });
    expect(switcher).not.toHaveClass("switcher-picture");
    expect(switcher).toHaveTextContent(/Deletion on/);
  });

  it("leaves the start empty outside every organization, as the sidebar's head", async () => {
    signedIn({ session: whoAmI({ memberships: [] }), memberships: [] });
    await renderApp("/");
    await screen.findByRole("navigation", { name: "Console" });
    expect(
      bar()
        .getAllByRole("button")
        .map((b) => b.getAttribute("aria-label")),
    ).toEqual(["Open navigation"]);
    expect(bar().queryByRole("link")).not.toBeInTheDocument();
  });

  it("leads back to the app on a settings page, as the settings sidebar's head, without the wordmark", async () => {
    signedIn();
    on("GET", "me", me());
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: PROJECT }));
    await renderApp(PROFILE);
    const nav = await screen.findByRole("navigation", { name: "Settings" });
    expect(await within(nav).findByRole("link", { name: "Back to app" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`);
    expect(bar().getByRole("link", { name: "Back to app" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`);
    expect(bar().getByRole("button", { name: "Open navigation" })).toBeInTheDocument();
    expect(bar().queryByRole("img")).not.toBeInTheDocument();
  });
});
