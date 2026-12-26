import { createRef, StrictMode, useState } from "react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppFrame } from "../app-frame/app-frame.js";
import { Menu } from "../menu/menu.js";
import { PageHeader } from "../page-header/page-header.js";
import { icons } from "../../icons/vocabulary.js";
import { SidebarFloatingContext, SidebarSheetContext } from "../sidebar/sidebar-context.js";
import { AppSidebar, type AppSidebarPicker } from "./app-sidebar.js";
import { AppSidebarSectionAction } from "../app-sidebar-section-action/app-sidebar-section-action.js";
import { phone } from "../../../test/phone.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { LinkProvider, type LinkComponentProps } from "../../utils/link-provider.js";
import { AppSidebarFilter } from "../app-sidebar-filter/app-sidebar-filter.js";

await import("../tooltip/tooltip-root.js");
await import("../sidebar/sidebar-menu.js");
await import("./app-sidebar-picker.js");
await import("./app-sidebar-feel.js");

function Rail({ onSearch, onChoose }: { onSearch?: () => void; onChoose?: () => void }) {
  return (
    <AppSidebar.Rail
      head={
        <AppSidebar.RailSwitcher avatar={<i />} label="Northwind Labs">
          <Menu.Item onClick={onChoose}>Globex</Menu.Item>
        </AppSidebar.RailSwitcher>
      }
      foot={<AppSidebar.RailItem icon={icons.help} label="Documentation" href="https://docs.example.com" external />}
    >
      <AppSidebar.RailItem icon={icons.home} label="Home" href="/home" area="home" shortcut={["alt", "1"]} />
      <AppSidebar.RailItem icon={icons.search} label="Search" shortcut={["mod", "k"]} onClick={onSearch} />
      <AppSidebar.RailItem icon={icons.settings} label="Settings" href="/settings" area="settings" shortcut={["alt", "2"]} />
    </AppSidebar.Rail>
  );
}

function Console({ children, storageKey }: { children?: React.ReactNode; storageKey?: string }) {
  return (
    <AppSidebar.Provider storageKey={storageKey}>
      <AppFrame
        sidebar={
          <AppSidebar
            aria-label="Console"
            area="home"
            rail={<Rail />}
            panel={(area) => (
              <>
                <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{area === "home" ? "Northwind Labs" : "Its settings"}</AppSidebar.Title>
                <AppSidebar.Content>
                  {children ?? (
                    <AppSidebar.Section>
                      <AppSidebar.Item icon={icons.overview} href="/home" active={area === "home"}>
                        Overview
                      </AppSidebar.Item>
                      <AppSidebar.Item href="/analytics">Analytics</AppSidebar.Item>
                      <AppSidebar.Item href="/providers">Providers</AppSidebar.Item>
                    </AppSidebar.Section>
                  )}
                </AppSidebar.Content>
              </>
            )}
          />
        }
      >
        <PageHeader start={<AppFrame.MenuButton />} title="Overview" />
      </AppFrame>
    </AppSidebar.Provider>
  );
}

const nav = () => screen.getByRole("navigation", { name: "Console" });
const column = () => document.querySelector<HTMLElement>(".sidebar-motion")!;
const panel = () => document.querySelector<HTMLElement>("[data-sidebar-panel]")!;

afterEach(() => localStorage.clear());

/** What the column holds beside the rail, whose own width an app around the console may set. */
const panelWidth = () => Number(/^calc\(var\(--k-rail-width\) \+ (\d+)px\)$/.exec(document.querySelector<HTMLElement>(".sidebar-motion")!.style.width)?.[1]);

const onAPhone = phone;

const pointer = (type: string, clientX: number, clientY: number) =>
  Object.defineProperty(new MouseEvent(type, { bubbles: true, clientX, clientY }), "pointerType", { value: "mouse" });
const pointAt = (el: Element, x: number, y: number) => fireEvent(el, pointer("pointermove", x, y));

/** Moves the pointer over an element in a straight line, with an event every 8 ms as a mouse sends them. Needs fake timers. */
function travel(el: Element, from: { x: number; y: number }, to: { x: number; y: number }, pixelsPerSecond: number) {
  const steps = Math.ceil(((Math.hypot(to.x - from.x, to.y - from.y) / pixelsPerSecond) * 1000) / 8);
  for (let i = 0; i <= steps; i++) {
    pointAt(el, from.x + ((to.x - from.x) * i) / steps, from.y + ((to.y - from.y) * i) / steps);
    act(() => vi.advanceTimersByTime(8));
  }
}

it("keeps the names an app around the console sets its measures and finds its parts by", async () => {
  const user = userEvent.setup();
  const { unmount } = render(<Console />);
  expect(column().style.width).toBe("calc(var(--k-rail-width) + 248px)");
  const head = panel().querySelector("[data-sidebar-head]");
  expect(head).toContainElement(within(nav()).getByRole("button", { name: "Collapse sidebar" }));
  expect(head).toHaveClass("app-panel-head");
  unmount();
  onAPhone();
  render(<Console />);
  await user.click(document.querySelector<HTMLElement>("[data-phone-bar] button[aria-haspopup=dialog]")!);
  await screen.findByRole("dialog", { name: "Navigation" });
  expect(document.querySelector(".fixed.bg-overlay")).toHaveAttribute("data-backdrop");
  vi.restoreAllMocks();
});

describe("AppSidebar's rail and panel", () => {
  it("measures the rail and the panel as one column, and hiding it leaves the rail", async () => {
    const user = userEvent.setup();
    render(<Console />);
    expect(panelWidth()).toBe(248);
    await user.click(within(nav()).getByRole("button", { name: "Collapse sidebar" }));
    expect(panelWidth()).toBe(0);
    // Installed apps for Mac read it to name their button "Show Sidebar".
    expect(column()).toHaveAttribute("data-collapsed");
    expect(panel()).toHaveAttribute("inert");
    expect(within(nav()).getByRole("link", { name: "Settings" })).toBeInTheDocument();
    expect(within(nav()).queryByRole("link", { name: "Overview" })).not.toBeInTheDocument();
  });

  it("hides and shows the panel by a press on the area people are in, and leaves a click with a modifier to the browser", () => {
    render(<Console />);
    const home = within(nav()).getByRole("link", { name: "Home" });
    expect(home).toHaveAttribute("aria-expanded", "true");
    expect(fireEvent.click(home)).toBe(false);
    expect(panelWidth()).toBe(0);
    expect(home).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(home);
    expect(panelWidth()).toBe(248);
    home.addEventListener("click", (e) => e.preventDefault());
    fireEvent.click(home, { metaKey: true });
    expect(panelWidth()).toBe(248);
  });

  describe("with its panel hidden", () => {
    const over = () => panel().hasAttribute("data-panel-over");
    const area = (name: string) => within(nav()).getByRole("link", { name });
    const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms));
    const move = (el: Element) => pointAt(el, 0, 0);
    const leave = (pointerType = "mouse") => {
      const e = new MouseEvent("pointerleave");
      Object.defineProperty(e, "pointerType", { value: pointerType });
      fireEvent(nav(), e);
    };
    const hide = async () => {
      render(<Console />);
      await waitFor(() => expect(screen.getByRole("separator")).toBeInTheDocument());
      fireEvent.keyDown(window, { key: "[" });
      expect(over()).toBe(false);
      vi.useFakeTimers();
    };
    afterEach(() => vi.useRealTimers());

    it("brings the pages of the area the pointer rests on over the page, and takes them away when it leaves", async () => {
      await hide();
      move(area("Settings"));
      wait(100);
      expect(over()).toBe(false);
      wait(30);
      expect(over()).toBe(true);
      expect(panel()).toHaveTextContent("Its settings");
      expect(panel()).not.toHaveAttribute("inert");
      expect(panelWidth()).toBe(0);
      leave();
      wait(100);
      fireEvent.pointerEnter(nav());
      wait(200);
      expect(over()).toBe(true);
      leave();
      wait(200);
      expect(over()).toBe(false);
      expect(panel()).toHaveAttribute("inert");
    });

    it("keeps the panel while the pointer crosses another area on its way there, and changes it for one that rests", async () => {
      await hide();
      move(area("Home"));
      wait(130);
      travel(area("Settings"), { x: 20, y: 20 }, { x: 50, y: 30 }, 100);
      expect(panel()).toHaveTextContent("Northwind Labs");
      move(area("Settings"));
      wait(130);
      expect(panel()).toHaveTextContent("Its settings");
    });

    it("goes once a page is chosen, with a press elsewhere and with Escape", async () => {
      await hide();
      const peek = () => {
        move(area("Settings"));
        wait(130);
        expect(over()).toBe(true);
      };
      peek();
      const analytics = within(nav()).getByRole("link", { name: "Analytics" });
      analytics.addEventListener("click", (e) => e.preventDefault());
      fireEvent.click(analytics);
      // The link is there until its click has been heard, or the browser would load the page anew.
      expect(over()).toBe(true);
      wait(1);
      expect(over()).toBe(false);
      peek();
      fireEvent.pointerDown(within(nav()).getByRole("link", { name: "Analytics" }));
      expect(over()).toBe(true);
      fireEvent.pointerDown(screen.getByRole("heading", { name: "Overview" }));
      expect(over()).toBe(false);
      peek();
      within(nav()).getByRole("link", { name: "Analytics" }).focus();
      fireEvent.keyDown(document.activeElement!, { key: "Escape" });
      expect(over()).toBe(false);
      expect(area("Settings")).toHaveFocus();
    });

    it("goes with the pointer and with Escape while a dialog or a message of the page is open, but waits for its own menu", async () => {
      await hide();
      const other = document.createElement("div");
      other.setAttribute("role", "dialog");
      document.body.append(other);
      try {
        move(area("Settings"));
        wait(130);
        leave();
        wait(200);
        expect(over()).toBe(false);
        move(area("Home"));
        wait(130);
        const opener = document.createElement("button");
        opener.setAttribute("aria-haspopup", "menu");
        opener.setAttribute("aria-expanded", "true");
        panel().append(opener);
        leave();
        wait(400);
        fireEvent.keyDown(document.body, { key: "Escape" });
        expect(over()).toBe(true);
        // Closed, it was the only layer that key or press was for; the panel goes once the pointer has been back and left.
        opener.remove();
        wait(400);
        expect(over()).toBe(true);
        fireEvent(nav(), pointer("pointerenter", 0, 0));
        leave();
        wait(200);
        expect(over()).toBe(false);
      } finally {
        other.remove();
      }
    });

    it("takes no focus with it when a page is chosen by keyboard", async () => {
      await hide();
      move(area("Settings"));
      wait(130);
      const page = within(panel()).getAllByRole("link")[0]!;
      page.addEventListener("click", (e) => e.preventDefault());
      page.focus();
      fireEvent.click(page, { detail: 0 });
      wait(1);
      expect(over()).toBe(false);
      expect(area("Settings")).toHaveFocus();
    });

    it("stays with a click on the area people are in, or on the panel's own button", async () => {
      await hide();
      move(area("Home"));
      wait(130);
      fireEvent.click(within(nav()).getByRole("button", { name: "Keep sidebar open" }));
      expect(over()).toBe(false);
      expect(panelWidth()).toBe(248);
    });

    it("shows a tapped area's pages at once and keeps them when the finger lifts", async () => {
      await hide();
      const settings = area("Settings");
      settings.addEventListener("click", (e) => e.preventDefault());
      fireEvent.pointerDown(settings, { pointerType: "touch" });
      fireEvent.click(settings, { detail: 1 });
      expect(over()).toBe(true);
      leave("touch");
      wait(300);
      expect(over()).toBe(true);
    });

    it("peeks while the pointer rests on the page's button", async () => {
      await hide();
      fireEvent.pointerEnter(screen.getByRole("button", { name: "Expand sidebar" }));
      wait(800);
      expect(over()).toBe(true);
      expect(document.querySelector("[data-nav-sheet]")).toBeNull();
    });

    it("stays closed over a pointer that hasn't moved since, and peeks again once it does", async () => {
      await hide();
      const button = () => screen.getByRole("button", { name: "Expand sidebar" });
      const at = (type: string, x: number, el: Element = button()) => fireEvent(el, pointer(type, x, 10));
      at("pointerover", 60);
      wait(800);
      expect(over()).toBe(true);
      // Over the page the panel lies on the button, and the pointer goes a little way in it.
      at("pointermove", 80, panel());
      fireEvent.keyDown(document.body, { key: "Escape" });
      expect(over()).toBe(false);
      // The button lies under the pointer again, which the browser says as if the pointer had come.
      at("pointerover", 80);
      at("pointermove", 80);
      wait(800);
      expect(over()).toBe(false);
      at("pointermove", 81);
      wait(800);
      expect(over()).toBe(true);
    });
  });

  it("shows another area's pages while the pointer rests on it, and its own again when it leaves", async () => {
    render(<Console />);
    await screen.findByRole("separator");
    vi.useFakeTimers();
    try {
      const send = (el: Element, type: string) => fireEvent(el, pointer(type, 0, 0));
      send(within(nav()).getByRole("link", { name: "Settings" }), "pointermove");
      act(() => vi.advanceTimersByTime(130));
      expect(panel()).toHaveTextContent("Its settings");
      expect(panelWidth()).toBe(248);
      expect(within(nav()).getByRole("link", { name: "Home" })).toHaveAttribute("aria-current", "true");
      send(within(nav()).getByRole("link", { name: "Home" }), "pointermove");
      act(() => vi.advanceTimersByTime(130));
      expect(panel()).toHaveTextContent("Northwind Labs");
      send(within(nav()).getByRole("link", { name: "Settings" }), "pointermove");
      act(() => vi.advanceTimersByTime(130));
      send(nav(), "pointerleave");
      act(() => vi.advanceTimersByTime(200));
      expect(panel()).toHaveTextContent("Northwind Labs");
    } finally {
      vi.useRealTimers();
    }
  });

  describe("with its panel shown and the pointer on its way elsewhere", () => {
    const area = (name: string) => within(nav()).getByRole("link", { name });
    beforeEach(async () => {
      render(<Console />);
      await screen.findByRole("separator");
      vi.useFakeTimers();
    });
    afterEach(() => vi.useRealTimers());

    it("keeps its pages while the pointer passes over the rail in under the delay", () => {
      pointAt(area("Settings"), 26, 190);
      act(() => vi.advanceTimersByTime(110));
      pointAt(within(nav()).getByRole("link", { name: /^Documentation/ }), 26, 800);
      act(() => vi.advanceTimersByTime(1000));
      expect(panel()).toHaveTextContent("Northwind Labs");
    });

    it.each([80, 150, 300, 1000])("keeps them while it crosses an area at %i px a second, down the rail or diagonally into the panel", (speed) => {
      travel(area("Settings"), { x: 26, y: 183 }, { x: 26, y: 219 }, speed);
      pointAt(within(nav()).getByRole("link", { name: /^Documentation/ }), 26, 800);
      expect(panel()).toHaveTextContent("Northwind Labs");
      travel(area("Settings"), { x: 14, y: 183 }, { x: 44, y: 213 }, speed);
      pointAt(within(panel()).getAllByRole("link")[0]!, 80, 250);
      act(() => vi.advanceTimersByTime(1000));
      expect(panel()).toHaveTextContent("Northwind Labs");
    });
  });

  it("keeps the pages of an area it only shows while someone types into a field there", async () => {
    render(
      <AppSidebar.Provider>
        <AppFrame
          sidebar={
            <AppSidebar
              aria-label="Console"
              area="home"
              rail={<Rail />}
              panel={(area) => (
                <>
                  <AppSidebar.Title>{area}</AppSidebar.Title>
                  <input aria-label="Search settings" />
                </>
              )}
            />
          }
        >
          <h1>Overview</h1>
        </AppFrame>
      </AppSidebar.Provider>,
    );
    await screen.findByRole("separator");
    vi.useFakeTimers();
    try {
      pointAt(within(nav()).getByRole("link", { name: "Settings" }), 0, 0);
      act(() => vi.advanceTimersByTime(130));
      act(() => within(panel()).getByRole("textbox").focus());
      fireEvent(nav(), pointer("pointerleave", 700, 500));
      act(() => vi.advanceTimersByTime(2000));
      expect(panel()).toHaveTextContent("settings");
      act(() => within(panel()).getByRole("textbox").blur());
      act(() => vi.advanceTimersByTime(400));
      expect(panel()).toHaveTextContent("home");
    } finally {
      vi.useRealTimers();
    }
  });

  it("starts with the panel hidden in a narrow window until the person chooses, and remembers that", () => {
    const wide = window.matchMedia;
    window.matchMedia = ((query: string) => ({
      matches: query === "(max-width: 1179px)" || query.includes("min-width: 1024px"),
      media: query,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    })) as unknown as typeof window.matchMedia;
    try {
      const narrow = (
        <AppSidebar.Provider storageKey="console" hideBelow={1180}>
          <AppSidebar
            aria-label="Console"
            area="home"
            rail={<Rail />}
            panel={() => <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>Northwind Labs</AppSidebar.Title>}
          />
        </AppSidebar.Provider>
      );
      const { unmount } = render(narrow);
      expect(panelWidth()).toBe(0);
      fireEvent.keyDown(window, { key: "[" });
      expect(panelWidth()).toBe(248);
      unmount();
      render(narrow);
      expect(panelWidth()).toBe(248);
    } finally {
      window.matchMedia = wide;
    }
  });

  it("parts the place from what follows with a line, and draws none where there is no place", () => {
    const line = () => document.querySelector("[data-sidebar-rail] .bg-line");
    const { rerender } = render(
      <AppSidebar.Rail head={<b>Place</b>}>
        <AppSidebar.RailItem icon={icons.home} label="Home" href="/home" />
      </AppSidebar.Rail>,
    );
    expect(line()?.previousElementSibling).toHaveTextContent("Place");
    rerender(
      <AppSidebar.Rail>
        <AppSidebar.RailItem icon={icons.home} label="Home" href="/home" />
      </AppSidebar.Rail>,
    );
    expect(line()).toBeNull();
  });

  it("marks an area where something waits with a dot and a word", () => {
    render(
      <AppSidebar.Rail>
        <AppSidebar.RailItem icon={icons.settings} label="Settings" href="/settings" mark="New" />
      </AppSidebar.Rail>,
    );
    expect(screen.getByRole("link", { name: "Settings: New" }).querySelector(".bg-info")).not.toBeNull();
  });

  it("keeps the focus on the rail when [ hides the panel, and moves it from the panel to the page's button", async () => {
    render(<Console />);
    const settings = within(nav()).getByRole("link", { name: "Settings" });
    settings.focus();
    fireEvent.keyDown(settings, { key: "[" });
    expect(settings).toHaveFocus();
    fireEvent.keyDown(settings, { key: "[" });
    const overview = within(nav()).getByRole("link", { name: "Overview" });
    overview.focus();
    fireEvent.keyDown(overview, { key: "[" });
    await waitFor(() => expect(screen.getByRole("button", { name: "Expand sidebar" })).toHaveFocus());
  });

  describe("at its edge", () => {
    const edge = () => screen.findByRole("separator");
    const drag = (el: HTMLElement, from: number, to: number) => {
      el.setPointerCapture = () => undefined;
      fireEvent.pointerDown(el, { button: 0, clientX: from });
      fireEvent(el, new MouseEvent("pointermove", { clientX: to }));
    };
    const drop = (el: HTMLElement) => fireEvent(el, new MouseEvent("pointerup"));

    it("resizes the panel, remembers it and returns to its usual width with a double-click", async () => {
      const { unmount } = render(<Console storageKey="console" />);
      const handle = await edge();
      fireEvent.keyDown(handle, { key: "ArrowRight" });
      expect(panelWidth()).toBe(256);
      drag(handle, 300, 290);
      expect(panelWidth()).toBe(246);
      expect(handle).toHaveAttribute("data-dragging");
      drop(handle);
      expect(handle).not.toHaveAttribute("data-dragging");
      unmount();
      render(<Console storageKey="console" />);
      expect(panelWidth()).toBe(246);
      const again = await edge();
      drag(again, 300, 301);
      drop(again);
      expect(panelWidth()).toBe(246);
      fireEvent.doubleClick(again);
      expect(panelWidth()).toBe(248);
      fireEvent.pointerDown(again, { button: 2 });
      fireEvent.keyDown(again, { key: "End" });
      expect(panelWidth()).toBe(280);
      fireEvent.keyDown(again, { key: "a" });
      fireEvent.keyDown(again, { key: "Enter" });
      expect(panelWidth()).toBe(0);
    });

    it("snaps to hidden far under its smallest width, back while still dragged, and keeps the width for the next time", async () => {
      render(<Console />);
      const handle = await edge();
      drag(handle, 300, 200);
      expect(panelWidth()).toBe(0);
      fireEvent(handle, new MouseEvent("pointermove", { clientX: 280 }));
      expect(panelWidth()).toBe(232);
      fireEvent(handle, new MouseEvent("pointermove", { clientX: 150 }));
      drop(handle);
      expect(panel()).toHaveAttribute("data-panel-hidden");
      fireEvent.keyDown(window, { key: "[" });
      expect(panelWidth()).toBe(248);
    });
  });

  it("marks the area shown, opens the documentation in a new tab and says so", () => {
    render(<Console />);
    expect(within(nav()).getByRole("link", { name: "Home" })).toHaveAttribute("aria-current", "true");
    expect(within(nav()).getByRole("link", { name: "Settings" })).not.toHaveAttribute("aria-current");
    const docs = within(nav()).getByRole("link", { name: /^Documentation/ });
    expect(docs).toHaveAttribute("target", "_blank");
    expect(docs).toHaveAccessibleName(/new tab/);
  });

  it("walks the rail and the panel with the arrow keys, steps between them, and jumps to a letter", async () => {
    render(<Console />);
    await screen.findByRole("separator");
    const at = (role: "link" | "button", name: string | RegExp) => within(nav()).getByRole(role, { name });
    const press = (key: string, init = {}) => fireEvent.keyDown(document.activeElement!, { key, ...init });
    at("button", "Northwind Labs").focus();
    press("ArrowDown");
    expect(at("link", "Home")).toHaveFocus();
    press("ArrowDown");
    expect(at("button", "Search")).toHaveFocus();
    press("End");
    expect(at("link", /^Documentation/)).toHaveFocus();
    press("ArrowDown");
    expect(at("button", "Northwind Labs")).toHaveFocus();
    press("ArrowUp");
    expect(at("link", /^Documentation/)).toHaveFocus();
    press("ArrowRight");
    expect(at("link", "Overview")).toHaveFocus();
    press("ArrowDown");
    expect(at("link", "Analytics")).toHaveFocus();
    press("p");
    expect(at("link", "Providers")).toHaveFocus();
    press("z");
    press("a", { ctrlKey: true });
    press("g");
    press("a");
    expect(at("link", "Providers")).toHaveFocus();
    press("ArrowLeft");
    expect(at("link", "Home")).toHaveFocus();
    press("Home");
    expect(at("button", "Northwind Labs")).toHaveFocus();
    press("Tab");
    expect(at("button", "Northwind Labs")).toHaveFocus();
  });

  it("steps from the filter to the first row", async () => {
    render(
      <AppSidebar.Provider>
        <AppSidebar
          area="settings"
          rail={<Rail />}
          panel={() => (
            <>
              <AppSidebarFilter label="Search settings" />
              <AppSidebar.Section>
                <AppSidebar.Item href="/members">Members</AppSidebar.Item>
              </AppSidebar.Section>
            </>
          )}
        />
      </AppSidebar.Provider>,
    );
    await screen.findByRole("separator");
    const field = screen.getByRole("searchbox");
    field.focus();
    fireEvent.keyDown(field, { key: "m" });
    expect(field).toHaveFocus();
    fireEvent.keyDown(field, { key: "ArrowDown" });
    expect(screen.getByRole("link", { name: "Members" })).toHaveFocus();
  });

  it("says nothing over the pages an area shows when the keyboard reaches it, but names one whose pages are out of sight", async () => {
    const user = userEvent.setup();
    render(<Console />);
    const link = (name: string) => within(nav()).getByRole("link", { name });
    await user.tab();
    while (document.activeElement !== link("Settings")) await user.tab();
    expect(await screen.findByText("Settings", { selector: "[data-open] *" })).toBeInTheDocument();
    while (document.activeElement !== link("Home")) await user.tab({ shift: true });
    await waitFor(() => expect(screen.queryByText("Settings", { selector: "[data-open] *" })).not.toBeInTheDocument());
    expect(screen.queryByText("Home", { selector: "[data-open] *" })).not.toBeInTheDocument();
  });

  it("names the area people are in with its shortcut under the pointer, and leaves the others to their pages", async () => {
    const user = userEvent.setup();
    render(<Console />);
    await user.hover(within(nav()).getByRole("link", { name: "Home" }));
    const tip = await screen.findByText("Home", { selector: "[data-open] *" });
    expect(tip.closest("[data-open]")).toHaveTextContent(/1/);
    await user.hover(within(nav()).getByRole("link", { name: "Settings" }));
    await waitFor(() => expect(panel()).toHaveTextContent("Its settings"));
    expect(screen.queryByText("Settings", { selector: "[data-open] *" })).not.toBeInTheDocument();
  });
});

describe("AppSidebar's place and person", () => {
  it("opens the menu beside the picture, which is named with what it is and what it does", async () => {
    const user = userEvent.setup();
    const chosen = vi.fn();
    render(
      <AppSidebar.Provider>
        <AppSidebar area="home" rail={<Rail onChoose={chosen} />} panel={() => null} />
      </AppSidebar.Provider>,
    );
    const place = screen.getByRole("button", { name: "Northwind Labs", description: "Switch or open settings" });
    await user.click(place);
    await user.click(await screen.findByRole("menuitem", { name: "Globex" }));
    expect(chosen).toHaveBeenCalledOnce();
  });

  it("says a caption after the name and warns beside the picture", () => {
    render(
      <AppSidebar.Rail
        foot={
          <>
            <AppSidebar.RailSwitcher at="bottom" active avatar={<i />} label="Ada Okafor" aria-label="Account and sign out">
              {null}
            </AppSidebar.RailSwitcher>
            <AppSidebar.RailSwitcher switches avatar={<i />} label="Globex" caption="Deletion on 20 Oct" captionTone="danger">
              {null}
            </AppSidebar.RailSwitcher>
          </>
        }
      />,
    );
    expect(screen.getByRole("button", { name: "Ada Okafor", description: "Account and sign out" })).toHaveAttribute("aria-current", "true");
    const globex = screen.getByRole("button", { name: "Globex: Deletion on 20 Oct" });
    expect(globex.querySelectorAll("svg")).toHaveLength(2);
  });

  it("is only a picture with its name when there is nothing to open", () => {
    render(<AppSidebar.RailSwitcher avatar={<i />} label="Northwind Labs" />);
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Northwind Labs" })).toBeInTheDocument();
  });
});

describe("AppSidebar's title", () => {
  function Project({ options, picked }: { options?: AppSidebarPicker["options"]; picked: (value: string) => void }) {
    const [value, setValue] = useState("a");
    return (
      <AppSidebar.Title
        picker={{
          label: "Switch project",
          placeholder: "Search projects",
          options,
          value,
          onValueChange: (next) => (setValue(next), picked(next)),
          all: { label: "All projects", onSelect: () => picked("all") },
        }}
      >
        {value === "a" ? "Checkout assistant" : "Support triage"}
      </AppSidebar.Title>
    );
  }
  const options = [
    { value: "a", label: "Checkout assistant", href: "/a" },
    { value: "b", label: "Support triage", href: "/b" },
  ];

  it("leaves a click with the command key to the browser, whose new tab opens the other place", async () => {
    const user = userEvent.setup();
    const picked = vi.fn();
    render(<Project options={options} picked={picked} />);
    await user.click(screen.getByRole("button", { name: "Checkout assistant" }));
    const link = (await screen.findByRole("option", { name: "Support triage" })).querySelector("a")!;
    expect(link).toHaveAttribute("href", "/b");
    expect(fireEvent.click(link, { metaKey: true })).toBe(true);
    expect(picked).not.toHaveBeenCalled();
    fireEvent.click(link);
    expect(picked).toHaveBeenCalledWith("b");
  });

  it("draws a place as the app's own link, so what that link loads ahead is loaded here too", async () => {
    const user = userEvent.setup();
    const near = vi.fn();
    const Ahead = ({ href, ...props }: LinkComponentProps) => <a href={href} onMouseEnter={() => near(href)} {...props} />;
    render(
      <LinkProvider component={Ahead}>
        <Project options={options} picked={vi.fn()} />
      </LinkProvider>,
    );
    await user.click(screen.getByRole("button", { name: "Checkout assistant" }));
    await user.hover(within(await screen.findByRole("option", { name: "Support triage" })).getByText("Support triage"));
    expect(near).toHaveBeenCalledWith("/b");
  });

  it("switches the place from a list with a search, and offers all of them at its end", async () => {
    const user = userEvent.setup();
    const picked = vi.fn();
    render(<Project options={options} picked={picked} />);
    await user.click(screen.getByRole("button", { name: "Checkout assistant", description: "Switch project" }));
    const search = await screen.findByRole("combobox", { name: "Search projects" });
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Checkout assistant", "Support triage", "All projects"]);
    expect(screen.getByRole("option", { name: "Checkout assistant" })).toHaveAttribute("aria-selected", "true");
    await user.type(search, "tri{Enter}");
    expect(picked).toHaveBeenLastCalledWith("b");
    await waitFor(() => expect(screen.queryByRole("combobox")).not.toBeInTheDocument());
    const title = screen.getByRole("button", { name: "Support triage" });
    await waitFor(() => expect(title).toHaveFocus());
    await user.click(title);
    await user.click(await screen.findByRole("option", { name: "All projects" }));
    expect(picked).toHaveBeenLastCalledWith("all");
  });

  it("closes on a second press of the name, on Escape and on the place it is in, without switching", async () => {
    const user = userEvent.setup();
    const picked = vi.fn();
    render(<Project options={options} picked={picked} />);
    const title = screen.getByRole("button", { name: "Checkout assistant" });
    await user.click(title);
    await screen.findByRole("combobox");
    await user.click(title);
    await waitFor(() => expect(screen.queryByRole("combobox")).not.toBeInTheDocument());
    await user.click(title);
    await screen.findByRole("combobox");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("combobox")).not.toBeInTheDocument());
    await user.click(title);
    await user.click(await screen.findByRole("option", { name: "Checkout assistant" }));
    await waitFor(() => expect(screen.queryByRole("combobox")).not.toBeInTheDocument());
    expect(picked).not.toHaveBeenCalled();
  });

  it("holds the name's room while it loads, and says so in the list while its places do", async () => {
    const user = userEvent.setup();
    const { rerender } = render(<AppSidebar.Title>{undefined}</AppSidebar.Title>);
    expect(document.querySelector(".rounded-pill")).not.toBeNull();
    rerender(<Project picked={() => undefined} />);
    await user.click(screen.getByRole("button", { name: "Checkout assistant" }));
    expect(await screen.findByRole("listbox", { name: "Switch project" })).toHaveAttribute("aria-busy", "true");
  });
});

describe("AppSidebar's sections", () => {
  it("heads a section with its action on the same line and folds only the ones that remember it", async () => {
    const user = userEvent.setup();
    const create = vi.fn();
    const sections = (
      <>
        <AppSidebar.Section label="Gateway">
          <AppSidebar.Item href="/keys">API keys</AppSidebar.Item>
        </AppSidebar.Section>
        <AppSidebar.Section label="Projects" id="projects" action={<AppSidebarSectionAction icon={icons.add} label="Create project" onClick={create} />}>
          <AppSidebar.Item href="/a">Checkout assistant</AppSidebar.Item>
          <AppSidebar.Item href="/projects" quiet>
            All projects
          </AppSidebar.Item>
        </AppSidebar.Section>
        <AppSidebar.Section label="Recent">
          <AppSidebar.Note>Nothing opened yet</AppSidebar.Note>
        </AppSidebar.Section>
      </>
    );
    const { unmount } = render(<Console storageKey="console">{sections}</Console>);
    expect(within(nav()).getByRole("group", { name: "Gateway" })).toContainElement(within(nav()).getByRole("link", { name: "API keys" }));
    expect(within(nav()).queryByRole("button", { name: "Gateway" })).not.toBeInTheDocument();
    await user.click(within(nav()).getByRole("button", { name: "Create project" }));
    expect(create).toHaveBeenCalledOnce();
    const fold = within(nav()).getByRole("button", { name: "Projects" });
    expect(fold).toHaveAttribute("aria-expanded", "true");
    await user.click(fold);
    expect(within(nav()).queryByRole("link", { name: "Checkout assistant" })).not.toBeInTheDocument();
    unmount();
    render(<Console storageKey="console">{sections}</Console>);
    expect(within(nav()).getByRole("button", { name: "Projects" })).toHaveAttribute("aria-expanded", "false");
    expect(within(nav()).getByText("Nothing opened yet")).toBeInTheDocument();
  });

  it("opens a menu from the heading when there is more than one thing to do", async () => {
    const user = userEvent.setup();
    const chosen = vi.fn();
    render(
      <AppSidebar.Section
        label="Gateway"
        action={
          <AppSidebarSectionAction icon={icons.add} label="Create">
            <Menu.Item onClick={chosen}>Create key</Menu.Item>
          </AppSidebarSectionAction>
        }
      >
        <AppSidebar.Item href="/keys">API keys</AppSidebar.Item>
      </AppSidebar.Section>,
    );
    await user.click(screen.getByRole("button", { name: "Create" }));
    await user.click(await screen.findByRole("menuitem", { name: "Create key" }));
    expect(chosen).toHaveBeenCalledOnce();
  });

  it("names a row in full where its words say too little", () => {
    render(
      <ul>
        <AppSidebar.Item href="/settings" name="Project settings">
          Settings
        </AppSidebar.Item>
      </ul>,
    );
    expect(screen.getByRole("link", { name: "Project settings" })).toHaveTextContent(/^Settings$/);
  });

  it("fills the current page's icon and shows what stands at a row's end", () => {
    render(
      <Console>
        <AppSidebar.Section>
          <AppSidebar.Item icon={icons.overview} href="/home" active>
            Overview
          </AppSidebar.Item>
          <AppSidebar.Item icon={icons.update} href="/updates" trailing={<b>New</b>}>
            Updates
          </AppSidebar.Item>
        </AppSidebar.Section>
      </Console>,
    );
    const current = within(nav()).getByRole("link", { name: "Overview" });
    expect(current).toHaveAttribute("aria-current", "page");
    expect(current.querySelector("svg [fill=currentColor]")).not.toBeNull();
    expect(within(nav()).getByRole("link", { name: "Updates New" })).not.toHaveAttribute("aria-current");
  });

  it("fades the list only at the side where there is more", async () => {
    render(<Console />);
    const list = nav().querySelector<HTMLElement>("[data-sidebar-list]")!;
    const more = () => ["start", "end"].map((side) => list.style.getPropertyValue(`--scroll-area-overflow-y-${side}`));
    expect(more()).toEqual(["0px", "0px"]);
    Object.defineProperty(list, "scrollHeight", { configurable: true, value: 900 });
    Object.defineProperty(list, "clientHeight", { configurable: true, value: 600 });
    list.append(document.createElement("div"));
    await waitFor(() => expect(more()).toEqual(["0px", "300px"]));
    list.scrollTop = 300;
    fireEvent.scroll(list);
    expect(more()).toEqual(["300px", "0px"]);
  });

  it("brings the current row into view when it lies outside the list", () => {
    const rows = (current: string) => (
      <AppSidebar.Content data-testid="list">
        <AppSidebar.Section>
          {["overview", "settings"].map((id) => (
            <AppSidebar.Item key={id} href={`/${id}`} active={current === id}>
              {id}
            </AppSidebar.Item>
          ))}
        </AppSidebar.Section>
      </AppSidebar.Content>
    );
    const { rerender } = render(rows("overview"));
    const list = screen.getByTestId("list");
    list.getBoundingClientRect = () => ({ top: 0, bottom: 300, height: 300 }) as DOMRect;
    screen.getByRole("link", { name: "settings" }).parentElement!.getBoundingClientRect = () => ({ top: 600, bottom: 630, height: 30 }) as DOMRect;
    rerender(rows("settings"));
    expect(list.scrollTop).toBe(465);
  });

  it("marks a row that needs the person, with the words in its name and tooltip", async () => {
    const user = userEvent.setup();
    render(
      <ul>
        <AppSidebar.Item href="/limits" mark="a budget is used up">
          Limits
        </AppSidebar.Item>
        <AppSidebar.Item href="/settings" name="Project settings" mark="one thing waits">
          Settings
        </AppSidebar.Item>
      </ul>,
    );
    expect(screen.getByRole("link", { name: "Project settings: one thing waits" })).toBeInTheDocument();
    await user.hover(screen.getByRole("link", { name: "Limits: a budget is used up" }));
    expect(await screen.findByText("Limits: a budget is used up")).toBeInTheDocument();
  });

  it("opens a row's own menu from … and with a right click", async () => {
    const user = userEvent.setup();
    const pin = vi.fn();
    render(
      <ul>
        <AppSidebar.Item href="/a" menu={<Menu.Item onClick={pin}>Pin to the top</Menu.Item>}>
          Checkout assistant
        </AppSidebar.Item>
      </ul>,
    );
    await user.click(screen.getByRole("button", { name: "More for Checkout assistant" }));
    await user.click(await screen.findByRole("menuitem", { name: "Pin to the top" }));
    expect(pin).toHaveBeenCalledOnce();
    await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
    expect(fireEvent.contextMenu(screen.getByRole("link", { name: "Checkout assistant" }))).toBe(false);
    expect(await screen.findByRole("menuitem", { name: "Pin to the top" })).toBeInTheDocument();
  });

  it("filters from a field that a button and Escape empty", async () => {
    const user = userEvent.setup();
    function Settings() {
      const [query, setQuery] = useState("");
      return <AppSidebarFilter label="Search settings" value={query} onChange={(e) => setQuery(e.target.value)} onClear={() => setQuery("")} />;
    }
    render(<Settings />);
    const field = screen.getByRole("searchbox", { name: "Search settings" });
    await user.type(field, "key");
    await user.click(screen.getByRole("button", { name: "Clear search" }));
    expect(field).toHaveValue("");
    expect(field).toHaveFocus();
    await user.type(field, "log{Escape}");
    expect(field).toHaveValue("");
  });

  it("holds the rows' place while they load", () => {
    render(
      <ul>
        <AppSidebar.Loading rows={2} />
      </ul>,
    );
    expect(screen.getByRole("status", { name: "Loading navigation" }).children).toHaveLength(2);
  });
});

describe("AppSidebar in a phone's sheet", () => {
  it("shows both parts with nothing to hide, and closes the sheet once an action or a place is chosen", async () => {
    const user = userEvent.setup();
    const close = vi.fn();
    const search = vi.fn();
    const picked = vi.fn();
    render(
      <SidebarFloatingContext.Provider value>
        <SidebarSheetContext.Provider value={{ close, peek: false }}>
          <AppSidebar.Provider>
            <AppSidebar
              aria-label="Console"
              area="project"
              rail={<Rail onSearch={search} />}
              panel={() => (
                <>
                  <AppSidebar.Title
                    picker={{
                      label: "Switch project",
                      placeholder: "Search projects",
                      options: [{ value: "b", label: "Support triage" }],
                      value: "a",
                      onValueChange: picked,
                    }}
                  >
                    Checkout assistant
                  </AppSidebar.Title>
                  <AppSidebar.Content>
                    <AppSidebar.Section label="Gateway" action={<AppSidebarSectionAction icon={icons.add} label="Create key" onClick={picked} />}>
                      <AppSidebar.Item href="/keys">API keys</AppSidebar.Item>
                    </AppSidebar.Section>
                  </AppSidebar.Content>
                </>
              )}
            />
          </AppSidebar.Provider>
        </SidebarSheetContext.Provider>
      </SidebarFloatingContext.Provider>,
    );
    expect(screen.queryByRole("separator")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Search" }));
    expect(search).toHaveBeenCalledOnce();
    expect(close).toHaveBeenCalledTimes(1);
    await user.click(screen.getByRole("button", { name: "Create key" }));
    expect(close).toHaveBeenCalledTimes(2);
    await user.click(screen.getByRole("button", { name: "Checkout assistant" }));
    await user.click(await screen.findByRole("option", { name: "Support triage" }));
    expect(picked).toHaveBeenLastCalledWith("b");
    expect(close).toHaveBeenCalledTimes(3);
  });
});

describe("AppSidebar in a phone's sheet", () => {
  beforeEach(onAPhone);
  afterEach(() => vi.restoreAllMocks());
  const open = async (user: ReturnType<typeof userEvent.setup>) => {
    await user.click(document.querySelector<HTMLElement>("[data-phone-bar] button[aria-haspopup=dialog]")!);
    return screen.findByRole("dialog", { name: "Navigation" });
  };

  it("shows an area's pages with a tap, which only a page then leaves", async () => {
    const user = userEvent.setup();
    render(<Console />);
    const sheet = await open(user);
    await user.click(within(sheet).getByRole("link", { name: "Settings" }));
    expect(sheet).toHaveTextContent("Its settings");
    const analytics = within(sheet).getByRole("link", { name: "Analytics" });
    analytics.addEventListener("click", (e) => e.preventDefault());
    await user.pointer({ keys: "[TouchA>]", target: analytics });
    expect(sheet).toHaveTextContent("Its settings");
    await user.pointer({ keys: "[/TouchA]", target: analytics });
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Navigation" })).not.toBeInTheDocument());
  });

  it("keeps that area while one of its menus or its list of places is open, and hears what is chosen there", async () => {
    const user = userEvent.setup();
    const chosen = vi.fn();
    const switched = vi.fn();
    render(
      <AppSidebar.Provider>
        <AppFrame
          sidebar={
            <AppSidebar
              area="home"
              rail={<Rail />}
              panel={(area) => (
                <>
                  <AppSidebar.Title
                    picker={
                      area === "settings"
                        ? {
                            label: "Switch project",
                            placeholder: "Search projects",
                            options: [{ value: "b", label: "Support triage" }],
                            value: "a",
                            onValueChange: switched,
                          }
                        : undefined
                    }
                  >
                    {area === "settings" ? "Checkout assistant" : "Northwind Labs"}
                  </AppSidebar.Title>
                  <AppSidebar.Content>
                    <AppSidebar.Section>
                      <AppSidebar.Item href="/keys" menu={<Menu.Item onClick={chosen}>Pin to the top</Menu.Item>}>
                        API keys
                      </AppSidebar.Item>
                    </AppSidebar.Section>
                  </AppSidebar.Content>
                </>
              )}
            />
          }
        >
          <p>Page</p>
        </AppFrame>
      </AppSidebar.Provider>,
    );
    const sheet = await open(user);
    await user.pointer({ keys: "[TouchA]", target: within(sheet).getByRole("link", { name: "Settings" }) });
    await user.pointer({ keys: "[TouchA]", target: within(sheet).getByRole("button", { name: "More for API keys" }) });
    await user.pointer({ keys: "[TouchA]", target: await screen.findByRole("menuitem", { name: "Pin to the top" }) });
    expect(chosen).toHaveBeenCalledOnce();
    const again = screen.queryByRole("dialog", { name: "Navigation" }) ?? (await open(user));
    if (!within(again).queryByRole("button", { name: "Checkout assistant" }))
      await user.pointer({ keys: "[TouchA]", target: within(again).getByRole("link", { name: "Settings" }) });
    await user.pointer({ keys: "[TouchA]", target: within(again).getByRole("button", { name: "Checkout assistant" }) });
    await user.pointer({ keys: "[TouchA]", target: await screen.findByRole("option", { name: "Support triage" }) });
    expect(switched).toHaveBeenCalledWith("b");
  });
});

describe("AppSidebar's motion", () => {
  const slides: { el: Element; frames: Keyframe[] }[] = [];
  beforeEach(() => {
    slides.length = 0;
    Element.prototype.animate = function (this: Element, frames: Keyframe[] | PropertyIndexedKeyframes | null) {
      slides.push({ el: this, frames: frames as Keyframe[] });
      return { cancel: () => undefined, onfinish: null, finished: Promise.resolve() } as unknown as Animation;
    };
    Element.prototype.getAnimations = () => [];
  });
  afterEach(() => {
    delete (Element.prototype as Partial<Element>).animate;
    delete (Element.prototype as Partial<Element>).getAnimations;
  });

  it("slides the panel and the page by the panel's width after a press, and switches at once from the keyboard", async () => {
    vi.stubGlobal("requestIdleCallback", (run: () => void) => (queueMicrotask(run), 1));
    vi.stubGlobal("cancelIdleCallback", vi.fn());
    onTestFinished(() => void vi.unstubAllGlobals());
    render(<Console />);
    // The slide comes with the parts that load once the page is idle.
    await act(async () => {});
    await act(() => lazyModulesSettled());
    act(() => void fireEvent.click(within(nav()).getByRole("button", { name: "Collapse sidebar" }), { detail: 1 }));
    const page = document.querySelector("[data-sidebar-follows]");
    expect(slides.map((s) => [s.el === page ? "page" : "panel", s.frames[0]!.transform, s.frames[1]!.transform])).toEqual([
      ["page", "translateX(248px)", "translateX(0)"],
      ["panel", "translateX(0px)", "translateX(-248px)"],
    ]);
    slides.length = 0;
    fireEvent.keyDown(window, { key: "[" });
    expect(slides).toEqual([]);
  });
});

it("lets another area's pages arrive while the first ones are simply there", () => {
  const app = (area: string) => (
    <AppSidebar.Provider>
      <AppSidebar area={area} rail={<Rail />} panel={(shown) => <p>{shown}</p>} />
    </AppSidebar.Provider>
  );
  const { rerender } = render(app("home"));
  expect(screen.getByText("home").parentElement).not.toHaveClass("area-over");
  rerender(app("settings"));
  expect(screen.getByText("settings").parentElement).toHaveClass("area-over");
  expect(screen.queryByText("home"), "nothing stays where nothing moves").not.toBeInTheDocument();
});

/** Says that pages fade in, as a browser does, until the function it gives back is called. */
function fading(): () => void {
  let done = () => {};
  const finished = new Promise<void>((resolve) => (done = resolve));
  const animated = Object.getOwnPropertyDescriptor(Element.prototype, "getAnimations");
  Object.defineProperty(Element.prototype, "getAnimations", {
    configurable: true,
    value(this: Element) {
      return this.classList.contains("area-over") ? [{ finished }] : [];
    },
  });
  onTestFinished(() => {
    if (animated) Object.defineProperty(Element.prototype, "getAnimations", animated);
    else Reflect.deleteProperty(Element.prototype, "getAnimations");
  });
  return () => done();
}

it("keeps the pages before under the next ones until those have faded in, as they were seen and out of reach", async () => {
  const done = fading();
  const app = (area: string, page: string) => (
    <AppSidebar.Provider>
      <AppSidebar
        area={area}
        rail={<Rail />}
        panel={(shown) => (
          <AppSidebar.Content>
            <p id={`${shown}-id`}>{`${shown} on ${page}`}</p>
          </AppSidebar.Content>
        )}
      />
    </AppSidebar.Provider>
  );
  const { rerender } = render(app("home", "home"));
  screen.getByText("home on home").parentElement!.scrollTop = 40;
  rerender(app("project", "project"));
  const old = screen.getByText("home on home");
  const copy = old.closest("[inert]") as HTMLElement;
  expect(document.querySelectorAll("[data-sidebar-panel] [inert]"), "one picture, of the pages before").toHaveLength(1);
  expect(copy).toHaveAttribute("aria-hidden", "true");
  expect(copy).toHaveClass("-z-10", "absolute");
  expect(old.parentElement!.scrollTop).toBe(40);
  expect(document.getElementById("home-id")).toBeNull();
  const panel = document.querySelector("[data-sidebar-panel]")!;
  expect(panel.querySelector("[data-sidebar-list]"), "the new ones come first").toContainElement(screen.getByText("project on project"));
  done();
  await waitFor(() => expect(screen.queryByText("home on home")).not.toBeInTheDocument());
  expect(screen.getByText("project on project")).toBeInTheDocument();
});

it("takes no picture of an area for itself where React runs each effect twice, as in development", () => {
  fading();
  const app = (area: string) => (
    <StrictMode>
      <AppSidebar.Provider>
        <AppSidebar area={area} rail={<Rail />} panel={(shown) => <p>{shown}</p>} />
      </AppSidebar.Provider>
    </StrictMode>
  );
  const { rerender } = render(app("home"));
  rerender(app("settings"));
  expect(screen.getAllByText("settings")).toHaveLength(1);
});

it("never keeps two pictures when the area changes again before the fade is over, nor one of rows that were still loading", async () => {
  const done = fading();
  const app = (area: string) => (
    <AppSidebar.Provider>
      <AppSidebar
        area={area}
        rail={<Rail />}
        panel={(shown) => <AppSidebar.Content>{shown === "loading" ? <AppSidebar.Loading rows={2} /> : <p>{shown}</p>}</AppSidebar.Content>}
      />
    </AppSidebar.Provider>
  );
  const { rerender } = render(app("home"));
  const pictures = () => [...document.querySelectorAll("[data-sidebar-panel] [inert]")].map((picture) => picture.textContent);
  rerender(app("project"));
  expect(pictures()).toEqual(["home"]);
  rerender(app("settings"));
  expect(pictures()).toEqual(["project"]);
  rerender(app("home"));
  expect(pictures(), "back at once").toEqual(["settings"]);
  rerender(app("loading"));
  expect(pictures()).toEqual(["home"]);
  rerender(app("project"));
  expect(pictures(), "bars aren't kept").toEqual([]);
  done();
  await act(() => Promise.resolve());
  expect(screen.getByText("project")).toBeInTheDocument();
});

it("gives each part's element to its ref", () => {
  const refs = {
    root: createRef<HTMLElement>(),
    rail: createRef<HTMLDivElement>(),
    area: createRef<HTMLElement>(),
    place: createRef<HTMLButtonElement>(),
    title: createRef<HTMLDivElement>(),
    content: createRef<HTMLDivElement>(),
    section: createRef<HTMLDivElement>(),
    item: createRef<HTMLAnchorElement>(),
  };
  render(
    <AppSidebar
      ref={refs.root}
      area="home"
      rail={
        <AppSidebar.Rail ref={refs.rail}>
          <AppSidebar.RailItem ref={refs.area} icon={icons.home} label="Home" href="/" />
          <AppSidebar.RailSwitcher ref={refs.place} avatar={null} label="Northwind Labs">
            {null}
          </AppSidebar.RailSwitcher>
        </AppSidebar.Rail>
      }
      panel={() => (
        <>
          {" "}
          <AppSidebar.Title ref={refs.title}>Northwind Labs</AppSidebar.Title>
          <AppSidebar.Content ref={refs.content}>
            <AppSidebar.Section ref={refs.section}>
              <AppSidebar.Item ref={refs.item} href="/">
                Overview
              </AppSidebar.Item>
            </AppSidebar.Section>
          </AppSidebar.Content>
        </>
      )}
    />,
  );
  expect(refs.root.current).toBe(screen.getByRole("navigation"));
  expect(refs.area.current).toBe(screen.getByRole("link", { name: "Home" }));
  expect(refs.place.current).toBe(screen.getByRole("button", { name: "Northwind Labs" }));
  expect(refs.item.current).toBe(screen.getByRole("link", { name: "Overview" }));
  for (const ref of [refs.rail, refs.title, refs.content, refs.section]) expect(ref.current).toBeInstanceOf(HTMLDivElement);
});

it("reads a switcher's name once, whatever initials its picture consists of, and then what it is for", () => {
  render(
    <AppSidebar.Provider>
      <AppSidebar.RailSwitcher avatar={<span aria-hidden>AO</span>} label="Ada Okafor" aria-label="Account and sign out">
        <Menu.Item>Sign out</Menu.Item>
      </AppSidebar.RailSwitcher>
    </AppSidebar.Provider>,
  );
  const button = screen.getByRole("button", { name: "Ada Okafor" });
  expect(button).toHaveAccessibleDescription("Account and sign out");
});
