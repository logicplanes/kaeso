import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Field } from "../field/field.js";
import { SettingsGroup, SettingsRow } from "../settings/settings.js";
import { Select } from "./select.js";

const options = [
  { value: "now", label: "Now" },
  { value: "daily", label: "Daily" },
  { value: "off", label: "Off" },
];
const field = () => screen.getByRole("combobox", { name: "Alerts" });
const list = () => screen.queryByRole("listbox");

describe("a select that can't be changed right now", () => {
  it("keeps the focus while its choice is saved, doesn't open, and works again afterwards", async () => {
    const onOpenChange = vi.fn();
    const onValueChange = vi.fn();
    const select = (loading: boolean) => (
      <Select aria-label="Alerts" options={options} value="now" loading={loading} onOpenChange={onOpenChange} onValueChange={onValueChange} />
    );
    const { rerender } = render(select(false));
    field().focus();
    rerender(select(true));
    expect(field()).toHaveFocus();
    expect(field()).toHaveAttribute("aria-busy", "true");
    expect(field()).not.toHaveAttribute("disabled");
    await userEvent.keyboard("{Enter}{ArrowDown}off");
    await userEvent.click(field());
    expect(list()).toBeNull();
    expect(onOpenChange).not.toHaveBeenCalled();
    expect(onValueChange).not.toHaveBeenCalled();
    await waitFor(() => expect(field().querySelector(".k-spinner")).not.toBeNull());
    rerender(select(false));
    expect(field()).not.toHaveAttribute("aria-busy");
    expect(field()).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(await screen.findByRole("listbox")).toBeInTheDocument();
  });

  it("shows a read-only value as a field that is read: focusable, without an arrow, and closed", async () => {
    render(<Select label="Alerts" options={options} value="daily" readOnly />);
    expect(field()).toHaveTextContent("Daily");
    expect(field()).toHaveAttribute("aria-readonly", "true");
    expect(field()).toHaveClass("material-field", "select-all");
    expect(field().querySelector("svg")).toBeNull();
    await userEvent.tab();
    expect(field()).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    await userEvent.click(field());
    expect(list()).toBeNull();
  });

  it("says why it is off: under its label, or as a tooltip where it has none", async () => {
    const why = "Needs the right to manage limits.";
    const { rerender } = render(<Select label="Alerts" options={options} value="daily" disabled disabledReason={why} />);
    expect(screen.getByText(why)).toBeVisible();
    expect(field()).toHaveAccessibleDescription(why);
    rerender(<Select label="Alerts" description="Sent by email." options={options} value="daily" disabled disabledReason={why} />);
    expect(screen.getByRole("combobox", { name: "Alerts" })).toHaveAccessibleDescription(`Sent by email. ${why}`);
    rerender(<Select aria-label="Alerts" options={options} value="daily" disabled disabledReason={why} />);
    expect(field()).toHaveAttribute("aria-disabled", "true");
    await userEvent.tab();
    expect(field()).toHaveFocus();
    expect(field()).toHaveAccessibleDescription(why);
    await userEvent.click(field());
    expect(list()).toBeNull();
  });

  it("is disabled as ever without a reason, also when it is read only", () => {
    render(<Select aria-label="Alerts" options={options} value="daily" disabled readOnly />);
    expect(field()).toBeDisabled();
    expect(field()).not.toHaveClass("material-field");
  });
});

it("names everything that “+2” stands for", async () => {
  render(<Select multiple aria-label="Alerts" options={options} defaultValue={["now", "daily"]} />);
  expect(field()).toHaveTextContent("Now +1");
  await waitFor(() => expect(field()).toHaveAccessibleDescription("Now, Daily"));
  await userEvent.click(field());
  await userEvent.click(await screen.findByRole("option", { name: "Off" }));
  expect(field()).toHaveTextContent("Now +2");
  await waitFor(() => expect(field()).toHaveAttribute("aria-description", "Now, Daily, Off"));
});

it("marks a quiet select wrong when the field around it is", () => {
  render(
    <Field label="Alerts" error="Choose one.">
      <Select appearance="ghost" options={options} />
    </Field>,
  );
  expect(field()).toHaveClass("ring-invalid");
});

it("opens towards the page's middle at the end of a row, and under its start elsewhere", async () => {
  const side = async (name: string) => {
    await userEvent.click(screen.getByRole("combobox", { name }));
    const align = (await screen.findByRole("listbox")).closest("[data-align]")?.getAttribute("data-align");
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(list()).toBeNull());
    return align;
  };
  render(
    <>
      <SettingsGroup>
        <SettingsRow title="Currency" control={<Select size="sm" aria-label="In a row" options={options} />} />
      </SettingsGroup>
      <Select aria-label="Elsewhere" options={options} />
    </>,
  );
  expect(await side("In a row")).toBe("end");
  expect(await side("Elsewhere")).toBe("start");
});
