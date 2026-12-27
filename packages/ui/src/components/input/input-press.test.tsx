import { describe, expect, it, vi } from "vitest";
import { createEvent, fireEvent, render, screen } from "@testing-library/react";
import { icons } from "../../icons/vocabulary.js";
import { Input } from "./input.js";

const cursor = (field: HTMLElement) => {
  const { selectionStart, selectionEnd } = field as HTMLInputElement;
  return [selectionStart, selectionEnd];
};

describe("a press on a field", () => {
  it("on its icon, its prefix or its unit goes to the input", () => {
    const { container } = render(<Input aria-label="Budget" leadingIcon={icons.budget} prefix="$" suffix="USD" defaultValue="1200" />);
    const field = screen.getByRole("textbox", { name: "Budget" });
    for (const part of [container.querySelector("svg") as Element, screen.getByText("$"), screen.getByText("USD")]) {
      field.blur();
      fireEvent.mouseDown(part);
      expect(field).toHaveFocus();
    }
  });

  it("puts the cursor at the end it was beside", () => {
    render(<Input aria-label="Address" prefix="https://" suffix="/v1" defaultValue="kaeso.example.com" />);
    const field = screen.getByRole("textbox", { name: "Address" });
    vi.spyOn(field, "getBoundingClientRect").mockReturnValue({ left: 100, right: 300 } as DOMRect);
    fireEvent.mouseDown(screen.getByText("https://"), { clientX: 60 });
    expect(cursor(field)).toEqual([0, 0]);
    fireEvent.mouseDown(screen.getByText("/v1"), { clientX: 320 });
    expect(cursor(field)).toEqual([17, 17]);
  });

  it("works in an email field, which has no cursor to set", () => {
    render(<Input type="email" aria-label="Email" suffix="work" defaultValue="owner@example.com" />);
    fireEvent.mouseDown(screen.getByText("work"), { clientX: 320 });
    expect(screen.getByRole("textbox", { name: "Email" })).toHaveFocus();
  });

  it("leaves the other mouse buttons to the browser", () => {
    render(<Input aria-label="Budget" suffix="USD" />);
    fireEvent.mouseDown(screen.getByText("USD"), { button: 2 });
    expect(screen.getByRole("textbox", { name: "Budget" })).not.toHaveFocus();
  });

  it("on the eye keeps the focus and the cursor in the field", () => {
    render(<Input secret aria-label="Provider key" defaultValue="sk-ant-api03" />);
    const eye = screen.getByRole("button", { name: "Show key" });
    const press = createEvent.mouseDown(eye);
    fireEvent(eye, press);
    expect(press.defaultPrevented).toBe(true);
  });
});

describe("Escape in a search", () => {
  it("that gives up a word in an input method leaves what was typed before", () => {
    render(<Input type="search" aria-label="Search logs" defaultValue="网关" />);
    const search = screen.getByRole("searchbox", { name: "Search logs" });
    fireEvent.keyDown(search, { key: "Escape", isComposing: true });
    fireEvent.keyDown(search, { key: "Escape", keyCode: 229 });
    expect(search).toHaveValue("网关");
    fireEvent.keyDown(search, { key: "Escape", keyCode: 27 });
    expect(search).toHaveValue("");
  });

  it("leaves a read-only search as it is and reaches the dialog around it", () => {
    const onKeyDown = vi.fn();
    render(
      <div onKeyDown={onKeyDown}>
        <Input type="search" aria-label="Search logs" defaultValue="gpt-5" readOnly />
      </div>,
    );
    const search = screen.getByRole("searchbox", { name: "Search logs" });
    fireEvent.keyDown(search, { key: "Escape", keyCode: 27 });
    expect(search).toHaveValue("gpt-5");
    expect(onKeyDown).toHaveBeenCalledOnce();
  });
});
