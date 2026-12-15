import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { Sidebar } from "./sidebar.js";
import { AppFrame } from "../app-frame/app-frame.js";
import { PageHeader } from "../page-header/page-header.js";
import { icons } from "../../icons/vocabulary.js";
import { motion } from "@logicplanes/kaeso-tokens";

interface Slide {
  el: Element;
  frames: Keyframe[];
  options: KeyframeAnimationOptions;
  finish: () => void;
}

let slides: Slide[] = [];

beforeEach(() => {
  slides = [];
  const tokens: Record<string, string> = { "--k-duration-sheet": `${motion.duration.sheet}ms`, "--k-ease-drawer": motion.ease.drawer };
  const computed = window.getComputedStyle.bind(window);
  vi.spyOn(window, "getComputedStyle").mockImplementation((el, pseudo) => {
    const style = computed(el, pseudo);
    return new Proxy(style, {
      get: (target, key) => (key === "getPropertyValue" ? (name: string) => tokens[name] ?? target.getPropertyValue(name) : Reflect.get(target, key, target)),
    });
  });
  Element.prototype.animate = function (this: Element, frames: Keyframe[] | PropertyIndexedKeyframes | null, options?: number | KeyframeAnimationOptions) {
    let done!: () => void;
    const animation = { cancel: vi.fn(), onfinish: null as null | (() => void), finished: new Promise<void>((resolve) => (done = resolve)) };
    slides.push({
      el: this,
      frames: frames as Keyframe[],
      options: options as KeyframeAnimationOptions,
      finish: () => {
        done();
        animation.onfinish?.();
      },
    });
    return animation as unknown as Animation;
  };
  Element.prototype.getAnimations = () => [];
});

afterEach(() => {
  delete (Element.prototype as Partial<Element>).animate;
  delete (Element.prototype as Partial<Element>).getAnimations;
  vi.restoreAllMocks();
  localStorage.clear();
});

function Console() {
  return (
    <Sidebar.Provider>
      <AppFrame
        sidebar={
          <Sidebar aria-label="Console">
            <Sidebar.Content>
              <Sidebar.Group>
                <Sidebar.Item icon={icons.requestLog} href="/logs" active>
                  Request logs
                </Sidebar.Item>
              </Sidebar.Group>
            </Sidebar.Content>
          </Sidebar>
        }
      >
        <PageHeader start={<AppFrame.MenuButton />} title="Request logs" />
      </AppFrame>
    </Sidebar.Provider>
  );
}

const edge = () => screen.getByRole("separator", { name: "Resize sidebar; press Enter to collapse" });
const column = () => document.querySelector(".sidebar-motion")!;
const page = () => document.querySelector("[data-sidebar-follows]")!;
const clickEdge = () => {
  fireEvent.pointerDown(edge(), { clientX: 248 });
  act(() => edge().dispatchEvent(new PointerEvent("pointerup")));
};
const moves = (el: Element) =>
  slides.filter((s) => s.el === el).map((s) => [s.frames.map((f) => f.transform).join(" → "), s.options.duration, s.options.easing]);

describe("Sidebar collapsing", () => {
  it("lays the page out once and slides the sidebar and the page together when a click collapses it", () => {
    render(<Console />);
    const panel = screen.getByRole("navigation", { name: "Console" }).parentElement!;
    clickEdge();
    expect(column()).toHaveStyle({ width: "0px" });
    expect(column()).toHaveAttribute("data-sliding");
    expect(moves(page())).toEqual([["translateX(248px) → translateX(0)", 260, "cubic-bezier(0.32, 0.72, 0, 1)"]]);
    expect(moves(panel)).toEqual([["translateX(0px) → translateX(-248px)", 260, "cubic-bezier(0.32, 0.72, 0, 1)"]]);
    const onlyTransforms = Object.keys({ transform: "" });
    expect([...new Set(slides.flatMap((s) => s.frames.flatMap((f) => Object.keys(f))))]).toEqual(onlyTransforms);
    act(() => slides.at(-1)!.finish());
    expect(column()).not.toHaveAttribute("data-sliding");
  });

  it("slides back in from the edge when the header's button expands it with a click", async () => {
    render(<Console />);
    const panel = screen.getByRole("navigation", { name: "Console" }).parentElement!;
    clickEdge();
    slides = [];
    fireEvent.click(screen.getByRole("button", { name: "Expand sidebar" }), { detail: 1 });
    expect(column()).toHaveStyle({ width: "248px" });
    expect(moves(page())).toEqual([["translateX(-248px) → translateX(0)", 260, "cubic-bezier(0.32, 0.72, 0, 1)"]]);
    expect(moves(panel)).toEqual([["translateX(-248px) → translateX(0px)", 260, "cubic-bezier(0.32, 0.72, 0, 1)"]]);
  });

  it("slides only the pages beside it, not one inside an embedded app frame that already moves with them", () => {
    render(
      <Sidebar.Provider>
        <div className="flex">
          <Sidebar aria-label="Docs">
            <Sidebar.Content />
          </Sidebar>
          <main data-sidebar-follows="" data-testid="docs">
            <div data-app-frame="parent">
              <div data-sidebar-follows="" data-testid="preview" />
            </div>
          </main>
        </div>
      </Sidebar.Provider>,
    );
    clickEdge();
    expect(moves(screen.getByTestId("docs"))).toHaveLength(1);
    expect(moves(screen.getByTestId("preview"))).toEqual([]);
  });

  it("switches at once from the keyboard: Enter on the edge, the [ shortcut and Enter on the header's button", () => {
    render(<Console />);
    fireEvent.keyDown(edge(), { key: "Enter" });
    expect(column()).toHaveStyle({ width: "0px" });
    fireEvent.click(screen.getByRole("button", { name: "Expand sidebar" }), { detail: 0 });
    expect(column()).toHaveStyle({ width: "248px" });
    fireEvent.keyDown(window, { key: "[" });
    expect(column()).toHaveStyle({ width: "0px" });
    expect(slides).toEqual([]);
  });

  it("switches at once with reduced motion", () => {
    const media = window.matchMedia.bind(window);
    vi.spyOn(window, "matchMedia").mockImplementation((q: string) =>
      q.includes("prefers-reduced-motion") ? ({ ...media(q), matches: true } as MediaQueryList) : media(q),
    );
    render(<Console />);
    clickEdge();
    expect(column()).toHaveStyle({ width: "0px" });
    expect(slides).toEqual([]);
  });

  it("leaves the sidebar's rows alone when it collapses and expands", () => {
    let rendered = 0;
    render(
      <Sidebar.Provider>
        <Sidebar aria-label="Console">
          <Profiler id="rows" onRender={() => rendered++}>
            <Sidebar.Content>
              <Sidebar.Group label="Project">
                <Sidebar.Item href="/logs">Request logs</Sidebar.Item>
                <Sidebar.Item href="/usage">Usage</Sidebar.Item>
              </Sidebar.Group>
            </Sidebar.Content>
          </Profiler>
        </Sidebar>
      </Sidebar.Provider>,
    );
    const before = rendered;
    fireEvent.keyDown(window, { key: "[" });
    fireEvent.keyDown(window, { key: "[" });
    expect(column()).toHaveStyle({ width: "248px" });
    expect(rendered).toBe(before);
  });
});
