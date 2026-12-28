import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { TimeInput } from "./time-input.js";
import { Field } from "../field/field.js";

describe("TimeInput", () => {
  it("steps hours and minutes with the arrows, carrying minutes into hours and wrapping the day", async () => {
    const onChange = vi.fn();
    render(<TimeInput defaultValue="23:59" onValueChange={onChange} utc />);
    await userEvent.type(screen.getByRole("textbox", { name: "Hours" }), "{ArrowUp}");
    expect(onChange).toHaveBeenLastCalledWith("00:59");
    await userEvent.type(screen.getByRole("textbox", { name: "Minutes" }), "{ArrowUp}");
    expect(onChange).toHaveBeenLastCalledWith("01:00");
    await userEvent.type(screen.getByRole("textbox", { name: "Minutes" }), "{ArrowDown}{ArrowLeft}");
    expect(onChange).toHaveBeenLastCalledWith("00:59");
    await userEvent.type(screen.getByRole("textbox", { name: "Hours" }), "{ArrowDown}");
    expect(onChange).toHaveBeenLastCalledWith("23:59");
    await userEvent.type(screen.getByRole("textbox", { name: "Minutes" }), "{ArrowUp}");
    expect(onChange).toHaveBeenLastCalledWith("00:00");
    expect(screen.getByText("UTC")).toBeInTheDocument();
  });

  it("moves to minutes after two hour digits, clamps them, and reports only whole times that changed", async () => {
    const onChange = vi.fn();
    render(<TimeInput aria-label="Start" onValueChange={onChange} />);
    const hours = screen.getByRole("textbox", { name: "Hours" });
    const minutes = screen.getByRole("textbox", { name: "Minutes" });
    expect(screen.getByRole("group", { name: "Start" })).toBeInTheDocument();
    fireEvent.change(hours, { target: { value: "2" } });
    expect(hours).toHaveValue("2");
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.blur(hours);
    expect(onChange).toHaveBeenLastCalledWith("02:00");
    expect(hours).toHaveValue("02");
    fireEvent.change(hours, { target: { value: "1" } });
    fireEvent.change(hours, { target: { value: "12" } });
    expect(onChange).toHaveBeenLastCalledWith("12:00");
    expect(hours).toHaveValue("12");
    hours.focus();
    fireEvent.change(hours, { target: { value: "29" } });
    expect(onChange).toHaveBeenLastCalledWith("23:00");
    expect(minutes).toHaveFocus();
    fireEvent.change(minutes, { target: { value: "5" } });
    expect(onChange).toHaveBeenCalledTimes(3);
    fireEvent.blur(minutes);
    expect(onChange).toHaveBeenLastCalledWith("23:05");
    fireEvent.focus(minutes);
    fireEvent.blur(minutes);
    expect(onChange).toHaveBeenCalledTimes(4);
    fireEvent.change(minutes, { target: { value: "75" } });
    expect(onChange).toHaveBeenLastCalledWith("23:59");
  });

  it.each([
    ["0745", "07:45"],
    ["745", "07:45"],
    ["7:45", "07:45"],
    ["9.05", "09:05"],
    ["2:30", "02:30"],
    ["2359", "23:59"],
    ["126", "12:06"],
  ])("takes %s as it is written", async (typed, time) => {
    const onChange = vi.fn();
    render(<TimeInput defaultValue="11:11" onValueChange={onChange} />);
    await userEvent.click(screen.getByRole("textbox", { name: "Hours" }));
    await userEvent.keyboard(typed);
    await userEvent.tab();
    expect(onChange).toHaveBeenLastCalledWith(time);
  });

  it("takes a pasted time whole, and goes between hours and minutes with the arrows and Backspace", async () => {
    const onChange = vi.fn();
    render(<TimeInput defaultValue="09:00" onValueChange={onChange} />);
    const [hours, minutes] = [screen.getByRole("textbox", { name: "Hours" }), screen.getByRole("textbox", { name: "Minutes" })];
    await userEvent.click(hours);
    await userEvent.paste("18:15");
    expect(onChange).toHaveBeenLastCalledWith("18:15");
    await userEvent.keyboard("{ArrowRight}");
    expect(minutes).toHaveFocus();
    await userEvent.keyboard("{ArrowLeft}");
    expect(hours).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}{Backspace}{Backspace}");
    expect(hours).toHaveFocus();
    expect(minutes).toHaveValue("15");
    expect(onChange).toHaveBeenCalledOnce();
  });

  it("changes nothing when it is read only", async () => {
    const onChange = vi.fn();
    render(<TimeInput defaultValue="09:00" readOnly onValueChange={onChange} />);
    await userEvent.click(screen.getByRole("textbox", { name: "Hours" }));
    await userEvent.keyboard("{ArrowUp}1");
    await userEvent.paste("18:15");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("is named by its visible label", () => {
    render(
      <>
        <TimeInput label="Daily report" />
        <Field label="Reset at">
          <TimeInput />
        </Field>
      </>,
    );
    expect(screen.getByRole("group", { name: "Daily report" })).toContainElement(screen.getAllByRole("textbox", { name: "Hours" })[0]!);
    expect(screen.getByRole("group", { name: "Reset at" })).toContainElement(screen.getAllByRole("textbox", { name: "Hours" })[1]!);
  });

  it("sits in a Field with its label and error, and turns off when disabled", () => {
    render(<TimeInput label="Daily report" error="Pick a time in the future." disabled data-force="focus" />);
    expect(screen.getByRole("textbox", { name: /Daily report|Hours/ })).toBeDisabled();
    expect(screen.getByText("Pick a time in the future.")).toBeInTheDocument();
    render(
      <Field label="Reset at">
        <TimeInput value="06:30" />
      </Field>,
    );
    expect(screen.getAllByRole("textbox", { name: /Reset at|Hours/ })[0]).toBeInTheDocument();
  });

  it("takes an hour of one digit with Enter instead of leaving the form the old one", async () => {
    const onChange = vi.fn();
    const onForm = vi.fn();
    render(
      <div onKeyDown={(e) => e.key === "Enter" && onForm()} role="presentation">
        <TimeInput defaultValue="09:30" onValueChange={onChange} />
      </div>,
    );
    const hours = screen.getByRole("textbox", { name: "Hours" });
    await userEvent.type(hours, "1{Enter}", { initialSelectionStart: 0, initialSelectionEnd: 2 });
    expect(onChange).toHaveBeenLastCalledWith("01:30");
    expect(onForm).not.toHaveBeenCalled();
    await userEvent.type(hours, "{Backspace}{Backspace}{Enter}");
    expect(hours).toHaveValue("01");
    expect(onForm).not.toHaveBeenCalled();
    await userEvent.type(hours, "{Enter}");
    expect(onForm).toHaveBeenCalledOnce();
  });
});
