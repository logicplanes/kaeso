import { describe, expect, it } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import { Button, Sidebar, icons } from "@logicplanes/kaeso-ui";
import { ORG, signedIn } from "~/test/fixtures";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { PageEmpty, PageFilters, PageSection, PageTabs, SettingsPage } from "./settings-page";

const add = (
  <Button size="sm" variant="primary" leadingIcon={icons.add}>
    Add webhook
  </Button>
);
const head = () => document.querySelector<HTMLElement>("[data-settings-head]");
const button = () => screen.getByRole("button", { name: "Add webhook" });

function show(children: React.ReactNode) {
  render(
    <Sidebar.Provider shortcut={false}>
      <SettingsPage title="Webhooks" actions={add}>
        {children}
      </SettingsPage>
    </Sidebar.Provider>,
  );
}

describe("a settings page", () => {
  describe.each([
    ["beside the sidebar", () => undefined, "[data-settings-head]"],
    ["in a phone's bar", asPhone, "[data-page-bar]"],
  ])("%s", (_where, screens, place) => {
    it.each([
      ["account", "/settings/account/notifications", "Notifications", "Account"],
      ["organization", `/settings/orgs/${ORG}/general`, "General", "Northwind Labs"],
      ["instance", "/settings/instance/general", "General", "Instance"],
    ])("of the %s shows its title alone, and the browser says whose it is", async (_whose, path, title, owner) => {
      screens();
      signedIn();
      await renderApp(path);
      await waitFor(() => expect(document.title).toBe(`${title} · ${owner} · Kaeso`));
      const stands = document.querySelector(place);
      expect(screen.getByRole("heading", { level: 1, name: title })).toHaveTextContent(new RegExp(`^${title}$`));
      expect(stands).toContainElement(screen.getByRole("heading", { level: 1 }));
      expect(stands).toHaveTextContent(new RegExp(`^${title}$`));
    });
  });

  it("has nothing but its title in its head, and its action on the line of the section it adds to", () => {
    show(
      <PageSection title="Endpoints">
        <p>The list</p>
      </PageSection>,
    );
    expect(head()).toHaveTextContent(/^Webhooks$/);
    const line = screen.getByRole("heading", { level: 2, name: "Endpoints" }).closest("header");
    expect(line).toContainElement(button());
  });

  it("puts the action into the row of filters over the list, outside their toolbar", () => {
    show(
      <PageFilters>
        <input aria-label="Search" />
      </PageFilters>,
    );
    expect(head()).not.toContainElement(button());
    expect(screen.getByRole("toolbar")).not.toContainElement(button());
    expect(screen.getByRole("toolbar").parentElement?.parentElement).toContainElement(button());
  });

  it("on a phone, has the action once, in the bar", () => {
    asPhone();
    show(
      <PageSection title="Endpoints">
        <p>The list</p>
      </PageSection>,
    );
    expect(document.querySelector("[data-page-bar]")).toContainElement(button());
    expect(screen.getByRole("heading", { name: "Endpoints" }).closest("header")).not.toHaveTextContent("Add webhook");
  });

  it("names the choice between its parts in its first line, with the action at the line's end", () => {
    show(
      <PageTabs
        label="Logging"
        value="settings"
        onChange={() => undefined}
        tabs={[
          { value: "settings", label: "Settings" },
          { value: "storage", label: "Storage", count: 2 },
        ]}
      >
        <PageFilters>
          <input aria-label="Search" />
        </PageFilters>
      </PageTabs>,
    );
    const lines = document.querySelectorAll("[data-settings-line]");
    expect(lines[0]).toContainElement(screen.getByRole("tab", { name: "Storage 2" }));
    expect(lines[0]).toContainElement(button());
    expect(lines[1]).toContainElement(screen.getByRole("textbox", { name: "Search" }));
  });

  describe.each([
    ["beside the sidebar", () => undefined],
    ["on a phone", asPhone],
  ])("with nothing in it, %s", (_where, screens) => {
    it("has its action in the middle of the empty card alone, and the keyboard goes with it to the line once something is there", async () => {
      screens();
      const page = (some: boolean) => (
        <Sidebar.Provider shortcut={false}>
          <SettingsPage title="Webhooks" actions={add}>
            <PageSection title="Endpoints">
              {some ? <p>The list</p> : <PageEmpty icon={icons.api} title="No webhooks yet" description="They post alerts." />}
            </PageSection>
          </SettingsPage>
        </Sidebar.Provider>
      );
      const { rerender } = render(page(false));
      expect(screen.getByRole("heading", { name: "Endpoints" })).toBeInTheDocument();
      const card = screen.getByRole("heading", { name: "No webhooks yet" }).closest<HTMLElement>("[data-framed]");
      expect(card).toContainElement(button());
      button().focus();
      rerender(page(true));
      expect(screen.queryByText("No webhooks yet")).not.toBeInTheDocument();
      expect(button()).toBeInTheDocument();
      await waitFor(() => expect(button()).toHaveFocus());
      rerender(page(false));
      expect(screen.getByRole("heading", { name: "No webhooks yet" }).closest("[data-framed]")).toContainElement(button());
    });
  });
});
