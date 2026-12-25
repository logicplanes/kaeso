import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { watchKeyboard } from "./keyboard.js";

const root = document.documentElement;
const value = (name: string) => root.style.getPropertyValue(name);

afterEach(() => vi.unstubAllGlobals());

describe("watchKeyboard", () => {
  const screenOf = (height: number, offsetTop = 0) => {
    const view = Object.assign(new EventTarget(), { height, offsetTop, scale: 1 });
    vi.stubGlobal("visualViewport", view);
    vi.stubGlobal("innerHeight", 844);
    return view;
  };

  it("keeps the frame in what the keyboard leaves of the screen while it types into the frame", () => {
    const view = screenOf(844);
    render(
      <div data-app-frame="screen">
        <input aria-label="Prompt" />
      </div>,
    );
    const stop = watchKeyboard();
    expect(root).not.toHaveAttribute("data-k-keyboard");
    screen.getByRole("textbox").focus();
    // iOS shrinks what is seen and pushes the page up under it.
    Object.assign(view, { height: 508, offsetTop: 120 });
    act(() => void view.dispatchEvent(new Event("resize")));
    expect(root).toHaveAttribute("data-k-keyboard");
    expect(value("--k-view-height")).toBe("508px");
    expect(value("--k-view-top")).toBe("120px");
    expect(value("--k-keyboard")).toBe("216px");
    Object.assign(view, { height: 844, offsetTop: 0 });
    act(() => void view.dispatchEvent(new Event("resize")));
    expect(root).not.toHaveAttribute("data-k-keyboard");
    stop();
    expect(value("--k-view-height")).toBe("");
  });

  it("does the same for the search of a phone's navigation, which stands beside the frame", () => {
    const view = screenOf(844);
    render(
      <>
        <div data-app-frame="screen" />
        <nav data-phone-nav="">
          <input aria-label="Search" />
        </nav>
      </>,
    );
    const stop = watchKeyboard();
    screen.getByRole("textbox").focus();
    Object.assign(view, { height: 508 });
    act(() => void view.dispatchEvent(new Event("resize")));
    expect(root).toHaveAttribute("data-k-keyboard");
    expect(value("--k-view-height")).toBe("508px");
    stop();
  });

  it("leaves the frame alone for a field in a sheet over it, and for the browser's own bars", () => {
    const view = screenOf(508);
    render(<input aria-label="Name" />);
    screen.getByRole("textbox").focus();
    const stop = watchKeyboard();
    expect(value("--k-keyboard")).toBe("336px");
    expect(root).not.toHaveAttribute("data-k-keyboard");
    Object.assign(view, { height: 770 });
    act(() => void view.dispatchEvent(new Event("resize")));
    expect(root).not.toHaveAttribute("data-k-keyboard");
    stop();
  });
});
