import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createRef, useState } from "react";
import { FlowCanvas, type FlowCanvasNode } from "./flow-canvas.js";
import { LocaleProvider } from "../../i18n/index.js";
import { Menu } from "@logicplanes/taso/menu";
import { de } from "../../../test/messages.js";

const route: FlowCanvasNode = {
  id: "start",
  kind: "Start",
  title: "fast",
  children: [
    {
      id: "root",
      insertLabel: "Insert a step before the condition",
      node: {
        id: "plan",
        kind: "Condition",
        title: "x-plan is paid",
        subtitle: "1 rule",
        children: [
          {
            id: "plan-then",
            label: "Then",
            node: {
              id: "opus",
              kind: "Model",
              title: "claude-opus-4-1",
              subtitle: "Anthropic",
              leading: <span data-testid="badge" />,
              terminal: true,
              children: [{ id: "opus-fb", label: "Fallback", variant: "fallback", addLabel: "Add a fallback to claude-opus-4-1" }],
            },
          },
          {
            id: "plan-else",
            label: "Else",
            node: {
              id: "mini",
              kind: "Model",
              title: "gpt-5-mini",
              label: "gpt-5-mini",
              subtitle: "OpenAI",
              terminal: true,
              status: { tone: "danger", label: "Model removed" },
            },
          },
        ],
      },
    },
  ],
};

const transform = () => screen.getByRole("tree").parentElement!.style.transform;
const scale = () => Number(/scale\(([\d.]+)\)/.exec(transform())![1]);
const translate = () => /translate\((-?[\d.]+)px, (-?[\d.]+)px\)/.exec(transform())!.slice(1).map(Number);

afterEach(() => vi.restoreAllMocks());

function wheel(el: HTMLElement, init: Partial<Pick<WheelEvent, "deltaX" | "deltaY" | "deltaMode" | "ctrlKey" | "metaKey" | "clientX" | "clientY">>) {
  const e = new Event("wheel", { bubbles: true, cancelable: true });
  for (const [key, value] of Object.entries({ deltaX: 0, deltaY: 0, deltaMode: 0, ctrlKey: false, metaKey: false, clientX: 0, clientY: 0, ...init }))
    Object.defineProperty(e, key, { value });
  act(() => {
    el.dispatchEvent(e);
  });
  return e;
}

function size(w: number, h: number) {
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(w);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(h);
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
    left: 0,
    top: 0,
    right: w,
    bottom: h,
    width: w,
    height: h,
    x: 0,
    y: 0,
    toJSON: () => ({}),
  });
}

describe("FlowCanvas", () => {
  it("shows the route as a named tree of steps with their kinds, details and statuses", () => {
    const ref = createRef<HTMLDivElement>();
    const { container } = render(<FlowCanvas ref={ref} root={route} aria-label="Route of fast" />);
    expect(ref.current).toHaveAttribute("data-flow-canvas");
    const tree = screen.getByRole("tree", { name: "Route of fast" });
    expect(tree).toHaveAccessibleDescription(/Arrow keys move between steps/);
    const items = within(tree).getAllByRole("treeitem");
    expect(items.map((i) => i.textContent)).toEqual([
      "Start fastStart",
      "Condition x-plan is paid1 rule",
      "Model claude-opus-4-1Anthropic",
      "Model gpt-5-miniModel removedOpenAI\u00a0·\u00a0",
    ]);
    expect(items.map((i) => i.getAttribute("aria-level"))).toEqual(["1", "2", "3", "3"]);
    expect(items[2]).toHaveAttribute("aria-posinset", "1");
    expect(items[3]).toHaveAttribute("aria-setsize", "2");
    expect(items[0]).toHaveAccessibleName("Start fast");
    expect(items[3]).toHaveAccessibleName(/^Model gpt-5-mini Model removed OpenAI/);
    expect(items[3]).toHaveClass("ring-invalid");
    expect(screen.getByTestId("badge")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Add a fallback/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Insert/ })).toBeNull();
    expect(
      within(container.querySelector("ul.sr-only") as HTMLElement)
        .getAllByRole("listitem")
        .map((li) => li.textContent),
    ).toEqual(["fast to x-plan is paid", "x-plan is paid to claude-opus-4-1, Then", "x-plan is paid to gpt-5-mini, Else"]);
    expect([...container.querySelectorAll("[data-flow-label]")].map((l) => l.textContent)).toEqual(["Then", "Else"]);
    expect(container.querySelector("[data-flow-canvas]")).toHaveClass("bg-side");
  });

  it("selects a step on click and with Enter, highlights its lines, and clears with Escape or a click on the background", async () => {
    const onSelect = vi.fn();
    function Selecting() {
      const [selected, setSelected] = useState<string | null>(null);
      return (
        <FlowCanvas
          root={route}
          aria-label="Route"
          selected={selected}
          onSelect={(id) => {
            onSelect(id);
            setSelected(id);
          }}
        />
      );
    }
    const { container } = render(<Selecting />);
    const opus = screen.getByRole("treeitem", { name: /claude-opus-4-1/ });
    await userEvent.click(opus);
    expect(onSelect).toHaveBeenLastCalledWith("opus");
    expect(opus).toHaveAttribute("aria-selected", "true");
    expect(container.querySelector('[data-flow-wire="wire:opus"]')).toHaveAttribute("stroke", "var(--k-text-secondary)");
    expect(container.querySelector('[data-flow-wire="wire:mini"]')).toHaveAttribute("stroke", "var(--k-line-field)");
    await userEvent.keyboard("{Escape}");
    expect(onSelect).toHaveBeenLastCalledWith(null);
    await userEvent.keyboard("{Escape}");
    expect(onSelect).toHaveBeenCalledTimes(2);
    await userEvent.keyboard("{Enter}");
    expect(onSelect).toHaveBeenLastCalledWith("opus");
    const canvas = container.querySelector("[data-flow-canvas]") as HTMLElement;
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, pointerType: "mouse", clientX: 10, clientY: 10 });
    fireEvent.pointerUp(canvas, { pointerId: 1, pointerType: "mouse", clientX: 11, clientY: 10 });
    expect(onSelect).toHaveBeenLastCalledWith(null);
  });

  it("moves through the tree with the arrow keys, Home and End, as one tab stop", async () => {
    const onDelete = vi.fn();
    render(<FlowCanvas root={route} aria-label="Route" onDelete={onDelete} />);
    const [start, plan, opus, mini] = screen.getAllByRole("treeitem");
    expect([start, plan, opus, mini].map((i) => i!.tabIndex)).toEqual([0, -1, -1, -1]);
    await userEvent.tab();
    expect(start).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(plan).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(opus).toHaveFocus();
    expect(opus!.tabIndex).toBe(0);
    await userEvent.keyboard("{ArrowRight}");
    expect(mini).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(mini).toHaveFocus();
    await userEvent.keyboard("{ArrowLeft}");
    expect(opus).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    expect(plan).toHaveFocus();
    await userEvent.keyboard("{End}");
    expect(mini).toHaveFocus();
    await userEvent.keyboard("{Delete}");
    expect(onDelete).toHaveBeenCalledWith("mini");
    await userEvent.keyboard("{Home}");
    expect(start).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    expect(start).toHaveFocus();
    await userEvent.keyboard("a");
    expect(start).toHaveFocus();
  });

  it("adds steps through open slots and the + between steps, whose menus the app fills", async () => {
    const addMenu = vi.fn(({ insert }: { edge: string; insert: boolean }) => (
      <Menu.Item onClick={() => undefined}>{insert ? "Insert model" : "Add model"}</Menu.Item>
    ));
    const { container } = render(<FlowCanvas root={route} aria-label="Route" addMenu={addMenu} />);
    const slot = screen.getByRole("treeitem", { name: "Add a fallback to claude-opus-4-1" });
    await userEvent.click(slot);
    expect(await screen.findByRole("menuitem", { name: "Add model" })).toBeInTheDocument();
    expect(addMenu).toHaveBeenCalledWith({ edge: "opus-fb", insert: false });
    await userEvent.keyboard("{Escape}");
    const insert = screen.getByRole("button", { name: "Insert a step before the condition" });
    expect(insert.tabIndex).toBe(-1);
    await userEvent.click(insert);
    expect(await screen.findByRole("menuitem", { name: "Insert model" })).toBeInTheDocument();
    expect(addMenu).toHaveBeenCalledWith({ edge: "root", insert: true });
    expect(screen.getAllByRole("button", { name: /, Insert a step here$/ }).map((b) => b.dataset["flowLabel"])).toEqual(["opus", "mini"]);
    expect(slot).toHaveTextContent("Fallback");
    expect(container.querySelector('[data-flow-wire="wire:opus::opus-fb"]')).toHaveAttribute("stroke-dasharray", "4 5");
  });

  it("opens a step's actions from its button and with Shift F10, without selecting it", async () => {
    const onSelect = vi.fn();
    render(
      <FlowCanvas
        root={route}
        aria-label="Route"
        onSelect={onSelect}
        nodeActions={(id) => (id === "start" ? null : <Menu.Item onClick={() => undefined}>Remove {id}</Menu.Item>)}
      />,
    );
    expect(screen.getAllByRole("treeitem")[0]).not.toHaveAttribute("aria-haspopup");
    const opus = screen.getByRole("treeitem", { name: /claude-opus-4-1/ });
    expect(opus).toHaveAttribute("aria-haspopup", "menu");
    await userEvent.click(within(opus).getByRole("button", { name: "Actions for claude-opus-4-1", hidden: true }));
    await userEvent.click(await screen.findByRole("menuitem", { name: "Remove opus" }));
    expect(onSelect).not.toHaveBeenCalled();
    await userEvent.click(within(opus).getByRole("button", { name: "Actions for claude-opus-4-1", hidden: true }));
    expect(await screen.findByRole("menuitem", { name: "Remove opus" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    act(() => screen.getByRole("treeitem", { name: /gpt-5-mini/ }).focus());
    await userEvent.keyboard("{Shift>}{F10}{/Shift}");
    expect(await screen.findByRole("menuitem", { name: "Remove mini" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    act(() => within(opus).getByRole("button", { name: "Actions for claude-opus-4-1", hidden: true }).focus());
    expect(opus).toHaveFocus();
  });

  it("fits the route on first render and keeps the view when the route changes", () => {
    size(800, 340);
    const { rerender } = render(<FlowCanvas root={route} aria-label="Route" />);
    expect(scale()).toBeLessThan(1);
    expect(scale()).toBeGreaterThanOrEqual(0.8);
    const before = transform();
    rerender(<FlowCanvas root={{ ...route, title: "faster" }} aria-label="Route" />);
    expect(transform()).toBe(before);
  });

  it("fits again when the canvas changes size, until the person moves the view", async () => {
    const resized: ((entries: unknown[]) => void)[] = [];
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(cb: (entries: unknown[]) => void) {
          resized.push(cb);
        }
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    const resize = async (w: number, h: number) => {
      size(w, h);
      await act(async () => {
        resized.forEach((cb) => cb([]));
        await new Promise((r) => requestAnimationFrame(r));
      });
    };
    size(120, 420);
    render(<FlowCanvas root={route} aria-label="Route" />);
    const early = transform();
    await resize(1200, 900);
    expect(transform()).not.toBe(early);
    expect(scale()).toBe(1);
    await userEvent.click(screen.getByRole("button", { name: "Zoom out" }));
    const zoomed = transform();
    await resize(1000, 900);
    expect(transform()).toBe(zoomed);
    vi.unstubAllGlobals();
  });

  it("stands the zoom buttons upright beside the steps of a narrow view, and in a line in a wide one", () => {
    const bar = () => screen.getByRole("button", { name: "Zoom in" }).closest("[data-flow-interactive]");
    size(358, 268);
    const { unmount } = render(<FlowCanvas root={route} aria-label="Route" />);
    expect(bar()).toHaveClass("flex-col");
    unmount();
    size(1200, 900);
    render(<FlowCanvas root={route} aria-label="Route" />);
    expect(bar()).not.toHaveClass("flex-col");
  });

  it("zooms with the buttons and keys between 25% and 150%, and fits again", async () => {
    size(1200, 900);
    render(<FlowCanvas root={route} aria-label="Route" />);
    expect(scale()).toBe(1);
    const zoomIn = screen.getByRole("button", { name: "Zoom in" });
    const zoomOut = screen.getByRole("button", { name: "Zoom out" });
    await userEvent.click(zoomIn);
    expect(scale()).toBe(1.2);
    await userEvent.click(zoomIn);
    expect(scale()).toBe(1.5);
    expect(zoomIn).toHaveAttribute("aria-disabled", "true");
    const levels = [];
    for (let i = 0; i < 7; i++) {
      await userEvent.click(zoomOut);
      levels.push(scale());
    }
    expect(levels).toEqual([1.2, 1, 0.8, 0.67, 0.5, 0.33, 0.25]);
    expect(zoomOut).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(screen.getByRole("button", { name: "Fit to view" }));
    expect(scale()).toBe(1);
    act(() => screen.getAllByRole("treeitem")[0]!.focus());
    await userEvent.keyboard("+");
    expect(scale()).toBe(1.2);
    await userEvent.keyboard("-");
    expect(scale()).toBe(1);
    await userEvent.keyboard("-");
    await userEvent.keyboard("0");
    expect(scale()).toBe(1);
  });

  it("moves with the wheel as far as the route reaches, and lets the page scroll where there is nothing more to see", () => {
    size(400, 260);
    const { container } = render(<FlowCanvas root={route} aria-label="Route" />);
    const canvas = container.querySelector("[data-flow-canvas]") as HTMLElement;
    const [x0, y0] = translate();
    expect(wheel(canvas, { deltaX: 10, deltaY: 20 }).defaultPrevented).toBe(true);
    expect(translate()).toEqual([x0! - 10, y0! - 20]);
    wheel(canvas, { deltaY: 1, deltaMode: 1 });
    expect(translate()[1]).toBe(y0! - 36);
    wheel(canvas, { deltaY: 1, deltaMode: 2 });
    const foot = translate()[1]!;
    expect(foot + 296 * scale()).toBeCloseTo(260 - 72);
    expect(wheel(canvas, { deltaY: 50 }).defaultPrevented).toBe(false);
    expect(translate()[1]).toBe(foot);
    // Sideways the browser would go a page back, so the canvas keeps the wheel at its end too.
    wheel(canvas, { deltaX: 4000 });
    expect(wheel(canvas, { deltaX: 50 }).defaultPrevented).toBe(true);
  });

  it("leaves the wheel to the page while the whole route is in sight", () => {
    size(1200, 900);
    const { container } = render(<FlowCanvas root={route} aria-label="Route" />);
    const before = transform();
    expect(wheel(container.querySelector("[data-flow-canvas]") as HTMLElement, { deltaY: 50 }).defaultPrevented).toBe(false);
    expect(transform()).toBe(before);
  });

  it("keeps a part of the route in sight, however far it is dragged", () => {
    size(1200, 900);
    const { container } = render(<FlowCanvas root={route} aria-label="Route" />);
    const canvas = container.querySelector("[data-flow-canvas]") as HTMLElement;
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, pointerType: "mouse", clientX: 600, clientY: 450 });
    fireEvent.pointerMove(canvas, { pointerId: 1, pointerType: "mouse", clientX: 9000, clientY: -9000 });
    const [x, y] = translate();
    expect(x! - 220).toBe(1200 - 64);
    expect(y! + 296).toBe(64);
  });

  it("pans with a drag, zooms at the pointer with Ctrl and the wheel, and with a pinch", () => {
    size(1200, 900);
    const { container } = render(<FlowCanvas root={route} aria-label="Route" />);
    const canvas = container.querySelector("[data-flow-canvas]") as HTMLElement;
    wheel(canvas, { deltaY: -10, ctrlKey: true, clientX: 600, clientY: 450 });
    expect(scale()).toBeCloseTo(Math.exp(0.1));
    wheel(canvas, { deltaY: 10, metaKey: true, clientX: 600, clientY: 450 });
    expect(scale()).toBeCloseTo(1);
    wheel(canvas, { deltaY: -10, ctrlKey: true, clientX: 600, clientY: 450 });
    const [x1, y1] = translate();
    const k1 = scale();
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, pointerType: "mouse", clientX: 100, clientY: 100 });
    fireEvent.pointerMove(canvas, { pointerId: 1, pointerType: "mouse", clientX: 101, clientY: 101 });
    expect(translate()).toEqual([x1, y1]);
    fireEvent.pointerMove(canvas, { pointerId: 1, pointerType: "mouse", clientX: 160, clientY: 140 });
    expect(canvas).toHaveAttribute("data-dragging");
    expect(translate()).toEqual([x1! + 60, y1! + 40]);
    fireEvent.pointerUp(canvas, { pointerId: 1, pointerType: "mouse", clientX: 160, clientY: 140 });
    expect(canvas).not.toHaveAttribute("data-dragging");
    fireEvent.pointerDown(canvas, { pointerId: 2, pointerType: "touch", clientX: 500, clientY: 400 });
    fireEvent.pointerDown(canvas, { pointerId: 3, pointerType: "touch", clientX: 600, clientY: 400 });
    fireEvent.pointerMove(canvas, { pointerId: 3, pointerType: "touch", clientX: 700, clientY: 400 });
    expect(scale()).toBeCloseTo(Math.min(1.5, k1 * 2));
    fireEvent.pointerUp(canvas, { pointerId: 3, pointerType: "touch" });
    fireEvent.pointerMove(canvas, { pointerId: 2, pointerType: "touch", clientX: 520, clientY: 400 });
    fireEvent.pointerCancel(canvas, { pointerId: 2, pointerType: "touch" });
    fireEvent.pointerMove(canvas, { pointerId: 2, pointerType: "touch", clientX: 900, clientY: 400 });
    fireEvent.pointerDown(canvas, { pointerId: 4, button: 2, pointerType: "mouse", clientX: 10, clientY: 10 });
    fireEvent.pointerUp(canvas, { pointerId: 4, pointerType: "mouse" });
  });

  it("moves the view to show a step selected out of sight", async () => {
    size(320, 240);
    const { rerender } = render(<FlowCanvas root={route} aria-label="Route" selected={null} />);
    while (scale() < 1) await userEvent.click(screen.getByRole("button", { name: "Zoom in" }));
    const [x, y] = translate();
    rerender(<FlowCanvas root={route} aria-label="Route" selected="mini" />);
    expect(scale()).toBe(1);
    const [x2, y2] = translate();
    expect(x2).toBeLessThan(x!);
    expect(y2).toBeLessThan(y!);
    wheel(document.querySelector("[data-flow-canvas]") as HTMLElement, { deltaX: 400 });
    const panned = transform();
    rerender(<FlowCanvas root={{ ...route }} aria-label="Route" selected="mini" />);
    expect(transform()).toBe(panned);
    rerender(<FlowCanvas root={route} aria-label="Route" selected="start" />);
    expect(translate()[0]).toBeGreaterThan(x2! - 400);
    rerender(<FlowCanvas root={route} aria-label="Route" selected="missing" />);
  });

  it("moves the view to the step a trace ends on, once each time that step changes", async () => {
    size(320, 240);
    const { rerender } = render(<FlowCanvas root={route} aria-label="Route" />);
    while (scale() < 1) await userEvent.click(screen.getByRole("button", { name: "Zoom in" }));
    const [x, y] = translate();
    rerender(<FlowCanvas root={route} aria-label="Route" trace={["start", "plan", "mini"]} />);
    const [x2, y2] = translate();
    expect(x2).toBeLessThan(x!);
    expect(y2).toBeLessThan(y!);
    wheel(document.querySelector("[data-flow-canvas]") as HTMLElement, { deltaY: -300 });
    const panned = transform();
    rerender(<FlowCanvas root={route} aria-label="Route" trace={["start", "plan", "mini"]} busy />);
    expect(transform()).toBe(panned);
    rerender(<FlowCanvas root={route} aria-label="Route" trace={[]} />);
    expect(transform()).toBe(panned);
  });

  it("speaks the canvas in the provider's language", () => {
    render(
      <LocaleProvider locale="de" messages={de}>
        <FlowCanvas root={route} aria-label="Route" background="plain" addMenu={() => null} />
      </LocaleProvider>,
    );
    expect(screen.getByRole("button", { name: "Vergrößern" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "An Ansicht anpassen" })).toBeInTheDocument();
    expect(screen.getByRole("tree")).toHaveAccessibleDescription(/Pfeiltasten/);
    expect(screen.getByRole("treeitem", { name: "Add a fallback to claude-opus-4-1" })).toBeInTheDocument();
  });

  it("shows the whole route where it can be read at that size, and on a phone else its start nearly at full size", () => {
    size(390, 600);
    const { unmount } = render(<FlowCanvas root={route} aria-label="Route" />);
    expect(scale()).toBeCloseTo((390 - 32) / 440);
    unmount();
    size(320, 600);
    render(<FlowCanvas root={route} aria-label="Route" />);
    expect(scale()).toBe(0.9);
  });

  it("begins a route too wide to read at once with its start in the middle, and shows all of it on request", async () => {
    size(700, 200);
    render(<FlowCanvas root={route} aria-label="Route" />);
    expect(scale()).toBe(0.8);
    expect(translate()[0]).toBe(350);
    await userEvent.click(screen.getByRole("button", { name: "Fit to view" }));
    expect(scale()).toBeCloseTo((200 - 24 - 72) / 296);
    await userEvent.click(screen.getByRole("button", { name: "Zoom in" }));
    act(() => screen.getAllByRole("treeitem")[0]!.focus());
    await userEvent.keyboard("0");
    expect(scale()).toBeCloseTo((200 - 24 - 72) / 296);
  });

  it("keeps a traced request's steps and lines strong, fades the rest and shows each step's badge", () => {
    const traced: FlowCanvasNode = {
      ...route,
      children: [
        {
          id: "root",
          node: {
            ...route.children![0]!.node!,
            children: route.children![0]!.node!.children!.map((e) => (e.id === "plan-then" ? { ...e, node: { ...e.node!, badge: "Try 1" } } : e)),
          },
        },
      ],
    };
    const { container } = render(<FlowCanvas root={traced} aria-label="Route" trace={["start", "plan", "opus"]} />);
    const items = screen.getAllByRole("treeitem");
    expect(items.map((i) => i.getAttribute("data-trace"))).toEqual(["on", "on", "on", "off"]);
    expect(items[2]).toHaveTextContent("Try 1");
    expect(items[2]).toHaveClass("bg-raised");
    expect(items[3]).not.toHaveClass("bg-raised");
    expect(items[3]).toHaveClass("shadow-control");
    expect(within(items[3]!).getByText("gpt-5-mini")).toHaveClass("text-fg-secondary");
    expect(within(items[2]!).getByText("claude-opus-4-1")).toHaveClass("text-fg");
    expect(items[3]).toHaveTextContent("Model removed");
    const stroke = (to: string) => container.querySelector(`[data-flow-wire="wire:${to}"]`)!;
    expect(stroke("opus")).toHaveAttribute("stroke", "var(--k-text)");
    expect(stroke("opus")).toHaveAttribute("stroke-width", "2");
    expect(stroke("mini")).toHaveAttribute("stroke", "var(--k-line)");
    expect(container.querySelector('[data-flow-label="mini"]')).toHaveClass("text-fg-secondary");
    expect(container.querySelector('[data-flow-label="opus"]')).toHaveClass("text-fg");
  });

  it("colors a tried path by its outcome, rings each tried step and runs the line while the request is on its way", () => {
    const tried: FlowCanvasNode = {
      ...route,
      children: [
        {
          id: "root",
          node: {
            ...route.children![0]!.node!,
            children: [
              {
                id: "plan-then",
                label: "Then",
                tone: "danger",
                node: {
                  id: "opus",
                  kind: "Model",
                  title: "claude-opus-4-1",
                  terminal: true,
                  status: { tone: "danger", label: "529 Overloaded" },
                  children: [
                    {
                      id: "opus-fb",
                      label: "Fallback",
                      variant: "fallback",
                      tone: "success",
                      node: { id: "sonnet", kind: "Model", title: "claude-sonnet-4-5", terminal: true, status: { tone: "success", label: "200 OK" } },
                    },
                  ],
                },
              },
              {
                id: "plan-else",
                label: "Else",
                tone: "warning",
                node: { id: "mini", kind: "Model", title: "gpt-5-mini", terminal: true, status: { tone: "neutral", label: "Skipped" } },
              },
            ],
          },
        },
      ],
    };
    const trace = ["start", "plan", "opus", "sonnet"];
    const { container, rerender } = render(<FlowCanvas root={tried} aria-label="Route" trace={trace} busy />);
    const wire = (to: string) => container.querySelector(`[data-flow-wire="wire:${to}"]`)!;
    expect(wire("opus")).toHaveAttribute("stroke", "var(--k-danger-text)");
    expect(wire("sonnet")).toHaveAttribute("stroke", "var(--k-success-text)");
    expect(wire("mini")).toHaveAttribute("stroke", "var(--k-line)");
    expect(wire("plan")).toHaveAttribute("data-flowing");
    expect(wire("plan")).toHaveClass("animate-flow-wire");
    expect(wire("plan")).toHaveAttribute("stroke-dasharray", "4 5");
    expect(wire("opus")).not.toHaveAttribute("data-flowing");
    const order = [...container.querySelectorAll("[data-flow-wire]")].map((w) => w.getAttribute("data-flow-wire"));
    expect(order.indexOf("wire:mini")).toBeLessThan(order.indexOf("wire:opus"));
    expect(screen.getByRole("tree")).toHaveAttribute("aria-busy", "true");
    const item = (name: RegExp) => screen.getByRole("treeitem", { name });
    expect(item(/claude-opus-4-1/)).toHaveClass("ring-invalid");
    expect(item(/claude-sonnet-4-5/)).toHaveClass("ring-success");
    expect(item(/claude-sonnet-4-5/)).toHaveTextContent("200 OK");
    expect(item(/gpt-5-mini/)).not.toHaveClass("ring-invalid");
    expect(item(/gpt-5-mini/)).toHaveTextContent("Skipped");

    rerender(<FlowCanvas root={tried} aria-label="Route" trace={trace} />);
    expect(wire("plan")).not.toHaveAttribute("data-flowing");
    expect(wire("plan")).not.toHaveAttribute("stroke-dasharray");
    expect(screen.getByRole("tree")).not.toHaveAttribute("aria-busy");
  });

  it("rings a step whose status warns", () => {
    render(<FlowCanvas root={{ id: "start", kind: "Start", title: "fast", status: { tone: "warning", label: "429 Rate limited" } }} aria-label="Route" />);
    expect(screen.getByRole("treeitem", { name: /fast/ })).toHaveClass("ring-warning");
  });

  describe("the keyboard's focus", () => {
    type Chain = string[];
    const chain = (models: Chain): FlowCanvasNode => {
      const node = (i: number): FlowCanvasNode => ({
        id: models[i]!,
        kind: "Model",
        title: models[i]!,
        terminal: true,
        children: [
          {
            id: `after-${models[i]}`,
            label: "Fallback",
            variant: "fallback",
            addLabel: `Add after ${models[i]}`,
            ...(models[i + 1] ? { node: node(i + 1) } : {}),
          },
        ],
      });
      return { id: "start", kind: "Start", title: "fast", children: [{ id: "root", node: node(0) }] };
    };
    function Editing() {
      const [models, setModels] = useState<Chain>(["one", "two"]);
      const [selected, setSelected] = useState<string | null>(null);
      const remove = (id: string) => {
        setModels((m) => m.filter((x) => x !== id));
        setSelected(null);
      };
      return (
        <FlowCanvas
          root={chain(models)}
          aria-label="Route"
          selected={selected}
          onSelect={setSelected}
          onDelete={remove}
          addMenu={() => (
            <Menu.Item
              onClick={() => {
                setModels((m) => [...m, "three"]);
                setSelected("three");
              }}
            >
              Add model
            </Menu.Item>
          )}
          nodeActions={(id) => (id === "start" ? null : <Menu.Item onClick={() => remove(id)}>Remove {id}</Menu.Item>)}
        />
      );
    }
    const on = (name: RegExp | string) => screen.getByRole("treeitem", { name });

    it("moves on from an open slot with the arrows, and goes to the step added there", async () => {
      render(<Editing />);
      await userEvent.tab();
      await userEvent.keyboard("{End}");
      expect(on("Add after two")).toHaveFocus();
      await userEvent.keyboard("{ArrowUp}");
      expect(on("Model two")).toHaveFocus();
      expect(screen.queryByRole("menu")).toBeNull();
      await userEvent.keyboard("{ArrowDown}{Enter}");
      await screen.findByRole("menuitem", { name: "Add model" });
      await userEvent.keyboard("{Enter}");
      await waitFor(() => expect(on("Model three")).toHaveFocus());
    });

    it("goes to the step above one that is removed", async () => {
      render(<Editing />);
      await userEvent.tab();
      await userEvent.keyboard("{ArrowDown}{ArrowDown}");
      expect(on("Model two")).toHaveFocus();
      await userEvent.keyboard("{Delete}");
      expect(screen.queryByRole("treeitem", { name: "Model two" })).toBeNull();
      expect(on("Model one")).toHaveFocus();
    });

    it("leaves the focus in a step's open menu when the route is drawn anew", async () => {
      const menu = (id: string) => (id === "start" ? null : <Menu.Item onClick={() => undefined}>Remove {id}</Menu.Item>);
      const { rerender } = render(<FlowCanvas root={chain(["one", "two"])} aria-label="Route" nodeActions={menu} />);
      await userEvent.tab();
      await userEvent.keyboard("{ArrowDown}{ArrowDown}{Shift>}{F10}{/Shift}");
      const item = await screen.findByRole("menuitem", { name: "Remove two" });
      await userEvent.keyboard("{ArrowDown}");
      expect(item).toHaveFocus();
      rerender(<FlowCanvas root={chain(["one", "two"])} aria-label="Route" nodeActions={menu} />);
      expect(item).toHaveFocus();
    });

    it("stays in the menu of a step's actions, whose arrows don't move through the route", async () => {
      render(<Editing />);
      await userEvent.tab();
      await userEvent.keyboard("{ArrowDown}{ArrowDown}{Shift>}{F10}{/Shift}");
      const item = await screen.findByRole("menuitem", { name: "Remove two" });
      await waitFor(() => expect(screen.getByRole("menu")).toContainElement(document.activeElement as HTMLElement));
      await userEvent.keyboard("{ArrowDown}");
      expect(item).toHaveFocus();
      await userEvent.keyboard("{Enter}");
      await waitFor(() => expect(on("Model one")).toHaveFocus());
    });
  });

  it("read only is a figure to look at: no tree, no buttons, as high as the route, with its path and its words", () => {
    const ref = createRef<HTMLDivElement>();
    const onSelect = vi.fn();
    const { container } = render(
      <FlowCanvas
        ref={ref}
        readOnly
        background="plain"
        root={route}
        aria-label="Route of fast"
        onSelect={onSelect}
        addMenu={() => null}
        trace={["start", "plan", "opus"]}
      />,
    );
    const figure = screen.getByRole("figure", { name: "Route of fast" });
    expect(figure).toBe(ref.current);
    expect(figure).not.toHaveAttribute("tabindex");
    expect(screen.queryByRole("tree")).toBeNull();
    expect(screen.queryByRole("treeitem")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
    fireEvent.click(screen.getByText("claude-opus-4-1", { selector: "[data-flow-item] *" }));
    expect(onSelect).not.toHaveBeenCalled();
    expect([...container.querySelectorAll("[data-flow-label]")].map((l) => l.textContent)).toEqual(["Then", "Else"]);
    expect([...container.querySelectorAll("[data-flow-item]")].map((e) => e.getAttribute("data-trace"))).toEqual(["on", "on", "on", "off"]);
    expect(within(figure).getAllByRole("listitem")).toHaveLength(3);
    expect(container.querySelector<HTMLElement>("[data-flow-drawing] > div")!.style.height).toBe("296px");
    expect(container.querySelector<HTMLElement>("[data-flow-drawing] > div")!.style.width).toBe("440px");
  });

  it("stands beside its inspector, whose panel has a heading, a description and actions", () => {
    const ref = createRef<HTMLDivElement>();
    render(
      <FlowCanvas
        ref={ref}
        className="mt-8"
        root={route}
        aria-label="Route of fast"
        inspectorLabel="Step settings"
        inspector={
          <FlowCanvas.Panel title="Model step" description="Requests go to this model first." actions={<button type="button">Remove step</button>}>
            <input aria-label="Model" />
          </FlowCanvas.Panel>
        }
      />,
    );
    expect(ref.current).toHaveClass("mt-8", "lg:flex-row");
    expect(ref.current).toContainElement(screen.getByRole("tree"));
    const inspector = screen.getByRole("complementary", { name: "Step settings" });
    const section = within(inspector).getByRole("region", { name: "Model step" });
    expect(within(section).getByText("Requests go to this model first.")).toBeInTheDocument();
    expect(within(section).getByRole("button", { name: "Remove step" })).toBeInTheDocument();
    expect(within(section).getByRole("textbox", { name: "Model" })).toBeInTheDocument();
  });
});
