import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Checkbox, CheckboxGroup } from "@logicplanes/taso/checkbox";
import { Dialog } from "@logicplanes/taso/dialog";
import { Popover } from "@logicplanes/taso/popover";
import { Radio, RadioGroup } from "@logicplanes/taso/radio";
import { SettingsGroup } from "../settings/settings.js";
import { Sheet } from "@logicplanes/taso/sheet";

describe("Checkbox cards", () => {
  it("inside a settings group, radio cards and a card checkbox share the group's surface as one box", () => {
    render(
      <SettingsGroup aria-label="What the key can call">
        <RadioGroup variant="cards" aria-label="Access" defaultValue="inference">
          <Radio value="inference" label="Inference" description="Calls the model API." />
          <Radio value="platform" label="Platform" />
        </RadioGroup>
        <Checkbox variant="card" label="Tools" description="Also calls the project's tools." />
      </SettingsGroup>,
    );
    const box = screen.getByRole("group", { name: "What the key can call" });
    expect(box).toHaveClass("rounded-group", "bg-raised", "shadow-xs");
    const radios = screen.getByRole("radiogroup", { name: "Access" });
    expect(radios).toHaveClass("not-first:hairline-t");
    expect(radios).not.toHaveClass("rounded-group", "shadow-xs");
    expect(screen.getByText("Platform").closest("label")).toHaveClass("not-first:hairline-t");
    const tools = screen.getByText("Tools").closest("label");
    expect(tools).toHaveClass("not-first:hairline-t");
    expect(tools).not.toHaveClass("rounded-group", "shadow-xs");
    expect(screen.getByRole("checkbox", { name: "Tools" })).toHaveAccessibleDescription("Also calls the project's tools.");
  });
  it("a cards group inside a settings group shares its surface, too", () => {
    render(
      <SettingsGroup aria-label="Source">
        <CheckboxGroup variant="cards" aria-label="Options">
          <Checkbox value="match" label="Match members by email" />
        </CheckboxGroup>
      </SettingsGroup>,
    );
    const group = screen.getByRole("group", { name: "Options" });
    expect(group).toHaveClass("not-first:hairline-t");
    expect(group).not.toHaveClass("rounded-group", "shadow-xs");
  });

  it("has a plate of its own in a window opened from a settings group", () => {
    const cards = (name: string) => (
      <>
        <CheckboxGroup variant="cards" aria-label={`${name} boxes`}>
          <Checkbox value="a" label="A" />
        </CheckboxGroup>
        <RadioGroup variant="cards" aria-label={`${name} choices`}>
          <Radio value="a" label="A" />
        </RadioGroup>
      </>
    );
    render(
      <SettingsGroup aria-label="Access">
        <Dialog open title="In a dialog">
          {cards("dialog")}
        </Dialog>
        <Sheet open title="In a sheet">
          {cards("sheet")}
        </Sheet>
        <Popover inline>
          <Popover.Content title="In a popover">{cards("popover")}</Popover.Content>
        </Popover>
      </SettingsGroup>,
    );
    for (const layer of ["dialog", "sheet", "popover"]) {
      expect(screen.getByRole("group", { name: `${layer} boxes`, hidden: true }), layer).toHaveClass("rounded-group");
      expect(screen.getByRole("radiogroup", { name: `${layer} choices`, hidden: true }), layer).toHaveClass("rounded-group");
    }
  });
});
