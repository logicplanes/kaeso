import { useLayoutEffect, useSyncExternalStore } from "react";
import { act, createEvent, fireEvent, render, screen } from "@testing-library/react";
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
  return { button: screen.getByRole("button", { name: "Ada" }), toggle, codeComes: () => act(async () => rerender(shown(true))) };
}

/** A button that answers a press only once the menu beside it is drawn and has handed it how, as the library's menus do. */
function handedOver(onClick: () => void) {
  let handed: (() => void) | undefined;
  let tell = () => {};
  const subscribe = (listener: () => void) => {
    tell = listener;
    return () => {};
  };
  const Opener = () => (
    <button type="button" onClick={useSyncExternalStore(subscribe, () => handed)}>
      Ada
    </button>
  );
  const Menu = () => {
    useLayoutEffect(() => {
      handed = onClick;
      tell();
    }, []);
    return null;
  };
  return { Opener, Menu };
}

const down = (button: HTMLElement) => {
  fireEvent.pointerDown(button);
  fireEvent.mouseDown(button);
};

describe("OpensWhenReady", () => {
  it("opens a menu that was pressed before its code was there, once the code comes", async () => {
    const { button, toggle, codeComes } = menu();
    down(button);
    fireEvent.click(button);
    expect(toggle).not.toHaveBeenCalled();
    await codeComes();
    expect(toggle).toHaveBeenCalledTimes(1);
  });

  it("opens it only at the end of a press that is still going on when the code comes, and once", async () => {
    const { button, toggle, codeComes } = menu();
    down(button);
    await codeComes();
    expect(toggle).not.toHaveBeenCalled();
    fireEvent.click(button);
    expect(toggle).toHaveBeenCalledTimes(1);
    down(button);
    fireEvent.click(button);
    expect(toggle, "the next press is the button's own").toHaveBeenCalledTimes(2);
  });

  it("keeps the rest of a press from the button when the code comes between its two first events", async () => {
    const { button, toggle, codeComes } = menu();
    fireEvent.pointerDown(button);
    await codeComes();
    const mouse = createEvent.mouseDown(button);
    fireEvent(button, mouse);
    expect(mouse.defaultPrevented).toBe(true);
    fireEvent.click(button);
    expect(toggle).toHaveBeenCalledTimes(1);
  });

  it("opens nothing for a press that left the button, and takes the next one", async () => {
    const { button, toggle, codeComes } = menu();
    down(button);
    await codeComes();
    expect(toggle).not.toHaveBeenCalled();
    down(button);
    fireEvent.click(button);
    expect(toggle).toHaveBeenCalledTimes(1);
  });

  it("opens it for a key that opens menus, and for no other", async () => {
    const { button, toggle, codeComes } = menu();
    fireEvent.keyDown(button, { key: "Tab" });
    fireEvent.keyDown(button, { key: "Enter" });
    await codeComes();
    expect(toggle).toHaveBeenCalledTimes(1);
    const again = createEvent.keyDown(button, { key: "Enter" });
    fireEvent(button, again);
    expect(again.defaultPrevented).toBe(false);
  });

  it("opens a menu whose button is handed what answers a press in the same draw the code comes with", async () => {
    const toggle = vi.fn();
    const { Opener, Menu } = handedOver(toggle);
    const shown = (ready: boolean) => (
      <OpensWhenReady ready={ready}>
        <Opener />
        {ready && <Menu />}
      </OpensWhenReady>
    );
    const { rerender } = render(shown(false));
    fireEvent.keyDown(screen.getByRole("button", { name: "Ada" }), { key: "Enter" });
    await act(async () => rerender(shown(true)));
    expect(toggle).toHaveBeenCalledTimes(1);
  });

  it("opens nothing by itself when nobody pressed", async () => {
    const { toggle, codeComes } = menu();
    await codeComes();
    expect(toggle).not.toHaveBeenCalled();
  });
});
