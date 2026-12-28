import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Sidebar } from "./sidebar.js";
import { useSidebar } from "./sidebar-state.js";
import { SidebarSheetContext } from "./sidebar-context.js";
import { icons } from "../../icons/vocabulary.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";

await import("../tooltip/tooltip-root.js");

function State() {
  const { collapsed, rail, width } = useSidebar();
  return <output>{`${collapsed ? "collapsed" : "expanded"} ${rail ? "rail" : "full"} ${width}`}</output>;
}

const edge = () => screen.getByRole("separator", { name: "Resize sidebar; press Enter to collapse" });

afterEach(() => localStorage.clear());

describe("Sidebar resizing", () => {
  it("resizes with the arrows within its limits and remembers the width", () => {
    const { unmount } = render(
      <Sidebar.Provider storageKey="console">
        <Sidebar>
          <Sidebar.Content />
        </Sidebar>
        <State />
      </Sidebar.Provider>,
    );
    fireEvent.keyDown(edge(), { key: "ArrowRight" });
    expect(edge()).toHaveAttribute("aria-valuenow", "256");
    for (let i = 0; i < 10; i++) fireEvent.keyDown(edge(), { key: "ArrowRight" });
    expect(edge()).toHaveAttribute("aria-valuenow", "280");
    for (let i = 0; i < 20; i++) fireEvent.keyDown(edge(), { key: "ArrowLeft" });
    expect(edge()).toHaveAttribute("aria-valuenow", "232");
    unmount();
    render(
      <Sidebar.Provider storageKey="console">
        <State />
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("status")).toHaveTextContent("expanded full 232");
  });

  it("drags to resize, and a click without a drag collapses", () => {
    render(
      <Sidebar.Provider>
        <Sidebar>
          <Sidebar.Content />
        </Sidebar>
        <State />
      </Sidebar.Provider>,
    );
    vi.useFakeTimers();
    fireEvent.pointerEnter(edge(), { clientY: 120 });
    expect(screen.queryByText("Drag")).toBeNull();
    act(() => vi.advanceTimersByTime(500));
    vi.useRealTimers();
    expect(screen.getByText("Drag")).toHaveClass("font-semibold");
    fireEvent.pointerLeave(edge());
    expect(screen.queryByText("Drag")).toBeNull();
    fireEvent.pointerDown(edge(), { clientX: 248 });
    act(() => edge().dispatchEvent(new PointerEvent("pointermove", { clientX: 250 })));
    expect(document.body.style.cursor).toBe("");
    act(() => edge().dispatchEvent(new PointerEvent("pointermove", { clientX: 270 })));
    expect(document.body.style.cursor).toBe("col-resize");
    act(() => edge().dispatchEvent(new PointerEvent("pointerup")));
    expect(screen.getByRole("status")).toHaveTextContent("expanded full 270");
    expect(document.body.style.cursor).toBe("");
    fireEvent.pointerDown(edge(), { clientX: 270 });
    act(() => edge().dispatchEvent(new PointerEvent("pointerup")));
    expect(screen.getByRole("status")).toHaveTextContent("collapsed");
  });

  it("follows the pointer by itself while dragging, and tells the app and storage the width once, when the drag ends", () => {
    render(
      <Sidebar.Provider storageKey="console">
        <Sidebar>
          <Sidebar.Content />
        </Sidebar>
        <State />
      </Sidebar.Provider>,
    );
    const column = screen.getByRole("navigation").closest(".sidebar-motion");
    fireEvent.pointerDown(edge(), { clientX: 248 });
    act(() => {
      edge().dispatchEvent(new PointerEvent("pointermove", { clientX: 252 }));
      edge().dispatchEvent(new PointerEvent("pointermove", { clientX: 264 }));
    });
    expect(column).toHaveStyle({ width: "264px" });
    expect(screen.getByRole("navigation")).toHaveStyle({ "--k-sidebar-width": "264px" });
    expect(screen.getByRole("status")).toHaveTextContent("expanded full 248");
    expect(localStorage.getItem("kaeso:console:width")).toBeNull();
    act(() => edge().dispatchEvent(new PointerEvent("pointerup")));
    expect(screen.getByRole("status")).toHaveTextContent("expanded full 264");
    expect(column).toHaveStyle({ width: "264px" });
    expect(localStorage.getItem("kaeso:console:width")).toBe("264");
  });

  it("ends a drag the browser cancels without collapsing, and ignores other buttons", () => {
    render(
      <Sidebar.Provider>
        <Sidebar>
          <Sidebar.Content />
        </Sidebar>
        <State />
      </Sidebar.Provider>,
    );
    fireEvent.pointerDown(edge(), { clientX: 248, pointerId: 1 });
    act(() => {
      edge().dispatchEvent(new PointerEvent("pointermove", { clientX: 262, pointerId: 1 }));
      edge().dispatchEvent(new PointerEvent("pointercancel", { pointerId: 1 }));
      edge().dispatchEvent(new PointerEvent("pointermove", { clientX: 276, pointerId: 1 }));
      edge().dispatchEvent(new PointerEvent("pointerup", { pointerId: 1 }));
    });
    expect(screen.getByRole("status")).toHaveTextContent("expanded full 262");
    expect(document.body.style.cursor).toBe("");
    expect(document.body.style.userSelect).toBe("");
    fireEvent.pointerDown(edge(), { clientX: 262, button: 2 });
    expect(document.body.style.cursor).toBe("");
    act(() => edge().dispatchEvent(new PointerEvent("pointerup")));
    expect(screen.getByRole("status")).toHaveTextContent("expanded full 262");
  });

  it("lets go of the page when it unmounts mid-drag", () => {
    const { unmount } = render(
      <Sidebar.Provider>
        <Sidebar>
          <Sidebar.Content />
        </Sidebar>
      </Sidebar.Provider>,
    );
    fireEvent.pointerDown(edge(), { clientX: 248 });
    act(() => edge().dispatchEvent(new PointerEvent("pointermove", { clientX: 260 })));
    expect(document.body.style.cursor).toBe("col-resize");
    unmount();
    expect(document.body.style.cursor).toBe("");
    expect(document.body.style.userSelect).toBe("");
  });

  it("keeps a stored width within its limits", () => {
    localStorage.setItem("kaeso:console:width", "400");
    render(
      <Sidebar.Provider storageKey="console">
        <Sidebar aria-label={undefined}>
          <Sidebar.Content />
        </Sidebar>
      </Sidebar.Provider>,
    );
    expect(edge()).toHaveAttribute("aria-valuenow", "280");
    expect(edge()).toHaveAttribute("aria-valuemax", "280");
    expect(screen.getByRole("navigation", { name: "Main" })).toBeInTheDocument();
  });

  it("switches to the rail, where items are named by tooltips and groups lose their caption", async () => {
    render(
      <Sidebar.Provider defaultRail>
        <Sidebar>
          <Sidebar.Brand href="/">
            <Sidebar.RailToggle />
          </Sidebar.Brand>
          <Sidebar.Content>
            <Sidebar.Group label="Project">
              <Sidebar.Item icon={icons.key} href="/keys" shortcut={["g", "k"]} count={3}>
                API keys
              </Sidebar.Item>
            </Sidebar.Group>
          </Sidebar.Content>
        </Sidebar>
        <State />
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("link", { name: "API keys" })).not.toHaveAttribute("aria-label");
    expect(screen.queryByText("Project")).toBeNull();
    expect(screen.queryByText("3")).toBeNull();
    expect(screen.queryByRole("separator")).toBeNull();
    expect(screen.getByRole("button", { name: "Icons only" })).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(screen.getByRole("button", { name: "Icons only" }));
    expect(screen.getByRole("status")).toHaveTextContent("expanded full");
    expect(screen.getByRole("button", { name: "Icons only" })).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByText("Project")).toBeInTheDocument();
  });
});

describe("Sidebar toggles", () => {
  it("offers [ only on the toggle that [ performs", async () => {
    const user = userEvent.setup();
    render(
      <Sidebar.Provider defaultRail>
        <Sidebar.RailToggle />
        <Sidebar.CollapseToggle />
        <State />
      </Sidebar.Provider>,
    );
    const tip = (name: string) => [...document.querySelectorAll("[data-side]")].find((el) => el.textContent?.startsWith(name));
    await act(() => lazyModulesSettled());
    await user.tab();
    expect(screen.getByRole("button", { name: "Icons only", pressed: true })).toHaveFocus();
    expect(tip("Icons only")).toHaveAttribute("data-open");
    expect(tip("Icons only")).toHaveTextContent(/^Icons only$/);
    await user.tab();
    expect(tip("Collapse sidebar")).toHaveAttribute("data-open");
    expect(tip("Collapse sidebar")).toHaveTextContent("[");
    fireEvent.keyDown(window, { key: "[" });
    expect(screen.getByRole("status")).toHaveTextContent("collapsed rail");
  });
});

describe("Sidebar parts", () => {
  it("collapses a group, remembering it by id", async () => {
    render(
      <Sidebar.Provider storageKey="console">
        <Sidebar.Group label="Settings" id="settings">
          <Sidebar.Item onClick={() => undefined} depth={1} trailing={<span>new</span>} leading={<span>L</span>} data-force="hover">
            Members
          </Sidebar.Item>
        </Sidebar.Group>
        <Sidebar.Group label="Plain" collapsible={false}>
          <Sidebar.Item>Usage</Sidebar.Item>
        </Sidebar.Group>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("button", { name: /Members/ })).toHaveAttribute("data-force", "hover");
    await userEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(localStorage.getItem("kaeso:console:group:settings")).toBe("false");
    expect(screen.getByText("Plain")).toBeInTheDocument();
  });

  it("toggles collapse, keeps a peeking sheet open, and closes a sheet", async () => {
    let closed = 0;
    const { rerender } = render(
      <Sidebar.Provider>
        <Sidebar.CollapseToggle />
        <State />
      </Sidebar.Provider>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Collapse sidebar" }));
    expect(screen.getByRole("button", { name: "Expand sidebar" })).toHaveAttribute("aria-expanded", "false");
    rerender(
      <Sidebar.Provider>
        <SidebarSheetContext.Provider value={{ close: () => (closed += 1), peek: false }}>
          <Sidebar.CollapseToggle />
        </SidebarSheetContext.Provider>
      </Sidebar.Provider>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Close navigation" }));
    expect(closed).toBe(1);
    rerender(
      <Sidebar.Provider>
        <SidebarSheetContext.Provider value={{ close: () => (closed += 1), peek: true }}>
          <Sidebar.CollapseToggle />
        </SidebarSheetContext.Provider>
        <State />
      </Sidebar.Provider>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Keep sidebar open" }));
    expect(screen.getByRole("status")).toHaveTextContent("expanded");
  });
  it("closes the phone's navigation when an action at the foot is pressed, and keeps a peeking sidebar", () => {
    let closed = 0;
    const view = render(
      <Sidebar.Provider shortcut={false}>
        <SidebarSheetContext.Provider value={{ close: () => (closed += 1), peek: false }}>
          <Sidebar.Action icon={icons.search} label="Search" />
        </SidebarSheetContext.Provider>
      </Sidebar.Provider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Search" }));
    expect(closed).toBe(1);
    view.unmount();
    render(
      <Sidebar.Provider shortcut={false}>
        <SidebarSheetContext.Provider value={{ close: () => (closed += 1), peek: true }}>
          <Sidebar.Action icon={icons.search} label="Search" />
        </SidebarSheetContext.Provider>
      </Sidebar.Provider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Search" }));
    expect(closed).toBe(1);
  });

  it("shows a back link, a loading state and a brand without a link", () => {
    render(
      <Sidebar.Provider>
        <Sidebar.Brand label="Kaeso" />
        <Sidebar.BackLink href="/" />
        <Sidebar.BackLink href="/org">Back to Northwind</Sidebar.BackLink>
        <Sidebar.Loading rows={2} />
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("link", { name: "Back to app" })).toHaveAttribute("href", "/");
    expect(screen.getByRole("link", { name: "Back to Northwind" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Back to app" })).toHaveClass("w-full");
    expect(document.querySelectorAll("[aria-busy] > div")).toHaveLength(2);
    expect(screen.getByRole("img", { name: "Kaeso" })).toBeInTheDocument();
  });

  it("lets a back link in the brand row run to the row's buttons, as the items under it do", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Settings" resizable={false}>
          <Sidebar.Brand lead={<Sidebar.BackLink href="/">Back to app</Sidebar.BackLink>}>
            <Sidebar.CollapseToggle />
          </Sidebar.Brand>
        </Sidebar>
      </Sidebar.Provider>,
    );
    const link = screen.getByRole("link", { name: "Back to app" });
    expect(link).toHaveClass("w-full", "min-w-0");
    expect(link.parentElement).toHaveClass("flex-1");
    expect(screen.getByText("Back to app")).toHaveClass("truncate");
  });

  it("gives defaults outside a provider", () => {
    render(<State />);
    expect(screen.getByRole("status")).toHaveTextContent("expanded full 248");
  });
});

describe("Sidebar focus", () => {
  it("hands focus to the expand control when it collapses with focus inside", async () => {
    render(
      <Sidebar.Provider>
        <Sidebar>
          <Sidebar.Content>
            <Sidebar.Group>
              <Sidebar.Item href="/logs">Request logs</Sidebar.Item>
            </Sidebar.Group>
          </Sidebar.Content>
        </Sidebar>
        <button data-sidebar-expand="">Expand sidebar</button>
      </Sidebar.Provider>,
    );
    screen.getByRole("link", { name: "Request logs" }).focus();
    fireEvent.keyDown(window, { key: "[" });
    await waitFor(() => expect(screen.getByRole("button", { name: "Expand sidebar" })).toHaveFocus());
  });

  it("leaves focus alone when it was elsewhere", async () => {
    render(
      <Sidebar.Provider>
        <Sidebar>
          <Sidebar.Content />
        </Sidebar>
        <input aria-label="Search" />
        <button data-sidebar-expand="">Expand sidebar</button>
      </Sidebar.Provider>,
    );
    const outside = screen.getByRole("button", { name: "Expand sidebar" });
    document.body.focus();
    fireEvent.keyDown(window, { key: "[" });
    await new Promise((r) => requestAnimationFrame(r));
    expect(outside).not.toHaveFocus();
  });
});

describe("The [ shortcut", () => {
  const setup = (shortcut = true) =>
    render(
      <Sidebar.Provider shortcut={shortcut}>
        <Sidebar.CollapseToggle />
        <div contentEditable suppressContentEditableWarning>
          Notes
        </div>
        <div role="textbox" tabIndex={0}>
          Prompt
        </div>
        <State />
      </Sidebar.Provider>,
    );

  it("leaves typing alone: content-editable text, textbox widgets, repeats and handled keys", () => {
    setup();
    fireEvent.keyDown(screen.getByText("Notes"), { key: "[" });
    fireEvent.keyDown(screen.getByRole("textbox"), { key: "[" });
    fireEvent.keyDown(window, { key: "[", repeat: true });
    const handled = new KeyboardEvent("keydown", { key: "[", cancelable: true });
    handled.preventDefault();
    act(() => void window.dispatchEvent(handled));
    expect(screen.getByRole("status")).toHaveTextContent("expanded");
  });

  it("works where [ needs Option or AltGr, and never under Command or Control alone", () => {
    setup();
    fireEvent.keyDown(window, { key: "[", metaKey: true });
    fireEvent.keyDown(window, { key: "[", ctrlKey: true });
    expect(screen.getByRole("status")).toHaveTextContent("expanded");
    fireEvent.keyDown(window, { key: "[", altKey: true });
    expect(screen.getByRole("status")).toHaveTextContent("collapsed");
    fireEvent.keyDown(window, { key: "[", altKey: true, ctrlKey: true });
    expect(screen.getByRole("status")).toHaveTextContent("expanded");
  });

  it("does nothing while a modal dialog is open or on a narrow screen", () => {
    setup();
    const dialog = document.createElement("div");
    dialog.setAttribute("aria-modal", "true");
    document.body.append(dialog);
    fireEvent.keyDown(window, { key: "[" });
    expect(screen.getByRole("status")).toHaveTextContent("expanded");
    dialog.remove();
    const narrow = vi.spyOn(window, "matchMedia").mockReturnValue({ matches: false } as MediaQueryList);
    fireEvent.keyDown(window, { key: "[" });
    expect(screen.getByRole("status")).toHaveTextContent("expanded");
    narrow.mockRestore();
  });

  it("doesn't promise [ on the toggle's tooltip when the shortcut is off", async () => {
    const user = userEvent.setup();
    setup(false);
    await act(() => lazyModulesSettled());
    await user.tab();
    const tip = [...document.querySelectorAll("[data-side]")].find((el) => el.textContent?.startsWith("Collapse sidebar"));
    expect(tip).toHaveTextContent(/^Collapse sidebar$/);
  });
});

describe("Sidebar's switcher with a long name", () => {
  const cutOff = (...texts: string[]) =>
    vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockImplementation(function (this: HTMLElement) {
      return texts.includes(this.textContent ?? "") ? 400 : 0;
    });
  const tip = () => document.querySelector("[data-side]");

  afterEach(() => vi.restoreAllMocks());

  function head(label: string, caption?: string) {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Brand
            lead={
              <Sidebar.Switcher avatar={null} label={label} {...(caption ? { caption } : {})} side="bottom">
                <span />
              </Sidebar.Switcher>
            }
          />
        </Sidebar>
      </Sidebar.Provider>,
    );
  }

  it("shows the whole name on hover when the sidebar cuts it off", async () => {
    const user = userEvent.setup();
    cutOff("Northwind Labs Europe research and development");
    head("Northwind Labs Europe research and development");
    await act(() => lazyModulesSettled());
    await user.hover(screen.getByText("Northwind Labs Europe research and development"));
    await waitFor(() => expect(tip()).toHaveTextContent(/^Northwind Labs Europe research and development$/));
  });

  it("shows the project and its organization when either is cut off", async () => {
    const user = userEvent.setup();
    cutOff("Northwind Labs Europe research and development");
    head("Checkout assistant", "Northwind Labs Europe research and development");
    await act(() => lazyModulesSettled());
    const button = screen.getByRole("button", { name: "Checkout assistant Northwind Labs Europe research and development" });
    await user.hover(within(button).getByText("Checkout assistant"));
    await waitFor(() => expect(tip()).toHaveTextContent(/^Checkout assistantNorthwind Labs Europe research and development$/));
    expect(button).toHaveAccessibleDescription("Switch or open settings");
  });

  it("mounts no tooltip over a name that fits", async () => {
    cutOff();
    head("Northwind Labs", "Checkout");
    await act(() => lazyModulesSettled());
    expect(document.querySelectorAll("[data-base-ui-tooltip-trigger]")).toHaveLength(0);
  });
});

describe("Sidebar's resize edge by keyboard", () => {
  it("jumps to the narrowest and widest with Home and End and reads the width in pixels", () => {
    render(
      <Sidebar.Provider>
        <Sidebar>
          <Sidebar.Content />
        </Sidebar>
        <State />
      </Sidebar.Provider>,
    );
    expect(edge()).toHaveAttribute("aria-valuetext", "248 px");
    fireEvent.keyDown(edge(), { key: "Home" });
    expect(edge()).toHaveAttribute("aria-valuetext", "232 px");
    fireEvent.keyDown(edge(), { key: "End" });
    expect(screen.getByRole("status")).toHaveTextContent("expanded full 280");
  });
});

describe("Sidebar groups and loading", () => {
  it("names a static group by its label, and announces loading", () => {
    render(
      <Sidebar.Provider>
        <Sidebar.Group label="Organization" collapsible={false}>
          <Sidebar.Item href="/members">Members</Sidebar.Item>
        </Sidebar.Group>
        <Sidebar.Group>
          <Sidebar.Item href="/usage">Usage</Sidebar.Item>
        </Sidebar.Group>
        <Sidebar.Loading />
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("group", { name: "Organization" })).toBeInTheDocument();
    expect(screen.getAllByRole("group")).toHaveLength(1);
    expect(screen.getByRole("status", { name: "Loading navigation" })).toHaveAttribute("aria-busy", "true");
  });

  it("folds a group by its heading, a row like the pages with its chevron at the end, and closed groups stand as one list", async () => {
    render(
      <Sidebar.Provider>
        <Sidebar.Group label="Settings">
          <Sidebar.Item href="/general">General</Sidebar.Item>
        </Sidebar.Group>
      </Sidebar.Provider>,
    );
    const trigger = screen.getByRole("button", { name: "Settings" });
    const group = screen.getByRole("group", { name: "Settings" });
    const row = screen.getByRole("link", { name: "General" });
    for (const shared of ["h-30", "coarse:h-36", "rounded-sidebar", "px-8", "text-body", "focus-ring-inset"]) {
      expect(trigger).toHaveClass(shared);
      expect(row).toHaveClass(shared);
    }
    expect(trigger.lastElementChild?.tagName).toBe("svg");
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    expect(document.getElementById(trigger.getAttribute("aria-controls")!)).toContainElement(row);
    expect(group).not.toHaveClass("not-last:-mb-18");
    await userEvent.click(trigger);
    expect(trigger).toHaveAttribute("aria-expanded", "false");
    expect(row).not.toBeInTheDocument();
    expect(group).toHaveClass("not-last:-mb-18");
  });
});
