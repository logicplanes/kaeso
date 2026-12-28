import { act, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ORG, membership, myMembership, signedIn, whoAmI } from "~/test/fixtures";
import { me } from "~/test/fixtures/instance-account";
import { projectData, projectPath } from "~/test/fixtures/project";
import { on } from "~/test/network";
import { asPhone, builtMenu } from "~/test/phone";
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

describe("the bar of a small window", () => {
  const bar = () => {
    const found = document.querySelector<HTMLElement>("[data-page-bar]");
    if (!found) throw new Error("the page has no bar");
    return within(found);
  };
  beforeEach(asPhone);
  afterEach(() => void vi.unstubAllGlobals());

  it("holds the navigation's button, the page's name over the organization's or project's, and what the page makes", async () => {
    signedIn();
    projectData({});
    const { router } = await renderApp(`/orgs/${ORG}/projects`);
    expect(await bar().findByRole("heading", { level: 1, name: "Projects" })).toBeInTheDocument();
    expect(bar().getByText("Northwind Labs")).toBeInTheDocument();
    expect(bar().getAllByRole("button")[0]).toHaveAccessibleName("Open navigation");
    expect(bar().queryByRole("img")).not.toBeInTheDocument();
    await act(() => router.navigate({ to: projectPath("limits") as string }));
    expect(await bar().findByRole("heading", { level: 1, name: "Limits" })).toBeInTheDocument();
    expect(await bar().findByText("Checkout assistant")).toBeInTheDocument();
    expect(screen.getAllByRole("heading", { level: 1 })).toHaveLength(1);
    expect(bar().getAllByRole("button").length).toBeLessThanOrEqual(3);
  });

  it("says on every page that the organization is being deleted, with the day", async () => {
    projectData({});
    const leaving = { org_state: "scheduled_for_deletion", org_deletion_due_at: "2027-01-05T00:00:00Z" } as const;
    signedIn({ session: whoAmI({ memberships: [membership(leaving)] }), memberships: [myMembership(leaving)] });
    await renderApp(projectPath("limits"));
    expect(await screen.findByText(/^Northwind Labs · Deletion on/)).toBeInTheDocument();
    expect(bar().getByText(/^Northwind Labs · Deletion on/)).toBeInTheDocument();
  });

  it("leaves it to the menu to say whose settings a page belongs to", async () => {
    signedIn();
    on("GET", "me", me());
    const { user } = await renderApp(PROFILE);
    await user.click(await bar().findByRole("button", { name: "Open navigation" }));
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const own = await within(nav).findByRole("group", { name: "Account" });
    expect(within(own).getByRole("link", { name: "Profile" })).toHaveAttribute("aria-current", "page");
  });

  it("neither draws nor loads the sidebar until it is asked for", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await bar().findByRole("heading", { level: 1, name: "Projects" });
    expect(screen.queryByRole("navigation", { name: "Console", hidden: true })).not.toBeInTheDocument();
    // Then it is built once the page rests, out of reach and no dialog.
    const waiting = await builtMenu();
    expect(waiting).toHaveAttribute("inert");
    expect(document.querySelector("[role=dialog]")).toBeNull();
    await user.click(bar().getByRole("button", { name: "Open navigation" }));
    expect(await screen.findByRole("navigation", { name: "Console" })).toBeInTheDocument();
  });
});
