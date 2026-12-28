import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { NumberInput } from "./number-input.js";
import { LocaleProvider } from "../../i18n/index.js";

describe("NumberInput", () => {
  it("steps exactly with the buttons and the arrows, within its limits", async () => {
    const onChange = vi.fn();
    render(<NumberInput aria-label="Budget" defaultValue="9.5" step="0.5" min="0" max="10" unit="USD" onValueChange={onChange} />);
    const input = screen.getByRole("spinbutton", { name: "Budget" });
    await userEvent.click(screen.getByRole("button", { name: "Increase" }));
    expect(onChange).toHaveBeenLastCalledWith("10.0");
    expect(screen.getByRole("button", { name: "Increase" })).toHaveAttribute("aria-disabled", "true");
    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(onChange).toHaveBeenLastCalledWith("10");
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(onChange).toHaveBeenLastCalledWith("9.5");
    fireEvent.keyDown(input, { key: "ArrowUp" });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(screen.getByText("USD")).toBeInTheDocument();
  });

  it("groups thousands when not focused, takes only decimals, and clamps on blur", async () => {
    const onChange = vi.fn();
    const onBlur = vi.fn();
    const onFocus = vi.fn();
    render(<NumberInput aria-label="Tokens" max="100000" onValueChange={onChange} onBlur={onBlur} onFocus={onFocus} />);
    const input = screen.getByRole("spinbutton", { name: "Tokens" });
    await userEvent.type(input, "12a3456");
    expect(onChange).toHaveBeenLastCalledWith("123456");
    expect(onFocus).toHaveBeenCalled();
    fireEvent.blur(input);
    expect(onChange).toHaveBeenLastCalledWith("100000");
    expect(onBlur).toHaveBeenCalled();
    expect(input).toHaveValue("100,000");
  });

  it("takes whole numbers only, with a numeric keypad and no thousands separators", async () => {
    render(<NumberInput aria-label="Days" integer defaultValue="3650" unit="days" />);
    const input = screen.getByRole("spinbutton", { name: "Days" });
    expect(input).toHaveAttribute("inputmode", "numeric");
    expect(input).toHaveValue("3650");
    await userEvent.clear(input);
    await userEvent.type(input, "36.5x0");
    expect(input).toHaveValue("3650");
    fireEvent.blur(input);
    expect(input).toHaveValue("3650");
  });

  it("takes a sign while it is typed, and drops it when nothing follows", async () => {
    const onChange = vi.fn();
    render(<NumberInput aria-label="Offset" min="-5" onValueChange={onChange} />);
    const input = screen.getByRole("spinbutton", { name: "Offset" });
    await userEvent.type(input, "-");
    expect(onChange).toHaveBeenLastCalledWith("-");
    fireEvent.blur(input);
    expect(onChange).toHaveBeenLastCalledWith("");
    fireEvent.change(input, { target: { value: "-9" } });
    fireEvent.blur(input);
    expect(onChange).toHaveBeenLastCalledWith("-5");
  });

  it("writes German separators and reads a German comma", () => {
    const onChange = vi.fn();
    render(
      <LocaleProvider locale="de" messages={{}}>
        <NumberInput aria-label="Budget" value="1234.5" onValueChange={onChange} />
      </LocaleProvider>,
    );
    const input = screen.getByRole("spinbutton", { name: "Budget" });
    expect(input).toHaveValue("1.234,5");
    fireEvent.focus(input);
    expect(input).toHaveValue("1234,5");
    fireEvent.change(input, { target: { value: "1234,75" } });
    expect(onChange).toHaveBeenLastCalledWith("1234.75");
  });

  it("has no stepper when off, read-only or asked to, and read-only the arrows change nothing", () => {
    const onChange = vi.fn();
    const { rerender } = render(<NumberInput aria-label="Rate" readOnly value="3" onValueChange={onChange} />);
    expect(screen.queryByRole("button", { hidden: true })).toBeNull();
    fireEvent.keyDown(screen.getByRole("spinbutton"), { key: "ArrowUp" });
    expect(onChange).not.toHaveBeenCalled();
    rerender(<NumberInput aria-label="Rate" disabled value="3" />);
    expect(screen.queryByRole("button", { hidden: true })).toBeNull();
    rerender(<NumberInput aria-label="Rate" hideStepper value="3" onValueChange={onChange} />);
    expect(screen.queryByRole("button", { hidden: true })).toBeNull();
    fireEvent.keyDown(screen.getByRole("spinbutton"), { key: "ArrowUp" });
    expect(onChange).toHaveBeenLastCalledWith("4");
  });

  it("is a spin button that says its value, unit and limits, with one tab stop", async () => {
    render(<NumberInput aria-label="Monthly budget" defaultValue="12500.5" min="0" max="50000" unit="USD" />);
    const input = screen.getByRole("spinbutton", { name: "Monthly budget" });
    expect(input).toHaveAttribute("aria-valuenow", "12500.5");
    expect(input).toHaveAttribute("aria-valuetext", "12,500.5 USD");
    expect(input).toHaveAttribute("aria-valuemin", "0");
    expect(input).toHaveAttribute("aria-valuemax", "50000");
    expect(screen.getByRole("button", { name: "Increase" })).toHaveAttribute("tabindex", "-1");
    await userEvent.tab();
    expect(input).toHaveFocus();
    await userEvent.tab();
    expect(document.body).toHaveFocus();
  });

  it("puts a number beside its prefix, and at the end without one", () => {
    render(
      <>
        <NumberInput aria-label="Amount" prefix="$" />
        <NumberInput aria-label="Days" unit="days" />
      </>,
    );
    expect(screen.getByRole("spinbutton", { name: "Amount" })).not.toHaveClass("text-end");
    expect(screen.getByRole("spinbutton", { name: "Days" })).toHaveClass("text-end");
  });

  it("keeps what Tab selected, so the next digits replace the number", async () => {
    render(<NumberInput aria-label="Budget" defaultValue="12500.50" />);
    const input = screen.getByRole<HTMLInputElement>("spinbutton");
    expect(input).toHaveValue("12,500.50");
    await userEvent.tab();
    expect(input).toHaveValue("12500.50");
    expect([input.selectionStart, input.selectionEnd]).toEqual([0, 8]);
    await userEvent.keyboard("75");
    expect(input).toHaveValue("75");
  });

  it("takes a comma as the decimal sign too, and shows it as the page's own afterwards", async () => {
    const onChange = vi.fn();
    render(<NumberInput aria-label="Price" onValueChange={onChange} />);
    const input = screen.getByRole("spinbutton");
    await userEvent.type(input, "2,5");
    expect(input).toHaveValue("2,5");
    expect(onChange).toHaveBeenLastCalledWith("2.5");
    await userEvent.tab();
    expect(input).toHaveValue("2.5");
    await userEvent.clear(input);
    await userEvent.type(input, "1,250,000");
    expect(onChange).toHaveBeenLastCalledWith("1250000");
  });

  it("takes an amount as it was copied", async () => {
    const onChange = vi.fn();
    render(<NumberInput aria-label="Price" onValueChange={onChange} />);
    await userEvent.click(screen.getByRole("spinbutton"));
    await userEvent.paste("$1,250.50 ");
    expect(onChange).toHaveBeenLastCalledWith("1250.50");
    expect(screen.getByRole("spinbutton")).toHaveValue("1250.50");
  });

  it("refuses a letter, and a sign where the lowest is zero, without moving the cursor", async () => {
    render(<NumberInput aria-label="Tokens" min="0" defaultValue="1234" />);
    const input = screen.getByRole<HTMLInputElement>("spinbutton");
    await userEvent.type(input, "x-", { initialSelectionStart: 2, initialSelectionEnd: 2 });
    expect(input).toHaveValue("1234");
    expect(input.selectionStart).toBe(2);
  });

  it("tidies a half-typed number when it is left", async () => {
    const onChange = vi.fn();
    render(<NumberInput aria-label="Price" onValueChange={onChange} />);
    await userEvent.type(screen.getByRole("spinbutton"), "007.");
    expect(onChange).toHaveBeenLastCalledWith("007.");
    await userEvent.tab();
    expect(onChange).toHaveBeenLastCalledWith("7");
  });

  it("takes ten steps with Shift or the page keys, and leaves other shortcuts alone", () => {
    render(<NumberInput aria-label="Days" defaultValue="5" step="0.5" min="0" />);
    const input = screen.getByRole("spinbutton");
    fireEvent.keyDown(input, { key: "ArrowUp", shiftKey: true });
    expect(input).toHaveValue("10.0");
    fireEvent.keyDown(input, { key: "PageDown" });
    expect(input).toHaveValue("5.0");
    fireEvent.keyDown(input, { key: "PageDown" });
    fireEvent.keyDown(input, { key: "PageDown" });
    expect(input).toHaveValue("0");
    expect(fireEvent.keyDown(input, { key: "ArrowUp", metaKey: true })).toBe(true);
    expect(input).toHaveValue("0");
  });

  describe("a stepper that is pressed", () => {
    afterEach(() => vi.useRealTimers());

    const press = (el: HTMLElement, pointerType: string) => fireEvent.pointerDown(el, { button: 0, pointerType });

    it("steps at once under a mouse, goes on while held, stops at the limit, and leaves the cursor in the field", () => {
      vi.useFakeTimers();
      const onChange = vi.fn();
      render(<NumberInput aria-label="Days" defaultValue="26" max="30" onValueChange={onChange} />);
      const more = screen.getByRole("button", { name: "Increase" });
      press(more, "mouse");
      expect(screen.getByRole("spinbutton")).toHaveFocus();
      expect(onChange.mock.calls).toEqual([["27"]]);
      act(() => vi.advanceTimersByTime(399));
      expect(onChange).toHaveBeenCalledTimes(1);
      for (let i = 0; i < 10; i++) act(() => vi.advanceTimersByTime(60));
      expect(onChange.mock.calls.flat()).toEqual(["27", "28", "29", "30"]);
      expect(vi.getTimerCount()).toBe(0);
    });

    it("steps with a finger's tap once, not where a scroll begins, and brings up no keyboard", () => {
      vi.useFakeTimers();
      render(<NumberInput aria-label="Days" defaultValue="26" />);
      const input = screen.getByRole("spinbutton");
      const more = screen.getByRole("button", { name: "Increase" });
      press(more, "touch");
      fireEvent.pointerCancel(more);
      act(() => vi.advanceTimersByTime(2000));
      expect(input).toHaveValue("26");
      press(more, "touch");
      fireEvent.pointerUp(more);
      expect(fireEvent.mouseDown(more)).toBe(false);
      fireEvent.click(more, { detail: 1 });
      expect(input).toHaveValue("27");
      expect(input).not.toHaveFocus();
      press(more, "touch");
      act(() => vi.advanceTimersByTime(400));
      act(() => vi.advanceTimersByTime(60));
      fireEvent.pointerUp(more);
      fireEvent.click(more, { detail: 1 });
      expect(input).toHaveValue("29");
    });

    it("steps for a click without a press, and not for another button of the mouse", () => {
      render(<NumberInput aria-label="Days" defaultValue="26" />);
      const less = screen.getByRole("button", { name: "Decrease" });
      fireEvent.pointerDown(less, { button: 2, pointerType: "mouse" });
      expect(screen.getByRole("spinbutton")).toHaveValue("26");
      fireEvent.click(less, { detail: 0 });
      expect(screen.getByRole("spinbutton")).toHaveValue("25");
    });
  });

  describe("what is pasted from another language's page", () => {
    const paste = async (text: string, props: object, locale: "en" | "de") => {
      const user = userEvent.setup();
      const onChange = vi.fn();
      const view = render(
        <LocaleProvider locale={locale}>
          <NumberInput aria-label="Amount" onValueChange={onChange} {...props} />
        </LocaleProvider>,
      );
      const input = screen.getByRole("spinbutton");
      await user.click(input);
      await user.paste(text);
      await user.tab();
      const read = { value: onChange.mock.lastCall?.[0] as string | undefined, shown: (input as HTMLInputElement).value };
      view.unmount();
      return read;
    };

    it("stays the same price in every language", async () => {
      const price = { loneMark: "decimal", step: "0.01", hideStepper: true };
      expect(await paste("1.125", price, "de")).toEqual({ value: "1.125", shown: "1,125" });
      expect(await paste("1,125", price, "en")).toEqual({ value: "1.125", shown: "1.125" });
      expect(await paste("3.125", price, "de")).toMatchObject({ value: "3.125" });
    });

    it("shows a budget with its decimals where its one mark was taken for thousands", async () => {
      const budget = { step: "0.01", hideStepper: true };
      expect(await paste("1.125", budget, "de")).toEqual({ value: "1125", shown: "1.125,00" });
      expect(await paste("1,125", budget, "en")).toEqual({ value: "1125", shown: "1,125.00" });
      expect(await paste("1.250,50", budget, "de")).toEqual({ value: "1250.50", shown: "1.250,50" });
      expect(await paste("1125", budget, "de")).toEqual({ value: "1125", shown: "1.125" });
    });

    it("is whole where only whole numbers go, and counts digits, not marks, against its length", async () => {
      const tokens = { integer: true, maxLength: 5, hideStepper: true };
      expect(await paste("32,000", tokens, "de")).toEqual({ value: "32000", shown: "32.000" });
      expect(await paste("32.000", tokens, "en")).toEqual({ value: "32000", shown: "32,000" });
      expect(await paste("1,000,000", tokens, "en"), "refused, never cut to another number").toEqual({ value: undefined, shown: "" });
    });
  });
});
