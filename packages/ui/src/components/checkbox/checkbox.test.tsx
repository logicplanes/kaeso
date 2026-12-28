import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Field } from "../field/field.js";
import { Checkbox, CheckboxGroup } from "./checkbox.js";

const off = (name: string) => expect(screen.getByRole("checkbox", { name })).toHaveAttribute("aria-disabled", "true");

describe("a lone Checkbox", () => {
  it("leads with its label, which options of a group don't", () => {
    render(
      <>
        <Checkbox label="Attach technical details" />
        <CheckboxGroup aria-label="Inputs">
          <Checkbox value="text" label="Text" />
        </CheckboxGroup>
      </>,
    );
    expect(screen.getByText("Attach technical details")).toHaveClass("font-medium");
    expect(screen.getByText("Text")).not.toHaveClass("font-medium");
  });
  it("without words of its own takes the field's label, which ticks it", async () => {
    const onChange = vi.fn();
    render(
      <Field label="Data processing terms" description="Version 3.">
        <Checkbox onCheckedChange={onChange} />
      </Field>,
    );
    expect(screen.getByRole("checkbox", { name: "Data processing terms" })).toHaveAccessibleDescription("Version 3.");
    await userEvent.click(screen.getByText("Data processing terms"));
    expect(onChange).toHaveBeenLastCalledWith(true);
  });
  it("is off when its field is", () => {
    render(
      <Field disabled>
        <Checkbox label="Label it production" />
      </Field>,
    );
    off("Label it production");
  });
  it("that is off says why under what it is, and the keyboard reaches it", async () => {
    const onChange = vi.fn();
    render(<Checkbox label="Platform API" description="Manages this project." disabled disabledReason="Ask an admin." onCheckedChange={onChange} />);
    off("Platform API");
    const box = screen.getByRole("checkbox", { name: "Platform API" });
    expect(box).toHaveAccessibleDescription("Manages this project. Ask an admin.");
    expect(screen.getByText("Ask an admin.")).toHaveClass("text-fg-secondary");
    await userEvent.tab();
    expect(box).toHaveFocus();
    await userEvent.keyboard(" ");
    await userEvent.click(screen.getByText("Platform API"));
    expect(onChange).not.toHaveBeenCalled();
  });
  it("without words of its own shows the reason when it is reached or pointed at", async () => {
    const onChange = vi.fn();
    render(<Checkbox aria-label="Grace Hopper" disabled disabledReason="An owner keeps every right." onCheckedChange={onChange} />);
    off("Grace Hopper");
    await userEvent.tab();
    const box = screen.getByRole("checkbox", { name: "Grace Hopper" });
    expect(box).toHaveFocus();
    expect(box).toHaveAccessibleDescription("An owner keeps every right.");
    expect(await screen.findByText("An owner keeps every right.")).toBeInTheDocument();
    await userEvent.keyboard(" ");
    expect(onChange).not.toHaveBeenCalled();
  });
  it("shows no reason while it is on", () => {
    render(<Checkbox label="Platform API" disabledReason="Ask an admin." />);
    expect(screen.queryByText("Ask an admin.")).toBeNull();
  });
});

describe("CheckboxGroup in a Field", () => {
  const Receives = ({ error, disabled }: { error?: string; disabled?: boolean }) => (
    <Field label="Receives" description="Whatever people chose for their own emails." error={error} disabled={disabled}>
      <CheckboxGroup defaultValue={["budget"]}>
        <Checkbox value="budget" label="Budget alerts" />
        <Checkbox value="spike" label="Usage spikes" description="Twice the usual." />
      </CheckboxGroup>
    </Field>
  );
  it("takes the field's name and notes, and no box repeats them", () => {
    render(<Receives />);
    expect(screen.getByRole("group", { name: "Receives" })).toHaveAccessibleDescription("Whatever people chose for their own emails.");
    expect(screen.getByRole("checkbox", { name: "Budget alerts" })).not.toHaveAccessibleDescription();
    expect(screen.getByRole("checkbox", { name: "Usage spikes" })).toHaveAccessibleDescription("Twice the usual.");
  });
  it("shows every box as wrong and says the error once, with the group", () => {
    render(<Receives error="Choose at least one." />);
    expect(screen.getByRole("group", { name: "Receives" })).toHaveAccessibleDescription("Whatever people chose for their own emails. Choose at least one.");
    for (const box of screen.getAllByRole("checkbox")) {
      expect(box).toHaveAttribute("aria-invalid", "true");
      expect(box).not.toHaveAccessibleDescription(/Choose at least one/);
    }
  });
  it("is off when the field is", () => {
    render(<Receives disabled />);
    off("Budget alerts");
    expect(screen.getByText("Budget alerts")).toHaveClass("text-fg-tertiary");
  });
});

describe("a CheckboxGroup nobody can change", () => {
  it("off with a reason, says it once under its boxes and stays in reach of the keyboard", async () => {
    const onChange = vi.fn();
    render(
      <CheckboxGroup variant="cards" aria-label="Inputs" defaultValue={["text"]} disabled disabledReason="The provider sets them." onValueChange={onChange}>
        <Checkbox value="text" label="Text" />
        <Checkbox value="image" label="Images" />
      </CheckboxGroup>,
    );
    expect(screen.getByRole("group", { name: "Inputs" })).toHaveAccessibleDescription("The provider sets them.");
    off("Text");
    off("Images");
    await userEvent.tab();
    expect(screen.getByRole("checkbox", { name: "Text" })).toHaveFocus();
    await userEvent.click(screen.getByText("Images"));
    expect(onChange).not.toHaveBeenCalled();
  });
  it("only read, keeps its words in full colour", async () => {
    const onChange = vi.fn();
    render(
      <CheckboxGroup aria-label="Inputs" defaultValue={["text"]} readOnly onValueChange={onChange}>
        <Checkbox value="text" label="Text" />
        <Checkbox value="image" label="Images" />
      </CheckboxGroup>,
    );
    await userEvent.click(screen.getByText("Images"));
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByRole("checkbox", { name: "Images" })).toHaveAttribute("aria-readonly", "true");
    expect(screen.getByRole("checkbox", { name: "Images" })).not.toHaveAttribute("aria-disabled");
    expect(screen.getByText("Images")).toHaveClass("text-fg");
  });
});
