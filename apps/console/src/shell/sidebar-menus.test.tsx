import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AppSidebar, Menu } from "@logicplanes/kaeso-ui";
import { NewMenu, OrgActionsMenu } from "./sidebar-menus";

afterEach(() => vi.restoreAllMocks());

function Open({ children }: { children: React.ReactNode }) {
  return (
    <AppSidebar.Provider shortcut={false}>
      <Menu defaultOpen>
        <Menu.Trigger>
          <button type="button">Open</button>
        </Menu.Trigger>
        <Menu.Content>{children}</Menu.Content>
      </Menu>
    </AppSidebar.Provider>
  );
}

describe("the New button's menu", () => {
  it("runs the page's own action, says why it can't, and sets each flow under where it creates", async () => {
    const run = vi.fn();
    render(
      <Open>
        <NewMenu
          entries={[
            { id: "page", label: "Add column", run, shortcut: ["c"], disabledReason: "The playground holds four columns at most" },
            { id: "key", group: "Checkout assistant", label: "Create key", href: "/orgs/org_1/projects/proj_1/keys?create=true" },
            { id: "org", label: "Create organization", run },
          ]}
        />
      </Open>,
    );
    const menu = await screen.findByRole("menu");
    const page = within(menu).getByRole("menuitem", { name: /Add column/ });
    expect(page).toHaveAttribute("aria-disabled", "true");
    expect(within(menu).getByText("The playground holds four columns at most")).toBeInTheDocument();
    expect(within(menu).getByRole("group", { name: "Checkout assistant" })).toContainElement(within(menu).getByRole("menuitem", { name: "Create key" }));
    await userEvent.click(within(menu).getByRole("menuitem", { name: "Create organization" }));
    expect(run).toHaveBeenCalledOnce();
  });

  it("shows an entry without an action as an item that does nothing", async () => {
    render(
      <Open>
        <NewMenu entries={[{ id: "page", label: "Add limit" }]} />
      </Open>,
    );
    expect(await screen.findByRole("menuitem", { name: "Add limit" })).not.toHaveAttribute("aria-disabled");
  });
});

describe("the organization's own menu", () => {
  it("leaves Hide sidebar out in a narrow window, where the sidebar is a sheet", async () => {
    vi.spyOn(window, "matchMedia").mockImplementation((query: string) => ({ matches: false, media: query }) as MediaQueryList);
    render(
      <Open>
        <OrgActionsMenu org="org_1" />
      </Open>,
    );
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Organization settings" })).toHaveAttribute("href", "/settings/orgs/org_1/general");
    expect(within(menu).queryByRole("menuitem", { name: /Hide sidebar/ })).not.toBeInTheDocument();
  });
});
