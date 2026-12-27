import { createRef } from "react";
import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Field } from "../field/field.js";
import { Radio, RadioGroup } from "./radio.js";

describe("Radio", () => {
  it("chooses one option in a group, with labels and descriptions", async () => {
    const onChange = vi.fn();
    render(
      <RadioGroup aria-label="Region" defaultValue="eu" onValueChange={onChange} orientation="horizontal" name="region">
        <Radio value="eu" label="Europe" description="Frankfurt" />
        <Radio value="us" label="United States" />
        <Radio value="ap" label="Asia Pacific" disabled />
      </RadioGroup>,
    );
    await userEvent.click(screen.getByRole("radio", { name: "United States" }));
    expect(onChange).toHaveBeenCalledWith("us");
    expect(screen.getByRole("radio", { name: "Asia Pacific" })).toHaveAttribute("aria-disabled", "true");
  });

  it("lays out cards with the circle at the end, and a bare circle without a label", async () => {
    const onChange = vi.fn();
    render(
      <>
        <RadioGroup variant="cards" aria-label="Plan" value="team" onValueChange={onChange}>
          <Radio value="team" label="Team" description="Up to 20 people" />
          <Radio value="org" label="Organization" disabled />
        </RadioGroup>
        <RadioGroup aria-label="Bare" disabled>
          <Radio value="x" aria-label="Only option" id="only" data-force="focus" />
        </RadioGroup>
      </>,
    );
    expect(screen.getByRole("radio", { name: /Team/ })).toHaveAttribute("aria-checked", "true");
    await userEvent.click(screen.getByText("Up to 20 people"));
    expect(document.getElementById("only")).not.toBeNull();
    expect(screen.getByRole("radio", { name: "Only option" })).toHaveAttribute("data-force", "focus");
  });

  it("names a radio by its label alone and describes it with its description", () => {
    render(
      <>
        <RadioGroup aria-label="Region" defaultValue="eu">
          <Radio value="eu" label="Europe" description="Frankfurt" />
          <Radio value="us" label="United States" description="Virginia" aria-describedby="region-note" />
        </RadioGroup>
        <p id="region-note">Data stays in the region.</p>
        <RadioGroup variant="cards" aria-label="Plan" value="team">
          <Radio value="team" label="Team" description="Up to 20 people" />
        </RadioGroup>
      </>,
    );
    const europe = screen.getByRole("radio", { name: "Europe" });
    expect(europe).toHaveAccessibleDescription("Frankfurt");
    expect(screen.getByRole("radio", { name: "United States" })).toHaveAccessibleDescription("Data stays in the region. Virginia");
    expect(screen.getByRole("radio", { name: "Team" })).toHaveAccessibleDescription("Up to 20 people");
  });
});

describe("RadioGroup with cards: its ref", () => {
  it("reaches the radio group", () => {
    const ref = createRef<HTMLDivElement>();
    render(
      <RadioGroup variant="cards" ref={ref} aria-label="Plan" value="team">
        <Radio value="team" label="Team" />
        <Radio value="business" label="Business" />
      </RadioGroup>,
    );
    expect(ref.current).toBe(screen.getByRole("radiogroup", { name: "Plan" }));
  });
});

describe("RadioGroup in a Field", () => {
  const Members = ({ error, disabled, onChange }: { error?: string; disabled?: boolean; onChange?: (value: string) => void }) => (
    <Field label="Who sets its members" description="It can't be changed later." error={error} disabled={disabled} required>
      <RadioGroup defaultValue="sso" onValueChange={onChange}>
        <Radio value="manual" label="You, by hand" />
        <Radio value="sso" label="Sign-ins" description="From the group claim." />
      </RadioGroup>
    </Field>
  );
  it("takes the field's name, its notes and whether it is needed", () => {
    render(<Members />);
    const group = screen.getByRole("radiogroup", { name: "Who sets its members" });
    expect(group).toHaveAccessibleDescription("It can't be changed later.");
    expect(group).toHaveAttribute("aria-required", "true");
    expect(group).not.toHaveAttribute("aria-invalid");
    expect(screen.getByRole("radio", { name: "Sign-ins" })).toHaveAccessibleDescription("From the group claim.");
  });
  it("is wrong as a whole, and the error is read once, with the group", () => {
    render(<Members error="Choose sign-ins first." />);
    const group = screen.getByRole("radiogroup", { name: "Who sets its members" });
    expect(group).toHaveAttribute("aria-invalid", "true");
    expect(group).toHaveAccessibleDescription("It can't be changed later. Choose sign-ins first.");
    expect(screen.getByRole("radio", { name: "Sign-ins" })).toHaveAccessibleDescription("From the group claim.");
  });
  it("leads a press on the field's label to the chosen option, also after another was chosen", async () => {
    const onChange = vi.fn();
    render(<Members onChange={onChange} />);
    await userEvent.click(screen.getByText("Who sets its members"));
    expect(screen.getByRole("radio", { name: "Sign-ins" })).toHaveFocus();
    await userEvent.click(screen.getByText("You, by hand"));
    await userEvent.click(document.body);
    await userEvent.click(screen.getByText("Who sets its members"));
    expect(screen.getByRole("radio", { name: "You, by hand" })).toHaveFocus();
    expect(onChange.mock.calls).toEqual([["manual"]]);
  });
  it("is off when the field is", async () => {
    const onChange = vi.fn();
    render(<Members disabled onChange={onChange} />);
    await userEvent.click(screen.getByText("You, by hand"));
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByRole("radio", { name: "You, by hand" })).toHaveAttribute("aria-disabled", "true");
  });
});

describe("a Radio that can't be chosen", () => {
  it("says why in full colour, and the arrow keys pass over it", async () => {
    const onChange = vi.fn();
    render(
      <RadioGroup aria-label="Format" defaultValue="csv" onValueChange={onChange}>
        <Radio value="csv" label="CSV" />
        <Radio value="content" label="With content" description="Adds the bodies." disabled disabledReason="Ask an admin for the right." />
        <Radio value="jsonl" label="JSON Lines" />
      </RadioGroup>,
    );
    const content = screen.getByRole("radio", { name: "With content" });
    expect(content).toHaveAccessibleDescription("Adds the bodies. Ask an admin for the right.");
    expect(content).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText("Ask an admin for the right.")).toHaveClass("text-fg-secondary");
    await userEvent.click(screen.getByText("With content"));
    expect(onChange).not.toHaveBeenCalled();
    await userEvent.tab();
    expect(screen.getByRole("radio", { name: "CSV" })).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    await waitFor(() => expect(screen.getByRole("radio", { name: "JSON Lines" })).toHaveFocus());
    expect(onChange.mock.calls).toEqual([["jsonl"]]);
  });
  it("shows no reason for one that is on", () => {
    render(
      <RadioGroup aria-label="Format">
        <Radio value="csv" label="CSV" disabledReason="Not yet." />
      </RadioGroup>,
    );
    expect(screen.queryByText("Not yet.")).toBeNull();
  });
  it("in a group that is off with a reason, reads that reason with the group", async () => {
    const onChange = vi.fn();
    render(
      <RadioGroup variant="cards" aria-label="Sign-in" defaultValue="none" disabled disabledReason="The server is added." onValueChange={onChange}>
        <Radio value="none" label="No sign-in" />
        <Radio value="header" label="Header" />
      </RadioGroup>,
    );
    const group = screen.getByRole("radiogroup", { name: "Sign-in" });
    expect(group).toHaveAttribute("aria-disabled", "true");
    expect(group).toHaveAccessibleDescription("The server is added.");
    await userEvent.tab();
    expect(screen.getByRole("radio", { name: "No sign-in" })).toHaveFocus();
    await userEvent.click(screen.getByText("Header"));
    expect(onChange).not.toHaveBeenCalled();
    for (const radio of screen.getAllByRole("radio")) expect(radio).toHaveAttribute("aria-disabled", "true");
  });
});

describe("RadioGroup that is only read", () => {
  it("keeps its words in full colour and changes nothing", async () => {
    const onChange = vi.fn();
    render(
      <RadioGroup variant="cards" aria-label="When it fails" defaultValue="block" readOnly onValueChange={onChange}>
        <Radio value="block" label="Refuse the request" />
        <Radio value="allow" label="Let it through" />
      </RadioGroup>,
    );
    expect(screen.getByRole("radiogroup", { name: "When it fails" })).toHaveAttribute("aria-readonly", "true");
    await userEvent.click(screen.getByText("Let it through"));
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByRole("radio", { name: "Let it through" })).not.toHaveAttribute("aria-disabled");
    expect(screen.getByText("Let it through")).toHaveClass("text-fg");
    expect(screen.getByText("Let it through").closest("label")).not.toHaveClass("cursor-pointer", "hover:bg-raised-hover");
  });
});
