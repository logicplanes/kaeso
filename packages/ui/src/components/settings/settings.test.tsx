import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import userEvent from "@testing-library/user-event";
import { SettingsGroup, SettingsPanel, SettingsRow } from "./settings.js";
import { Section } from "../section/section.js";
import { Switch } from "@logicplanes/taso/switch";
import { Button } from "@logicplanes/taso/button";
import { Combobox } from "@logicplanes/taso/combobox";
import { Select } from "@logicplanes/taso/select";
import { Dialog } from "@logicplanes/taso/dialog";
import { Field } from "@logicplanes/taso/field";
import { Input } from "@logicplanes/taso/input";
import { icons } from "../../icons/vocabulary.js";

describe("Settings", () => {
  it("lays out a section with rows that link, act, show a value or hold a control", async () => {
    const onClick = vi.fn();
    render(
      <Section spacing="settings" title="Security" description="How people sign in." actions={<button>Audit log</button>}>
        <SettingsGroup aria-label="Sign-in">
          <SettingsRow title="Single sign-on" description="Okta" href="/settings/sso" icon={icons.key} data-force="hover" />
          <SettingsRow title="Sessions" value="3 active" onClick={onClick} data-force="focus" />
          <SettingsRow title="Require two-factor" control={<Switch aria-label="Require two-factor" />} id="2fa" />
          <SettingsRow title="Delete organization" danger data-force="hover" />
        </SettingsGroup>
      </Section>,
    );
    expect(screen.getByRole("heading", { name: "Security" })).toBeInTheDocument();
    expect(screen.getByText("How people sign in.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Single sign-on/ })).toHaveAttribute("href", "/settings/sso");
    await userEvent.click(screen.getByRole("button", { name: /Sessions/ }));
    expect(onClick).toHaveBeenCalled();
    expect(screen.getByText("Require two-factor", { selector: "span" })).toHaveAttribute("id", "2fa-title");
    expect(screen.getByText("Delete organization")).toHaveClass("text-danger-text");
    expect(screen.getByRole("group", { name: "Sign-in" })).toBeInTheDocument();
  });

  it("keeps a button at a narrow row's end and gives a field its own line, and marks the control so a ghost button keeps to the row's edge", () => {
    render(
      <SettingsGroup aria-label="Password">
        <SettingsRow title="Password" description="Changing it signs out your other sessions." control={<Button size="sm">Change password</Button>} />
        <SettingsRow
          title="Chrome on macOS"
          icon={icons.key}
          control={
            <Button size="sm" variant="ghost">
              End session
            </Button>
          }
        />
        <SettingsRow title="Sessions" value="3 active" href="/settings/account/sessions" />
      </SettingsGroup>,
    );
    const rows = [...screen.getByRole("group", { name: "Password" }).children];
    for (const row of rows) expect(row).toHaveClass("@container");
    const change = screen.getByRole("button", { name: "Change password" }).parentElement!;
    expect(change).toHaveAttribute("data-row-control");
    expect(change).toHaveClass("row-field");
    const end = screen.getByRole("button", { name: "End session" });
    expect(end.parentElement).toHaveClass("row-field");
    expect(end).toHaveClass("ghost-end:-mr-12");
    expect(screen.getByText("3 active").parentElement).not.toHaveAttribute("data-row-control");
  });

  it("gives a field a line of its own on a phone, whether one types in it or chooses from a list", () => {
    const css = readFileSync(join(__dirname, "../../styles/kaeso.css"), "utf8");
    const rule = css.slice(css.indexOf("@utility row-field {"), css.indexOf("@utility grid-cols-row-actions"));
    const fields = /&:has\(([\s\S]*?)\) \{\s*flex: 1 0 100%;/.exec(rule)?.[1] ?? "none";
    render(
      <SettingsGroup aria-label="Currency and time zone">
        <SettingsRow title="Currency" control={<Select aria-label="Currency" size="sm" value="USD" options={[{ value: "USD", label: "USD" }]} />} />
        <SettingsRow title="Time zone" control={<Combobox aria-label="Time zone" size="sm" value="UTC" options={[{ value: "UTC", label: "UTC" }]} />} />
        <SettingsRow title="Exchange rates" control={<Button size="sm">Read again</Button>} />
      </SettingsGroup>,
    );
    const slot = (role: string, name: string) => screen.getByRole(role, { name }).closest("[data-row-control]");
    expect(slot("combobox", "Currency")?.querySelector(fields)).not.toBeNull();
    expect(slot("combobox", "Time zone")?.querySelector(fields)).not.toBeNull();
    expect(slot("button", "Read again")?.querySelector(fields)).toBeNull();
  });

  it("keeps a switch at the row's end on a phone, where a field takes a line of its own", () => {
    render(
      <SettingsGroup aria-label="Time">
        <SettingsRow title="Show times in UTC" icon={icons.key} control={<Switch aria-label="Show times in UTC" />} />
      </SettingsGroup>,
    );
    const slot = screen.getByRole("switch", { name: "Show times in UTC" }).closest("[data-row-control]");
    expect(slot).not.toHaveClass("row-field");
  });

  it("knows a switch without its displayName, which production builds leave out", () => {
    const name = Switch.displayName;
    Switch.displayName = undefined;
    try {
      render(
        <SettingsGroup aria-label="Time">
          <SettingsRow title="Show times in UTC" control={<Switch aria-label="Show times in UTC" />} />
        </SettingsGroup>,
      );
      expect(screen.getByRole("switch", { name: "Show times in UTC" }).closest("[data-row-control]")).not.toHaveClass("@max-settings-row:basis-full");
    } finally {
      Switch.displayName = name;
    }
  });

  it("leaves out the heading when a section has none", () => {
    render(
      <Section spacing="settings">
        <p>Rows</p>
      </Section>,
    );
    expect(screen.queryByRole("heading")).toBeNull();
  });
});

describe("Settings rows", () => {
  it("are exactly 60px with a description: no gap between title and description lines", () => {
    render(
      <SettingsGroup aria-label="Account">
        <SettingsRow title="Email" description="owner@example.com" href="/settings/email" />
        <SettingsRow title="Password" description="Changed 3 days ago" href="/settings/password" />
      </SettingsGroup>,
    );
    const title = screen.getByText("Email");
    expect(title.parentElement).not.toHaveClass("gap-2");
    expect(screen.getByRole("link", { name: /Email/ })).toHaveClass("min-h-60", "py-10");
  });

  it("divides rows by a hairline across the whole plate, as checkbox and radio cards in a group are, and hovers in the raised tone", () => {
    render(
      <SettingsGroup aria-label="Account">
        <SettingsRow title="Email" href="/settings/email" />
        <SettingsRow title="Password" href="/settings/password" />
      </SettingsGroup>,
    );
    const second = screen.getByRole("link", { name: /Password/ });
    expect(second).toHaveClass("not-first:hairline-t");
    expect(second.className).not.toMatch(/before:/);
    expect(second).toHaveClass("hover:bg-raised-hover", "active:bg-raised-pressed");
    expect(second).toHaveClass("focus-ring-inset", "first:rounded-t-group", "last:rounded-b-group");
  });

  it("marks the group as framed, so a section's heading above it draws no rule against the group's own edge", () => {
    render(<SettingsGroup aria-label="Account">Name</SettingsGroup>);
    expect(screen.getByRole("group", { name: "Account" })).toHaveAttribute("data-framed");
  });

  it("opens a form across the row under its title", () => {
    render(
      <SettingsRow title="Allowed networks">
        <textarea aria-label="Networks" />
      </SettingsRow>,
    );
    expect(screen.getByRole("textbox", { name: "Networks" }).parentElement).toHaveClass("basis-full");
  });

  it("rings a field as quietly as the buttons beside it, and leaves a switch its own ring", () => {
    render(
      <SettingsGroup aria-label="Project">
        <SettingsRow title="Name" control={<input aria-label="Name" />} />
        <SettingsRow title="Cost in replies" control={<Switch aria-label="Cost in replies" />} />
      </SettingsGroup>,
    );
    expect(screen.getByRole("textbox", { name: "Name" }).closest("[data-row-control]")).toHaveClass("rings-quiet");
    expect(screen.getByRole("switch", { name: "Cost in replies" }).closest("[data-row-control]")).not.toHaveClass("rings-quiet");
  });

  it("breaks a long id or address in a description instead of widening the row", () => {
    render(<SettingsRow title="Identity provider" description="https://login.northwind.example/realms/northwind-labs/protocol/openid-connect" />);
    expect(screen.getByText(/^https:\/\/login/).parentElement).toHaveClass("wrap-anywhere");
  });

  it("describes its control by the row's description, whatever the control is and whoever wraps it", () => {
    const Wrapped = (props: { "aria-label": string }) => <Switch {...props} />;
    render(
      <SettingsGroup aria-label="Logging">
        <SettingsRow title="Keep media" description="Keeps images, audio and files." control={<Wrapped aria-label="Keep media" />} />
        <SettingsRow
          title="Time zone"
          description="Limits start over in it."
          control={<Combobox aria-label="Time zone" size="sm" value="UTC" options={[{ value: "UTC", label: "UTC" }]} />}
        />
        <SettingsRow
          title="Currency"
          description="Spend shows in it."
          control={<Select aria-label="Currency" size="sm" value="USD" options={[{ value: "USD", label: "USD" }]} />}
        />
        <SettingsRow
          title="Name"
          description="Members see it."
          control={
            <Field error="Another project has this name.">
              <Input aria-label="Name" size="sm" />
            </Field>
          }
        />
        <SettingsRow title="Stored responses" control={<Switch aria-label="Stored responses" />} />
      </SettingsGroup>,
    );
    expect(screen.getByRole("switch", { name: "Keep media" })).toHaveAccessibleDescription("Keeps images, audio and files.");
    expect(screen.getByRole("combobox", { name: "Time zone" })).toHaveAccessibleDescription("Limits start over in it.");
    expect(screen.getByRole("combobox", { name: "Currency" })).toHaveAccessibleDescription("Spend shows in it.");
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveAccessibleDescription("Members see it. Another project has this name.");
    expect(screen.getByRole("switch", { name: "Stored responses" })).not.toHaveAttribute("aria-describedby");
  });

  it("leaves the fields of a dialog its control opens to that dialog", async () => {
    render(
      <SettingsRow
        title="Email"
        description="owner@example.com"
        control={
          <Dialog open onOpenChange={() => {}} title="Change email">
            <Input aria-label="New address" />
          </Dialog>
        }
      />,
    );
    expect(await screen.findByRole("textbox", { name: "New address" })).not.toHaveAttribute("aria-describedby");
  });

  it("shows a value one can only read as text at the row's end, without an arrow", () => {
    render(<SettingsRow title="Created" value="19 Jul 2026" />);
    const value = screen.getByText("19 Jul 2026");
    expect(value).toHaveClass("text-fg-secondary");
    expect(value.querySelector("svg")).toBeNull();
  });

  it("draws a log's rows on the page itself, as a list whose rows lead on, those to the outside in a new tab", async () => {
    const onClick = vi.fn();
    render(
      <SettingsGroup plain aria-label="Updates so far">
        <SettingsRow title="3.1.0" value="Today, 03:00" onClick={onClick} />
        <SettingsRow title="3.0.4" value="27 Dec" href="https://example.com/v3.0.4" />
      </SettingsGroup>,
    );
    const list = screen.getByRole("list", { name: "Updates so far" });
    expect(list).not.toHaveAttribute("data-framed");
    expect(within(list).getAllByRole("listitem")).toHaveLength(2);
    await userEvent.click(screen.getByRole("button", { name: /^3\.1\.0/ }));
    expect(onClick).toHaveBeenCalledOnce();
    const out = screen.getByRole("link", { name: /3\.0\.4.*27 Dec.*\(opens in a new tab\)/ });
    expect(out).toHaveAttribute("target", "_blank");
    expect(out).toHaveAttribute("rel", "noopener noreferrer");
  });

  it("opens a page of the console in the same tab", () => {
    render(<SettingsRow title="Members" href="/members" />);
    expect(screen.getByRole("link", { name: "Members" })).not.toHaveAttribute("target");
  });
});

describe("SettingsPanel", () => {
  it("may grow when it shows something else, and never gets lower", () => {
    const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(412);
    const panel = (state: string, text: string) => (
      <SettingsPanel state={state} foot="Checked just now" aria-label="Version">
        {text}
      </SettingsPanel>
    );
    const { rerender } = render(panel("out", "3.1.0 is out"));
    const region = screen.getByRole("region", { name: "Version" });
    expect(region).toHaveTextContent("3.1.0 is outChecked just now");
    rerender(panel("out", "3.2.0 is out"));
    expect(region).not.toHaveStyle({ minHeight: "412px" });
    rerender(panel("running", "Updating"));
    expect(region).toHaveStyle({ minHeight: "412px" });
    height.mockReturnValue(500);
    rerender(panel("running", "Updating, with all its steps"));
    rerender(panel("done", "Updated"));
    expect(region, "it grew once and stays that high").toHaveStyle({ minHeight: "500px" });
    height.mockRestore();
  });

  it("draws no line at the foot without words for it", () => {
    render(
      <SettingsPanel padding="compact" aria-label="Details">
        Kaeso 3.1.0
      </SettingsPanel>,
    );
    expect(screen.getByRole("region", { name: "Details" }).children).toHaveLength(1);
  });
});
