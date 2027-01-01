import { createEvent, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { OpensWhenReady } from "./sidebar-menus-load";

/** A button that opens and closes with each click, as a menu's does. */
function menu() {
  const toggle = vi.fn();
  const shown = (ready: boolean) => (
    <OpensWhenReady ready={ready}>
      <button type="button" onClick={toggle}>
        Ada
      </button>
    </OpensWhenReady>
  );
  const { rerender } = render(shown(false));
  return { button: screen.getByRole("button", { name: "Ada" }), toggle, codeComes: () => rerender(shown(true)) };
}

const down = (button: HTMLElement) => {
  fireEvent.pointerDown(button);
  fireEvent.mouseDown(button);
};

describe("OpensWhenReady", () => {
  it("opens a menu that was pressed before its code was there, once the code comes", () => {
    const { button, toggle, codeComes } = menu();
    down(button);
    fireEvent.click(button);
    expect(toggle).not.toHaveBeenCalled();
    codeComes();
    expect(toggle).toHaveBeenCalledTimes(1);
  });

  it("opens it only at the end of a press that is still going on when the code comes, and once", () => {
    const { button, toggle, codeComes } = menu();
    down(button);
    codeComes();
    expect(toggle).not.toHaveBeenCalled();
    fireEvent.click(button);
    expect(toggle).toHaveBeenCalledTimes(1);
    down(button);
    fireEvent.click(button);
    expect(toggle, "the next press is the button's own").toHaveBeenCalledTimes(2);
  });

  it("keeps the rest of a press from the button when the code comes between its two first events", () => {
    const { button, toggle, codeComes } = menu();
    fireEvent.pointerDown(button);
    codeComes();
    const mouse = createEvent.mouseDown(button);
    fireEvent(button, mouse);
    expect(mouse.defaultPrevented).toBe(true);
    fireEvent.click(button);
    expect(toggle).toHaveBeenCalledTimes(1);
  });

  it("opens nothing for a press that left the button, and takes the next one", () => {
    const { button, toggle, codeComes } = menu();
    down(button);
    codeComes();
    expect(toggle).not.toHaveBeenCalled();
    down(button);
    fireEvent.click(button);
    expect(toggle).toHaveBeenCalledTimes(1);
  });

  it("opens it for a key that opens menus, and for no other", () => {
    const { button, toggle, codeComes } = menu();
    fireEvent.keyDown(button, { key: "Tab" });
    fireEvent.keyDown(button, { key: "Enter" });
    codeComes();
    expect(toggle).toHaveBeenCalledTimes(1);
    const again = createEvent.keyDown(button, { key: "Enter" });
    fireEvent(button, again);
    expect(again.defaultPrevented).toBe(false);
  });

  it("opens nothing by itself when nobody pressed", () => {
    const { toggle, codeComes } = menu();
    codeComes();
    expect(toggle).not.toHaveBeenCalled();
  });
});
