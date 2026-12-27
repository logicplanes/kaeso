import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { renderToString } from "react-dom/server";
import { hydrateRoot } from "react-dom/client";
import { Kbd } from "./kbd.js";

const onPlatform = (platform: string) => Object.defineProperty(navigator, "platform", { configurable: true, value: platform });
const withHints = (platform: string) =>
  Object.defineProperty(navigator, "userAgentData", { configurable: true, value: { platform, mobile: false, brands: [] } });

afterEach(() => {
  delete (navigator as unknown as Record<string, unknown>).platform;
  delete (navigator as unknown as Record<string, unknown>).userAgentData;
  document.body.innerHTML = "";
});

describe("Kbd", () => {
  it("hydrates a server render without a mismatch, then shows the Mac key", async () => {
    const container = document.createElement("div");
    onPlatform("MacIntel");
    container.innerHTML = renderToString(<Kbd>mod</Kbd>);
    document.body.append(container);
    expect(container).toHaveTextContent("Ctrl");
    const onRecoverableError = vi.fn();
    const root = await act(async () => hydrateRoot(container, <Kbd>mod</Kbd>, { onRecoverableError }));
    expect(onRecoverableError).not.toHaveBeenCalled();
    expect(screen.getByText("⌘")).toHaveAttribute("aria-hidden", "true");
    expect(screen.getByText("Command")).toHaveClass("sr-only");
    act(() => root.unmount());
  });

  it("shows Command on macOS and iOS and Ctrl elsewhere, from client hints before the platform", () => {
    const shown = () => {
      const { container, unmount } = render(<Kbd keys={["mod", "k"]} />);
      const text = container.textContent;
      unmount();
      return text;
    };
    withHints("macOS");
    expect(shown()).toBe("⌘CommandK");
    withHints("Linux");
    onPlatform("MacIntel");
    expect(shown()).toBe("CtrlControlK");
    delete (navigator as unknown as Record<string, unknown>).userAgentData;
    expect(shown()).toBe("⌘CommandK");
    onPlatform("iPad");
    expect(shown()).toBe("⌘CommandK");
    onPlatform("Win32");
    expect(shown()).toBe("CtrlControlK");
    onPlatform("");
    expect(shown()).toBe("CtrlControlK");
  });

  it("names Alt as Alt off a Mac, and Option on one", () => {
    onPlatform("Linux x86_64");
    const { container, unmount } = render(<Kbd>alt</Kbd>);
    expect(container.textContent).toBe("Alt");
    unmount();
    onPlatform("MacIntel");
    expect(render(<Kbd>alt</Kbd>).container.textContent).toBe("⌥Option");
  });

  it("renders Ctrl on the server whatever the machine, so the first paint is the same everywhere", () => {
    withHints("macOS");
    onPlatform("MacIntel");
    expect(renderToString(<Kbd keys={["mod", "k"]} />)).toContain("Ctrl");
  });

  it("reads a key as its name, never twice, and gives letters no extra name", () => {
    onPlatform("MacIntel");
    const { container } = render(
      <>
        <Kbd>shift</Kbd>
        <Kbd>k</Kbd>
      </>,
    );
    const [shift, k] = [...container.querySelectorAll("kbd")];
    expect(shift).not.toHaveAttribute("title");
    expect(shift).not.toHaveAttribute("aria-label");
    expect(shift).toHaveTextContent("⇧Shift");
    expect(k?.textContent).toBe("K");
  });

  it("renders a repeated key in a sequence without a duplicate React key", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => undefined);
    render(<Kbd keys={[["g", "g"]]} />);
    expect(error).not.toHaveBeenCalled();
    error.mockRestore();
  });

  it("knows a key by the name a browser gives it, so no list shows “escape” in the middle of German words", () => {
    onPlatform("Win32");
    const shown = (key: string) => {
      const { container, unmount } = render(<Kbd keys={[key]} />);
      const text = container.textContent;
      unmount();
      return text;
    };
    expect(["Escape", "Control", "Return", "ArrowUp"].map(shown)).toEqual(["esc", "ctrl", "enter", "up"].map(shown));
    onPlatform("MacIntel");
    expect(shown("escape")).toBe("escEscape");
    expect(shown("Page down")).toBe("Page down");
  });

  it("draws one cap on every ground, and none where a row has its own color", () => {
    const { container } = render(
      <>
        <Kbd>k</Kbd>
        <Kbd tone="inherit">k</Kbd>
        <Kbd tone="onInk">k</Kbd>
        <Kbd tone="plain">k</Kbd>
      </>,
    );
    const [page, button, ink, menu] = [...container.querySelectorAll("kbd")];
    for (const cap of [page, button, ink]) expect(cap).toHaveClass("bg-current/10", "rounded-kbd");
    expect(menu).not.toHaveClass("rounded-kbd");
    expect(page).toHaveClass("text-fg-secondary");
    for (const own of [button, menu]) expect(own?.className).not.toMatch(/(^| )text-(?!caption)/);
  });

  it("says “then” in the color of the keys beside it", () => {
    render(
      <>
        <Kbd keys={[["g"], ["l"]]} />
        <Kbd keys={[["g"], ["l"]]} tone="plain" className="text-fg-tertiary" />
      </>,
    );
    const [page, row] = screen.getAllByText("then");
    expect(page).toHaveClass("text-fg-secondary");
    expect(row).not.toHaveClass("text-fg-secondary");
  });
});
