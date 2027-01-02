import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SecretReveal } from "./moments.js";
import { RolePicker } from "./role-picker.js";
import { DatePicker, DateRangePicker } from "@logicplanes/taso/date-picker";
import { FilterChip } from "../filter-chip/filter-chip.js";
import { Field } from "@logicplanes/taso/field";

describe("SecretReveal", () => {
  it("selects the secret on a click and reports a copy", async () => {
    const user = userEvent.setup();
    const onCopied = vi.fn();
    render(<SecretReveal baseUrl="https://kaeso.example.com" secret="sk-kso-live-1a2b" name="production" snippets={false} onCopied={onCopied} />);
    const field = screen.getByRole("textbox", { name: "Key for production" });
    await user.click(field);
    expect(window.getSelection()?.toString()).toBe("sk-kso-live-1a2b");
    await user.click(screen.getByRole("button", { name: "Copy key" }));
    expect(onCopied).toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Copied" })).toBeInTheDocument();
    expect(await navigator.clipboard.readText()).toBe("sk-kso-live-1a2b");
  });

  it("names an unnamed secret plainly", () => {
    render(<SecretReveal baseUrl="https://kaeso.example.com" secret="sk" snippets={false} />);
    expect(screen.getByRole("textbox", { name: "Key" })).toBeInTheDocument();
  });
});

describe("RolePicker as a select", () => {
  it("puts built-in roles before custom ones", async () => {
    const onChange = vi.fn();
    render(
      <RolePicker
        appearance="select"
        label="Role"
        name="role"
        size="sm"
        fullWidth
        roles={[
          { value: "support", label: "Support", custom: true },
          { value: "admin", label: "Admin", description: "Everything except ownership" },
        ]}
        value="admin"
        onValueChange={onChange}
      />,
    );
    await userEvent.click(screen.getByRole("combobox", { name: "Role" }));
    const options = await screen.findAllByRole("option");
    expect(options.map((o) => o.textContent?.slice(0, 7))).toEqual(["Admin", "Support"].map((s) => expect.stringContaining(s)) as unknown as string[]);
    await userEvent.click(options[1]!);
    expect(onChange).toHaveBeenCalledWith("support");
  });
});

describe("date range presets", () => {
  it("end today, or at the end of last month", async () => {
    const onChange = vi.fn();
    render(<DateRangePicker aria-label="Period" onValueChange={onChange} />);
    const now = new Date();
    const endOfLastMonth = new Date(now.getFullYear(), now.getMonth(), 0);
    await userEvent.click(screen.getByRole("button", { description: "Period" }));
    const names = (await screen.findAllByRole("option")).map((option) => option.textContent!);
    expect(names.pop(), "the days one chooses oneself").toBe("Custom");
    expect(names).toEqual(["Last 24 hours", "Last 7 days", "Last 30 days", "This month", "Last month"]);
    for (const name of names) {
      if (!screen.queryByRole("dialog")) await userEvent.click(screen.getByRole("button", { description: "Period" }));
      await userEvent.click(await screen.findByRole("option", { name }));
      const { from, to } = onChange.mock.lastCall![0] as { from: Date; to: Date };
      expect(to.toDateString(), name).toBe((name === "Last month" ? endOfLastMonth : now).toDateString());
      expect(from.getTime(), name).toBeLessThanOrEqual(to.getTime());
    }
    expect(onChange).toHaveBeenCalledTimes(names.length);
  });

  it("sits in a Field, with the Field's label", () => {
    render(
      <>
        <Field label="Period">
          <DateRangePicker />
        </Field>
        <Field label="Day">
          <DatePicker />
        </Field>
      </>,
    );
    expect(screen.getByRole("button", { name: "Period" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Day" })).toBeInTheDocument();
  });
});

describe("FilterChip choices", () => {
  const values = Array.from({ length: 11 }, (_, i) => ({ value: `m${i}`, label: `model-${i}` }));

  it("changes the operator and toggles several values, searching a long list", async () => {
    const onOperator = vi.fn();
    const onSelected = vi.fn();
    render(
      <FilterChip
        property="Model"
        operator="is"
        operators={["is", "is not"]}
        onOperatorChange={onOperator}
        value="model-1"
        values={values}
        selected={["m1"]}
        multiple
        onSelectedChange={onSelected}
        onRemove={vi.fn()}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "is" }));
    await userEvent.click(await screen.findByRole("menuitemradio", { name: "is not" }));
    expect(onOperator).toHaveBeenCalledWith("is not");
    await userEvent.click(screen.getByRole("button", { name: "model-1" }));
    const search = await screen.findByRole("combobox", { name: "Search model values" });
    await userEvent.type(search, "9x");
    await userEvent.type(search, "{Backspace}");
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["model-9"]);
    await userEvent.click(screen.getAllByRole("option")[0]!);
    expect(onSelected).toHaveBeenLastCalledWith(["m1", "m9"]);
  });

  it("chooses one value, and unchecks the chosen one", async () => {
    const onSelected = vi.fn();
    const { rerender } = render(
      <FilterChip property="Status" operator="is" value="2xx" values={values.slice(0, 3)} selected={["m0"]} onSelectedChange={onSelected} />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Status is 2xx" }));
    await userEvent.click(await screen.findByRole("menuitemradio", { name: "model-2" }));
    expect(onSelected).toHaveBeenLastCalledWith(["m2"]);
    rerender(
      <FilterChip property="Status" operator="is" value="2xx" values={values.slice(0, 3)} selected={["m0", "m1"]} multiple onSelectedChange={onSelected} />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Status is 2xx" }));
    await userEvent.click(await screen.findByRole("menuitemcheckbox", { name: "model-0" }));
    expect(onSelected).toHaveBeenLastCalledWith(["m1"]);
  });
});
