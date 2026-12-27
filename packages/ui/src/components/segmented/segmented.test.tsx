import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Segmented } from "./segmented.js";
import { Field } from "../field/field.js";
import { TooltipProvider } from "../tooltip/tooltip-provider.js";
import { RaisedContent } from "../../utils/inset.js";
import { icons } from "../../icons/vocabulary.js";

const WINDOWS = [
  { value: "calendar", label: "Calendar" },
  { value: "rolling", label: "Rolling" },
];

describe("Segmented in a Field", () => {
  it("takes the field's label as its name and its description, while each segment keeps its own word", () => {
    render(
      <Field label="Window" description="A calendar period starts afresh.">
        <Segmented options={WINDOWS} />
      </Field>,
    );
    const group = screen.getByRole("radiogroup", { name: "Window" });
    expect(group).toHaveAccessibleDescription("A calendar period starts afresh.");
    expect(screen.getByRole("radio", { name: "Calendar" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "Rolling" })).not.toBeChecked();
  });

  it("puts the focus on the chosen segment when the label is pressed, and changes nothing", async () => {
    const onChange = vi.fn();
    render(
      <Field label="Window">
        <Segmented defaultValue="rolling" onValueChange={onChange} options={WINDOWS} />
      </Field>,
    );
    await userEvent.click(screen.getByText("Window"));
    expect(screen.getByRole("radio", { name: "Rolling" })).toHaveFocus();
    expect(onChange).not.toHaveBeenCalled();
  });

  it("keeps an icon's own name when it is the chosen one", () => {
    render(
      <Field label="View">
        <Segmented options={[{ value: "list", icon: icons.list, "aria-label": "List" }]} />
      </Field>,
    );
    expect(screen.getByRole("radio", { name: "List" })).toBeChecked();
  });

  it("is wrong and off with its field", () => {
    render(
      <>
        <Field label="Score" error="Say whether the answer helped.">
          <Segmented value="" options={WINDOWS} />
        </Field>
        <Field label="Off" disabled>
          <Segmented options={WINDOWS} />
        </Field>
      </>,
    );
    const wrong = screen.getByRole("radiogroup", { name: "Score" });
    expect(wrong).toBeInvalid();
    expect(wrong).toHaveAccessibleDescription("Say whether the answer helped.");
    expect(screen.getByRole("radiogroup", { name: "Off" })).toHaveAttribute("aria-disabled", "true");
  });
});

describe("Segmented that can't be changed", () => {
  it("shows its choice read only: in reach of the keyboard, and a press or a key changes nothing", async () => {
    const onChange = vi.fn();
    render(<Segmented aria-label="Window" readOnly onValueChange={onChange} options={WINDOWS} />);
    expect(screen.getByRole("radiogroup", { name: "Window" })).toHaveAttribute("aria-readonly", "true");
    await userEvent.click(screen.getByRole("radio", { name: "Rolling" }));
    await userEvent.tab({ shift: true });
    await userEvent.tab();
    expect(screen.getAllByRole("radio")).toContain(document.activeElement);
    await userEvent.keyboard("{ArrowRight} ");
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByRole("radio", { name: "Calendar" })).toBeChecked();
  });

  it("says why it is off, to the keyboard too", async () => {
    const onChange = vi.fn();
    render(
      <TooltipProvider>
        <Segmented aria-label="Window" disabled disabledReason="Only an admin can change this." onValueChange={onChange} options={WINDOWS} />
      </TooltipProvider>,
    );
    const group = screen.getByRole("radiogroup", { name: "Window" });
    expect(group).toHaveAttribute("aria-disabled", "true");
    await waitFor(() => expect(group).toHaveAttribute("aria-description", "Only an admin can change this."));
    await userEvent.tab();
    expect(screen.getByRole("radio", { name: "Calendar" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(onChange).not.toHaveBeenCalled();
  });
});

it("answers a press with a fill other than its track's, on the page and on a raised surface", () => {
  render(
    <>
      <Segmented aria-label="On the page" options={WINDOWS} />
      <RaisedContent>
        <Segmented aria-label="In a dialog" options={WINDOWS} />
      </RaisedContent>
    </>,
  );
  const [page, dialog] = screen.getAllByRole("radio", { name: "Rolling" });
  expect(screen.getByRole("radiogroup", { name: "On the page" })).toHaveClass("bg-fill-1");
  expect(page).toHaveClass("active:bg-fill-2");
  expect(screen.getByRole("radiogroup", { name: "In a dialog" })).toHaveClass("bg-fill-2");
  expect(dialog).toHaveClass("active:bg-fill-3");
});

it("is as wide as its choices, also in a column that stretches what stands in it, unless it fills the width", () => {
  render(
    <div className="flex flex-col">
      <Segmented aria-label="Own width" options={WINDOWS} />
      <Segmented aria-label="Full width" fullWidth options={WINDOWS} />
    </div>,
  );
  expect(screen.getByRole("radiogroup", { name: "Own width" })).toHaveClass("w-fit");
  expect(screen.getByRole("radiogroup", { name: "Full width" })).toHaveClass("w-full");
});
