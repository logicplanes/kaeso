import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { icons } from "../../icons/vocabulary.js";
import { TooltipProvider } from "../tooltip/tooltip-provider.js";
import { planWindowTabs, WINDOW_TAB_MAX, WINDOW_TAB_MIN } from "./plan.js";
import { WindowTabs, type WindowTab } from "./window-tabs.js";

const PAGES: WindowTab[] = [
  { id: "overview", title: "Overview", icon: icons.overview },
  { id: "logs", title: "Request logs", icon: icons.requestLog },
  { id: "keys", title: "API keys", icon: icons.key },
];

let room = 1000;
beforeEach(() => {
  room = 1000;
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function (this: HTMLElement) {
    return this.hasAttribute("data-window-tabs") ? room : 0;
  });
});
afterEach(() => vi.restoreAllMocks());

function Row({ initial = PAGES, start = "overview", ...props }: { initial?: WindowTab[]; start?: string } & Partial<Parameters<typeof WindowTabs>[0]>) {
  const [tabs, setTabs] = useState(initial);
  const [current, setCurrent] = useState(start);
  return (
    <TooltipProvider>
      <WindowTabs
        tabs={tabs}
        current={current}
        onSelect={setCurrent}
        onClose={(id) => setTabs((all) => all.filter((t) => t.id !== id))}
        onNew={() => setTabs((all) => [...all, { id: `new-${all.length}`, title: "Overview" }])}
        onMove={(id, to) =>
          setTabs((all) => {
            const rest = all.filter((t) => t.id !== id);
            rest.splice(
              to,
              0,
              all.find((t) => t.id === id)!,
            );
            return rest;
          })
        }
        {...props}
      />
    </TooltipProvider>
  );
}

const widths = () => [...document.querySelectorAll<HTMLElement>("[data-window-tab]")].map((el) => el.style.width);

describe("planWindowTabs", () => {
  it("shares the room equally, + right after, between 140 and 220 each", () => {
    expect(planWindowTabs(3, 0, 1000)).toEqual({ shown: [0, 1, 2], width: 220, overflow: false });
    expect(planWindowTabs(5, 0, 800)).toEqual({ shown: [0, 1, 2, 3, 4], width: 150, overflow: false });
    expect(planWindowTabs(1, 0, 1000).width).toBe(WINDOW_TAB_MAX);
  });

  it("puts the tabs that would be narrower than 140 into the menu and keeps the one in front in the row", () => {
    const plan = planWindowTabs(12, 10, 800);
    expect(plan.overflow).toBe(true);
    expect(plan.shown).toContain(10);
    expect(plan.width).toBeGreaterThanOrEqual(WINDOW_TAB_MIN);
    expect(plan.shown.length * (plan.width + 4) + 2 * 32).toBeLessThanOrEqual(800 + 4);
    expect(planWindowTabs(12, 0, 800).shown[0]).toBe(0);
  });

  it("shows only the tab in front in a compact row, the menu holding the others", () => {
    expect(planWindowTabs(4, 2, 300, true)).toEqual({ shown: [2], width: 220, overflow: true });
    expect(planWindowTabs(1, 0, 300, true)).toEqual({ shown: [0], width: 220, overflow: false });
    expect(planWindowTabs(3, 0, 0)).toEqual({ shown: [], width: 0, overflow: false });
  });
});

describe("WindowTabs", () => {
  it("shows the tabs as a tab list, the one in front selected, every tab as wide as the others", () => {
    render(<Row />);
    const list = screen.getByRole("tablist", { name: "Tabs" });
    const tabs = within(list).getAllByRole("tab");
    expect(tabs.map((t) => t.textContent)).toEqual(["Overview", "Request logs", "API keys"]);
    expect(tabs.map((t) => t.getAttribute("aria-selected"))).toEqual(["true", "false", "false"]);
    expect(tabs.map((t) => t.tabIndex)).toEqual([0, -1, -1]);
    expect(widths()).toEqual(["220px", "220px", "220px"]);
    expect(screen.getByRole("button", { name: "New tab" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "All tabs" })).not.toBeInTheDocument();
  });

  it("brings a tab forward on press, before the button comes up", () => {
    render(<Row />);
    fireEvent.pointerDown(screen.getByRole("tab", { name: "API keys" }), { button: 0, pointerId: 1, clientX: 500 });
    expect(screen.getByRole("tab", { name: "API keys" })).toHaveAttribute("aria-selected", "true");
  });

  it("marks where each tab starts with a hairline that assistive technology skips", () => {
    render(<Row />);
    const lines = [...document.querySelectorAll("[data-window-tab]")].map((tab) => tab.querySelector(":scope > [data-window-tab-separator]"));
    expect(lines).toHaveLength(3);
    for (const line of lines) expect(line).toHaveAttribute("aria-hidden", "true");
    expect(screen.getAllByRole("tab")).toHaveLength(3);
  });

  it("closes a tab with its × or a middle click", async () => {
    render(<Row />);
    expect(within(screen.getByRole("tablist")).queryAllByRole("button")).toEqual([]);
    const logs = screen.getByRole("tab", { name: "Request logs" }).closest<HTMLElement>("[data-window-tab]")!;
    await userEvent.click(within(logs).getByLabelText("Close tab"));
    await waitFor(() => expect(screen.queryByRole("tab", { name: "Request logs" })).not.toBeInTheDocument());
    fireEvent(screen.getByRole("tab", { name: "API keys" }), new MouseEvent("auxclick", { bubbles: true, button: 1 }));
    await waitFor(() => expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["Overview"]));
  });

  it("moves between the tabs with the arrow keys, Home and End", async () => {
    render(<Row />);
    screen.getByRole("tab", { name: "Overview" }).focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("tab", { name: "Request logs" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("tab", { name: "Request logs" })).toHaveFocus();
    await userEvent.keyboard("{End}");
    expect(screen.getByRole("tab", { name: "API keys" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("tab", { name: "Overview" })).toHaveAttribute("aria-selected", "true");
    await userEvent.keyboard("{ArrowLeft}{Home}");
    expect(screen.getByRole("tab", { name: "Overview" })).toHaveFocus();
  });

  it("lists every tab in the menu when they don't fit, the one in front checked", async () => {
    room = 600;
    const many = Array.from({ length: 6 }, (_, i) => ({ id: `p${i}`, title: `Page ${i + 1}` }));
    render(<Row initial={many} start="p5" />);
    const shown = screen.getAllByRole("tab");
    expect(shown.length).toBeLessThan(6);
    expect(screen.getByRole("tab", { name: "Page 6" })).toHaveAttribute("aria-selected", "true");
    expect(new Set(widths()).size).toBe(1);
    await userEvent.click(screen.getByRole("button", { name: "All tabs" }));
    const items = await screen.findAllByRole("menuitemradio");
    expect(items.map((i) => i.textContent)).toEqual(many.map((p) => p.title));
    expect(items[5]).toHaveAttribute("aria-checked", "true");
    await userEvent.click(items[0]!);
    expect(screen.getByRole("tab", { name: "Page 1" })).toHaveAttribute("aria-selected", "true");
  });

  it("shows only the tab in front in a compact row", () => {
    render(<Row layout="compact" start="logs" />);
    expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["Request logs"]);
    expect(screen.getByRole("button", { name: "All tabs" })).toBeInTheDocument();
  });

  it("offers a tab's actions on a right-click", async () => {
    const closeOthers = vi.fn();
    const duplicate = vi.fn();
    const copy = vi.fn();
    render(<Row onCloseOthers={closeOthers} onDuplicate={duplicate} onCopyLink={copy} />);
    fireEvent.contextMenu(screen.getByRole("tab", { name: "API keys" }));
    const menu = await screen.findByRole("menu");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent),
    ).toEqual(["Close tab", "Close other tabs", "Duplicate tab", "Copy link"]);
    await userEvent.click(within(menu).getByRole("menuitem", { name: "Copy link" }));
    expect(copy).toHaveBeenCalledWith("keys");
  });

  it("reorders the row when a tab is dragged, the others giving way", () => {
    render(<Row />);
    const logs = screen.getByRole("tab", { name: "Request logs" });
    logs.setPointerCapture = () => undefined;
    fireEvent.pointerDown(logs, { button: 0, pointerId: 1, clientX: 300 });
    fireEvent.pointerMove(logs, { pointerId: 1, clientX: 530 });
    const keys = screen.getByRole("tab", { name: "API keys" }).closest<HTMLElement>("[data-window-tab]")!;
    expect(keys.style.transform).toBe("translateX(-224px)");
    expect(logs.closest("[data-window-tab]")).toHaveAttribute("data-dragging");
    fireEvent.pointerUp(logs, { pointerId: 1, clientX: 530 });
    expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["Overview", "API keys", "Request logs"]);
  });

  it("marks every control on the band, so a desktop app can make them as tall as its own buttons", () => {
    room = 300;
    render(<Row initial={[...PAGES, ...PAGES.map((p) => ({ ...p, id: `${p.id}-2` }))]} />);
    const marked = [...document.querySelectorAll("button[data-window-control]")];
    expect(marked).toEqual(
      expect.arrayContaining([
        ...screen.getAllByRole("tab"),
        screen.getByRole("button", { name: "New tab" }),
        screen.getByRole("button", { name: "All tabs" }),
      ]),
    );
    expect(marked).not.toContain(screen.getAllByLabelText("Close tab")[0]);
    for (const tab of document.querySelectorAll("[data-window-tab]")) expect(tab).toHaveAttribute("data-window-control");
  });

  it("forces a state on every tab, for the showcase's states", () => {
    render(<Row data-force="hover" />);
    for (const tab of screen.getAllByRole("tab")) {
      expect(tab).toHaveAttribute("data-force", "hover");
      expect(tab.parentElement?.closest("[data-force]")).toHaveAttribute("data-force", "hover");
    }
    expect(document.querySelector("[data-window-tabs]")).not.toHaveAttribute("data-force");
  });

  it("shows a working page's spinner in place of its icon", () => {
    render(<Row initial={[{ ...PAGES[0]!, busy: true }, PAGES[1]!]} />);
    const tab = screen.getByRole("tab", { name: "Overview" });
    expect(tab).toHaveAttribute("aria-busy", "true");
    expect(tab.querySelector(".k-spinner")).not.toBeNull();
  });

  it("opens a new tab from +, which grows to its share", async () => {
    vi.spyOn(window, "matchMedia").mockImplementation(
      (query) => ({ matches: false, media: query, addEventListener: () => {}, removeEventListener: () => {} }) as unknown as MediaQueryList,
    );
    render(<Row />);
    fireEvent.click(screen.getByRole("button", { name: "New tab" }));
    expect(widths().at(-1)).toBe("0px");
    await act(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(undefined)))));
    await waitFor(() => expect(widths()).toEqual(["220px", "220px", "220px", "220px"]));
  });
});
