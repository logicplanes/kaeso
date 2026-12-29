import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createRef, useState } from "react";
import { OTPInput, type OTPInputProps } from "./otp-input.js";
import { Field } from "../field/field.js";

const code = () => screen.getByRole<HTMLInputElement>("textbox");
const places = () => [...document.querySelectorAll<HTMLElement>("span[aria-hidden]")];
const chosen = () => places().flatMap((p, i) => (p.hasAttribute("data-selected") ? [i] : []));
const cursor = () => places().findIndex((p) => p.querySelector(".animate-caret"));
const paste = (text: string) => fireEvent.paste(code(), { clipboardData: { getData: () => text } });

describe("OTPInput", () => {
  afterEach(() => vi.useRealTimers());

  it("keeps digits only, reports each change and calls onComplete when full", async () => {
    const onChange = vi.fn();
    const onComplete = vi.fn();
    render(<OTPInput onValueChange={onChange} onComplete={onComplete} />);
    await userEvent.type(screen.getByRole("textbox", { name: "Verification code" }), "12a3456");
    expect(onChange).toHaveBeenLastCalledWith("123456");
    expect(onComplete).toHaveBeenCalledExactlyOnceWith("123456");
    expect(code()).toHaveValue("123456");
  });

  it("is one field as wide as the sign-in column, with a place for each digit and a dash where one is missing", () => {
    const { container } = render(<OTPInput defaultValue="41" data-force="focus" />);
    expect(container.firstElementChild).toHaveClass("material-field", "rounded-pill", "h-48", "max-w-auth");
    expect(places().map((p) => p.textContent)).toEqual(["4", "1", "", "–", "–", "–"]);
    expect(cursor()).toBe(2);
    expect(places()[2]).toHaveClass("mr-8");
  });

  it("shows the cursor in the next empty place while focused, and dashes alone at rest", async () => {
    render(<OTPInput length={4} defaultValue="12" size="sm" />);
    expect(cursor()).toBe(-1);
    await userEvent.click(code());
    expect(cursor()).toBe(2);
    fireEvent.blur(code());
    expect(cursor()).toBe(-1);
  });

  it("follows a controlled value, and off it takes no cursor", () => {
    const onChange = vi.fn();
    const { container } = render(<OTPInput value="9" invalid disabled data-force="focus" onValueChange={onChange} aria-label="Code" />);
    fireEvent.change(screen.getByRole("textbox", { name: "Code" }), { target: { value: "98" } });
    expect(onChange).toHaveBeenCalledWith("98");
    expect(code()).toHaveValue("9");
    expect(code()).toBeInvalid();
    expect(container.firstElementChild).toHaveAttribute("data-disabled");
    expect(cursor()).toBe(-1);
  });

  it("takes its name and its error from a Field around it or brings its own, and forwards its ref", () => {
    const ref = createRef<HTMLInputElement>();
    const { rerender } = render(
      <Field label="Code" error="That code has expired.">
        <OTPInput ref={ref} />
      </Field>,
    );
    expect(screen.getByRole("textbox", { name: "Code" })).toBe(ref.current);
    expect(code()).toBeInvalid();
    expect(code()).toHaveAccessibleDescription("That code has expired.");
    const fnRef = vi.fn();
    rerender(<OTPInput key="own" ref={fnRef} label="Code from the app" description="It changes every 30 seconds." error="That code didn't work." />);
    expect(fnRef).toHaveBeenCalledWith(screen.getByRole("textbox", { name: "Code from the app" }));
    expect(code()).toBeInvalid();
    expect(code()).toHaveAccessibleDescription("It changes every 30 seconds. That code didn't work.");
  });

  it.each([
    ["418 207", "418207"],
    ["552-019", "552019"],
    ["Your Kaeso 2FA code is 418207. It works for 10 minutes.", "418207"],
    ["2026-12-28 09:15 418207", "418207"],
    ["４１８２０７", "418207"],
  ])("finds the code in %s", (text, found) => {
    const onComplete = vi.fn();
    render(<OTPInput onComplete={onComplete} />);
    paste(text);
    expect(code()).toHaveValue(found);
    expect(onComplete).toHaveBeenCalledExactlyOnceWith(found);
  });

  it("puts half a code where the cursor is, and leaves the code alone when the text has no digit", async () => {
    const onChange = vi.fn();
    render(<OTPInput defaultValue="418" onValueChange={onChange} />);
    await userEvent.click(code());
    paste("20");
    expect(code()).toHaveValue("41820");
    onChange.mockClear();
    paste("hello");
    expect(code()).toHaveValue("41820");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("sends the same code again when it is pasted again, not when one digit too many is typed", async () => {
    const onComplete = vi.fn();
    render(<OTPInput onComplete={onComplete} />);
    await userEvent.type(code(), "4182079");
    expect(code()).toHaveValue("418207");
    expect(onComplete).toHaveBeenCalledTimes(1);
    paste("418207");
    expect(onComplete).toHaveBeenCalledTimes(2);
  });

  it("goes through the digits with the arrows, and typing replaces the one it is on", async () => {
    const user = userEvent.setup();
    render(<OTPInput length={4} />);
    await user.click(code());
    await user.keyboard("4182");
    expect([chosen(), cursor()]).toEqual([[], 3]);
    await user.keyboard("{ArrowLeft}{ArrowLeft}{ArrowLeft}");
    expect(chosen()).toEqual([1]);
    await user.keyboard("{Home}");
    expect(chosen()).toEqual([0]);
    await user.keyboard("9");
    expect(code()).toHaveValue("9182");
    expect(chosen()).toEqual([1]);
    await user.keyboard("1");
    expect(code()).toHaveValue("9182");
    expect(chosen()).toEqual([2]);
    await user.keyboard("x");
    expect(code()).toHaveValue("9182");
    expect(chosen()).toEqual([2]);
    await user.keyboard("{End}");
    expect(chosen()).toEqual([]);
  });

  it("puts a digit back in where one was taken out", async () => {
    const user = userEvent.setup();
    render(<OTPInput defaultValue="418207" />);
    await user.click(code());
    await user.keyboard("{Home}{ArrowRight}{ArrowRight}{Backspace}");
    expect(code()).toHaveValue("41207");
    expect([chosen(), cursor()]).toEqual([[], 2]);
    await user.keyboard("5");
    expect(code()).toHaveValue("415207");
  });

  it("goes to the digit that was pressed, and takes them all on a double press", () => {
    render(<OTPInput length={4} defaultValue="4182" />);
    places().forEach((p, i) => (p.getBoundingClientRect = () => new DOMRect(i * 40, 0, 36, 32)));
    fireEvent.focus(code());
    fireEvent.click(code(), { clientX: 50 });
    expect(chosen()).toEqual([1]);
    expect([code().selectionStart, code().selectionEnd]).toEqual([1, 2]);
    fireEvent.click(code(), { clientX: 50, detail: 2 });
    expect(chosen()).toEqual([0, 1, 2, 3]);
  });

  it("chooses a full code whole when Tab comes to it", async () => {
    render(<OTPInput defaultValue="418207" />);
    await userEvent.tab();
    expect(chosen()).toHaveLength(6);
    await userEvent.keyboard("{ArrowRight}");
    expect(chosen()).toEqual([]);
  });

  function Checked({ clears, ...props }: OTPInputProps & { clears?: boolean }) {
    const [value, setValue] = useState("");
    const [state, setState] = useState<"" | "checking" | "wrong">("");
    return (
      <>
        <OTPInput
          {...props}
          value={value}
          onValueChange={setValue}
          onComplete={() => setState("checking")}
          loading={state === "checking"}
          error={state === "wrong" ? "That code didn't work." : undefined}
        />
        <button type="button" onClick={() => (setState("wrong"), clears && setValue(""))} />
      </>
    );
  }
  const refuse = () => act(() => screen.getByRole("button").click());

  it("keeps the code, its look and the focus while it is checked, and takes nothing meanwhile", async () => {
    render(<Checked />);
    await userEvent.type(code(), "418207");
    expect(code()).toHaveAttribute("aria-busy", "true");
    expect(code()).not.toHaveAttribute("readonly");
    expect(code()).toHaveFocus();
    expect(cursor()).toBe(-1);
    await userEvent.keyboard("9{Backspace}");
    paste("552019");
    expect(code()).toHaveValue("418207");
  });

  it("dims and breathes when the check takes a moment", () => {
    vi.useFakeTimers();
    render(<OTPInput defaultValue="418207" loading />);
    expect(places()[0]).not.toHaveClass("animate-pulse-quiet");
    act(() => void vi.advanceTimersByTime(400));
    expect(places()[0]).toHaveClass("animate-pulse-quiet");
  });

  it("types over a refused code as a whole", async () => {
    render(<Checked />);
    await userEvent.type(code(), "418207");
    refuse();
    expect(chosen()).toHaveLength(6);
    await userEvent.keyboard("55");
    expect(code()).toHaveValue("55");
    expect(cursor()).toBe(2);
  });

  it("begins at the first place when a refused code is taken out", async () => {
    render(<Checked clears />);
    await userEvent.type(code(), "418207");
    refuse();
    expect(cursor()).toBe(0);
    await userEvent.keyboard("5");
    expect(places()[0]).toHaveTextContent("5");
  });

  it("read only it can be chosen and copied, not changed", () => {
    render(<OTPInput defaultValue="418207" readOnly />);
    fireEvent.focus(code());
    fireEvent.click(code());
    expect(chosen()).toHaveLength(6);
    expect(cursor()).toBe(-1);
    paste("552019");
    expect(code()).toHaveValue("418207");
  });
});
