import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { useState } from "react";
import { resizeSources, useResizeMotion } from "./resize-motion.js";

class FakeObserver {
  static all: FakeObserver[] = [];
  targets = new Set<Element>();
  disconnected = false;
  constructor(private readonly callback: ResizeObserverCallback) {
    FakeObserver.all.push(this);
  }
  observe(el: Element) {
    this.targets.add(el);
  }
  unobserve(el: Element) {
    this.targets.delete(el);
  }
  disconnect() {
    this.disconnected = true;
    this.targets.clear();
  }
  fire() {
    act(() => this.callback([], this as unknown as ResizeObserver));
  }
}

interface FakeAnimation {
  keyframes: Keyframe[];
  options: KeyframeAnimationOptions;
  cancel: () => void;
  cancelled: boolean;
  pause: () => void;
  play: () => void;
  currentTime: number;
  onfinish: (() => void) | null;
}

let size = { w: 560, h: 300 };
let reached = { w: 0, h: 0 };
let tokens: Record<string, string> = {};
let runs: FakeAnimation[] = [];
// The room over a box that stands in the middle; at a phone's foot there is none.
const ROOM = 24;
let above = '""';

function Box({ rows, onSettle, page }: { rows: string[]; onSettle?: () => void; page?: string | undefined }) {
  const [box, setBox] = useState<HTMLElement | null>(null);
  useResizeMotion(box, onSettle, page);
  return (
    <div
      data-testid="box"
      ref={(el) => {
        if (el) Object.assign(el, { animate });
        setBox(el);
      }}
    >
      <div data-testid="frame">
        <h2>Create key</h2>
        <div data-dialog-body="">
          {rows.map((r) => (
            <p key={r}>{r}</p>
          ))}
        </div>
        <footer>Done</footer>
      </div>
    </div>
  );
}

function animate(keyframes: Keyframe[], options: KeyframeAnimationOptions) {
  const run: FakeAnimation = {
    keyframes,
    options,
    cancelled: false,
    currentTime: 0,
    onfinish: null,
    pause: vi.fn(),
    play: vi.fn(),
    cancel() {
      run.cancelled = true;
    },
  };
  runs.push(run);
  return run;
}

const observer = () => FakeObserver.all.at(-1)!;
const box = () => screen.getByTestId("box");
const change = (next: { w?: number; h: number }) => {
  size = { w: next.w ?? size.w, h: next.h };
  observer().fire();
};
const finish = (run: FakeAnimation) => act(() => run.onfinish?.());

beforeEach(() => {
  FakeObserver.all = [];
  runs = [];
  above = '""';
  size = { w: 560, h: 300 };
  tokens = { "--k-duration-dialog": "200ms", "--k-ease-drawer": "cubic-bezier(0.32, 0.72, 0, 1)" };
  vi.stubGlobal("ResizeObserver", FakeObserver);
  vi.spyOn(window, "getComputedStyle").mockImplementation((el) => {
    const shown = el.hasAttribute("data-resizing") ? reached : size;
    return {
      width: `${shown.w}px`,
      height: `${shown.h}px`,
      paddingTop: `${ROOM}px`,
      content: above,
      getPropertyValue: (name: string) => tokens[name] ?? "",
    } as unknown as CSSStyleDeclaration;
  });
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("resizeSources", () => {
  it("watches the parts that hold their size while the box animates: header, each row of the body and the footer", () => {
    render(<Box rows={["Name", "Expiry"]} />);
    expect(resizeSources(box()).map((el) => el.textContent)).toEqual(["Create key", "Name", "Expiry", "Done"]);
  });
});

describe("useResizeMotion", () => {
  it("opens without a size animation", () => {
    render(<Box rows={["Name"]} />);
    observer().fire();
    expect(runs).toEqual([]);
    expect(box()).not.toHaveAttribute("data-resizing");
  });
  it("follows a part that opens inside it frame by frame, without a movement of its own", () => {
    const settled = vi.fn();
    render(<Box rows={["Name"]} onSettle={settled} />);
    observer().fire();
    const part = screen.getByText("Name");
    part.className = "collapse-motion";
    let moves: unknown[] = [{}];
    Object.assign(part, { getAnimations: () => moves });
    change({ h: 340 });
    change({ h: 420 });
    expect(runs).toEqual([]);
    expect(settled).toHaveBeenCalledTimes(3);
    moves = [];
    change({ h: 460 });
    expect(runs.map((run) => run.keyframes[0])).toEqual([{ width: "560px", height: "420px" }]);
  });
  it("has its new size at once when a part inside it opens without a movement, as from the keyboard", () => {
    render(<Box rows={["Name"]} />);
    const head = screen.getByText("Name");
    head.setAttribute("data-part-head", "");
    head.setAttribute("aria-expanded", "false");
    observer().fire();
    change({ h: 310 });
    runs = [];
    head.setAttribute("aria-expanded", "true");
    change({ h: 420 });
    expect(runs).toEqual([]);
    change({ h: 460 });
    expect(runs, "what changes after it moves again").toHaveLength(1);
  });
  it("moves when its whole content changes while a part in it is open", () => {
    const { rerender } = render(<Box rows={["Name"]} />);
    const head = screen.getByText("Name");
    head.setAttribute("data-part-head", "");
    head.setAttribute("aria-expanded", "true");
    observer().fire();
    size = { w: 560, h: 420 };
    rerender(<Box rows={["Key created"]} />);
    expect(runs).toHaveLength(1);
  });
  it("grows from the old size to the new one with the dialog's duration and a curve that moves at once, and leaves nothing fixed behind", () => {
    const settled = vi.fn();
    render(<Box rows={["Name"]} onSettle={settled} />);
    observer().fire();
    settled.mockClear();
    change({ h: 420 });
    expect(settled).not.toHaveBeenCalled();
    expect(runs).toHaveLength(1);
    expect(runs[0]!.keyframes).toEqual([
      { width: "560px", height: "300px" },
      { width: "560px", height: "420px" },
    ]);
    expect(runs[0]!.options).toEqual({ duration: 200, easing: "cubic-bezier(0.32, 0.72, 0, 1)" });
    expect(box()).toHaveAttribute("data-resizing");
    expect(box().style.cssText).toBe("");
    expect(box().querySelector("[data-dialog-body]")).toHaveAttribute("data-resize-clip");
    finish(runs[0]!);
    expect(box().querySelector("[data-dialog-body]")).not.toHaveAttribute("data-resize-clip");
    expect(box()).not.toHaveAttribute("data-resizing");
    expect(box().style.cssText).toBe("");
    expect(screen.getByTestId("frame").style.cssText).toBe("");
    expect(settled).toHaveBeenCalledOnce();
  });
  it("stands still while it is pressed, so the button under the finger gets its click, and goes on after it", () => {
    vi.useFakeTimers();
    render(<Box rows={["Name"]} />);
    observer().fire();
    change({ h: 420 });
    box().dispatchEvent(new Event("pointerdown", { bubbles: true }));
    expect(runs[0]!.pause).toHaveBeenCalledOnce();
    window.dispatchEvent(new Event("pointerup"));
    expect(runs[0]!.play, "not before the click").not.toHaveBeenCalled();
    vi.runAllTimers();
    expect(runs[0]!.play).toHaveBeenCalledOnce();
    vi.useRealTimers();
  });
  it("stays still under a press also when its parts are laid out anew meanwhile", () => {
    render(<Box rows={["Name"]} />);
    observer().fire();
    change({ w: 720, h: 420 });
    box().dispatchEvent(new Event("pointerdown", { bubbles: true }));
    observer().fire();
    expect(runs).toHaveLength(2);
    expect(runs[1]!.pause).toHaveBeenCalledOnce();
  });
  it("reads the duration token whether a stylesheet writes it in seconds or milliseconds", () => {
    tokens["--k-duration-dialog"] = " .2s";
    render(<Box rows={["Name"]} />);
    observer().fire();
    change({ h: 420 });
    expect(runs[0]!.options.duration).toBe(200);
  });
  it("shrinks back down to a shorter step instead of keeping the taller size", () => {
    render(<Box rows={["Name"]} />);
    observer().fire();
    change({ h: 520 });
    finish(runs[0]!);
    change({ h: 240 });
    expect(runs[1]!.keyframes).toEqual([
      { width: "560px", height: "520px" },
      { width: "560px", height: "240px" },
    ]);
    finish(runs[1]!);
    expect(box().style.cssText).toBe("");
  });
  it("turns a grow into a shrink midway from the size it has reached, without a jump", () => {
    render(<Box rows={["Name"]} />);
    observer().fire();
    change({ h: 500 });
    reached = { w: 560, h: 380 };
    change({ h: 260 });
    expect(runs[0]!.cancelled).toBe(true);
    expect(runs[1]!.keyframes).toEqual([
      { width: "560px", height: "380px" },
      { width: "560px", height: "260px" },
    ]);
    finish(runs[0]!);
    expect(box()).toHaveAttribute("data-resizing");
    finish(runs[1]!);
    expect(box()).not.toHaveAttribute("data-resizing");
  });
  it("animates the width too when the dialog changes size", () => {
    render(<Box rows={["Name"]} />);
    observer().fire();
    change({ w: 720, h: 360 });
    expect(runs[0]!.keyframes).toEqual([
      { width: "560px", height: "300px" },
      { width: "720px", height: "360px" },
    ]);
  });
  it("snaps with reduced motion, without a duration, while closing and when the window resized", () => {
    render(<Box rows={["Name"]} />);
    observer().fire();
    vi.stubGlobal("matchMedia", (q: string) => ({ matches: q.includes("reduce") }));
    change({ h: 400 });
    vi.unstubAllGlobals();
    vi.stubGlobal("ResizeObserver", FakeObserver);
    tokens["--k-duration-dialog"] = "";
    change({ h: 300 });
    tokens["--k-duration-dialog"] = "200ms";
    box().setAttribute("data-ending-style", "");
    change({ h: 420 });
    box().removeAttribute("data-ending-style");
    vi.stubGlobal("innerWidth", 375);
    change({ h: 300 });
    expect(runs).toEqual([]);
    change({ h: 360 });
    expect(runs).toHaveLength(1);
  });
  it("snaps while a list or menu anchored to a field is open or closing, so the popup never chases a moving field", () => {
    render(<Box rows={["Name"]} />);
    observer().fire();
    const positioner = document.createElement("div");
    positioner.setAttribute("data-side", "bottom");
    positioner.setAttribute("data-align", "start");
    positioner.innerHTML = '<div role="listbox"></div>';
    document.body.append(positioner);
    const shown = vi.spyOn(positioner, "getClientRects").mockReturnValue([new DOMRect(0, 0, 200, 300)] as unknown as DOMRectList);
    change({ h: 420 });
    expect(runs).toEqual([]);
    shown.mockReturnValue([] as unknown as DOMRectList);
    change({ h: 300 });
    expect(runs).toHaveLength(1);
    shown.mockReturnValue([new DOMRect(0, 0, 200, 300)] as unknown as DOMRectList);
    positioner.innerHTML = '<div role="tooltip"></div>';
    change({ h: 360 });
    expect(runs).toHaveLength(2);
    positioner.remove();
  });
  it("lets a running animation carry on from where it is when a notification keeps its target", () => {
    const settled = vi.fn();
    render(<Box rows={["Name"]} onSettle={settled} />);
    observer().fire();
    change({ h: 400 });
    runs[0]!.currentTime = 80;
    settled.mockClear();
    reached = { w: 560, h: 340 };
    observer().fire();
    expect(runs[0]!.cancelled).toBe(true);
    expect(runs[1]!.keyframes).toEqual(runs[0]!.keyframes);
    expect(runs[1]!.currentTime).toBe(80);
    expect(box()).toHaveAttribute("data-resizing");
    expect(settled).not.toHaveBeenCalled();
  });
  it("measures on a render that changed the content, before the observer reports it, so no frame shows the new size first", () => {
    const { rerender } = render(<Box rows={["Name"]} />);
    observer().fire();
    size = { w: 560, h: 420 };
    rerender(<Box rows={["Name"]} />);
    expect(runs).toHaveLength(1);
    expect(runs[0]!.keyframes).toEqual([
      { width: "560px", height: "300px" },
      { width: "560px", height: "420px" },
    ]);
    observer().fire();
    expect(runs).toHaveLength(2);
    expect(runs[1]!.keyframes).toEqual(runs[0]!.keyframes);
  });
  it("watches rows that appear and measures again when one goes away", () => {
    const { rerender } = render(<Box rows={["Name"]} />);
    observer().fire();
    rerender(<Box rows={["Name", "Expiry"]} />);
    expect([...observer().targets].map((el) => el.textContent)).toContain("Expiry");
    size = { w: 560, h: 340 };
    rerender(<Box rows={["Name"]} />);
    expect([...observer().targets].map((el) => el.textContent)).not.toContain("Expiry");
    expect(runs[0]!.keyframes).toEqual([
      { width: "560px", height: "300px" },
      { width: "560px", height: "340px" },
    ]);
  });
  it("observes only while mounted, and cleans up a running animation", () => {
    const { unmount } = render(<Box rows={["Name"]} />);
    observer().fire();
    change({ h: 400 });
    const el = box();
    unmount();
    expect(observer().disconnected).toBe(true);
    expect(runs[0]!.cancelled).toBe(true);
    expect(el).not.toHaveAttribute("data-resizing");
    expect(el.style.cssText).toBe("");
  });
});

describe("a box that stands in the middle of the window", () => {
  // A window of 768px: the room over the box is as high as `--k-head` says, or as that under it, and gives way 24px over the foot.
  const room = () => box().parentElement!;
  const top = (el: HTMLElement) => {
    const free = window.innerHeight - 2 * ROOM - size.h;
    const head = /^0 1 (.+)px$/.exec(el.parentElement!.style.getPropertyValue("--k-head"));
    return ROOM + (head ? Math.min(Number(head[1]), free) : free / 2);
  };
  const open = () => {
    const view = render(<Box rows={["Name"]} page="0" />);
    observer().fire();
    return view;
  };
  const turn = (view: ReturnType<typeof render>, page: string | undefined, h: number) => {
    size = { w: 560, h };
    view.rerender(<Box rows={["Name"]} page={page} />);
  };
  const use = (event: "click" | "keydown" | "input") => act(() => void screen.getByTestId("frame").dispatchEvent(new Event(event, { bubbles: true })));
  const resizeWindow = (height: number) => {
    vi.stubGlobal("innerHeight", height);
    act(() => void window.dispatchEvent(new Event("resize")));
  };
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(function (this: HTMLElement) {
      return top(this);
    });
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(() => size.h);
    vi.stubGlobal("innerHeight", 768);
  });

  it("stays there while it loads, and keeps its head where it is once somebody pressed or typed in it", () => {
    open();
    expect(box().offsetTop).toBe((768 - 300) / 2);
    change({ h: 420 });
    expect(box().offsetTop).toBe(174);
    expect(runs[0]!.keyframes[0]).toHaveProperty("marginTop", "60px");
    finish(runs[0]!);
    use("keydown");
    change({ h: 500 });
    expect(box().offsetTop).toBe(174);
    expect(runs[1]!.keyframes[0]).not.toHaveProperty("marginTop");
    finish(runs[1]!);
    change({ h: 200 });
    expect(box().offsetTop).toBe(174);
  });
  it.each(["click", "keydown", "input"] as const)("counts a %s in it as its use", (event) => {
    open();
    use(event);
    change({ h: 420 });
    expect(box().offsetTop).toBe(234);
  });
  it("keeps its height while somebody searches in its list, until another page or a window of another size", () => {
    const search = (type: string) => {
      const field = Object.assign(document.createElement("input"), { type });
      screen.getByTestId("frame").append(field);
      act(() => void field.dispatchEvent(new Event("input", { bubbles: true })));
      field.remove();
    };
    const view = open();
    search("text");
    expect(box().style.minHeight, "a field that filters nothing").toBe("");
    search("search");
    expect(box().style.minHeight).toBe("300px");
    size = { w: 560, h: 340 };
    search("search");
    expect(box().style.minHeight, "as high as when the search began").toBe("300px");
    turn(view, "1", 200);
    expect(box().style.minHeight).toBe("");
    search("search");
    resizeWindow(1000);
    expect(box().style.minHeight).toBe("");
  });
  it("leaves its height alone at a phone's foot, where the keyboard needs the room", () => {
    above = "none";
    open();
    const field = Object.assign(document.createElement("input"), { type: "search" });
    screen.getByTestId("frame").append(field);
    act(() => void field.dispatchEvent(new Event("input", { bubbles: true })));
    expect(box().style.minHeight).toBe("");
  });
  it("finds the middle again with another page, in one movement with its size, however near it is", () => {
    const view = open();
    use("click");
    turn(view, "1", 280);
    expect(box().offsetTop).toBe(244);
    expect(runs[0]!.keyframes[0]).toHaveProperty("marginTop", "-10px");
    finish(runs[0]!);
    turn(view, "2", 500);
    expect(box().offsetTop).toBe(134);
    expect(runs[1]!.keyframes).toEqual([
      { width: "560px", height: "280px", marginTop: "110px" },
      { width: "560px", height: "500px", marginTop: "0px" },
    ]);
  });
  it("holds a page that was too tall for its head at the place it rose to, so the next one starts from there", () => {
    const view = open();
    turn(view, "1", 720);
    expect(box().offsetTop).toBe(24);
    expect(runs[0]!.keyframes[0]).toHaveProperty("marginTop", "210px");
    finish(runs[0]!);
    turn(view, "0", 300);
    expect(box().offsetTop).toBe(234);
    expect(runs[1]!.keyframes[0]).toHaveProperty("marginTop", "-210px");
  });
  it("finds it again at once when the window changes its size, also on its way", () => {
    open();
    change({ h: 400 });
    resizeWindow(1000);
    expect(runs[0]!.cancelled).toBe(true);
    expect(box().offsetTop).toBe(300);
    expect(runs).toHaveLength(1);
  });
  it("doesn't move while it closes, nor where it has no room over it, as at a phone's foot", () => {
    const view = open();
    box().setAttribute("data-ending-style", "");
    turn(view, "1", 600);
    expect(box().offsetTop).toBe(144);
    expect(runs).toEqual([]);
    view.unmount();
    above = "none";
    size = { w: 560, h: 300 };
    const phone = open();
    turn(phone, "1", 600);
    expect(room().style.getPropertyValue("--k-head")).toBe("");
    expect(runs[0]!.keyframes[0]).not.toHaveProperty("marginTop");
  });
  it("takes the next change up again after the window changed its size, and says that it has settled", () => {
    const settled = vi.fn();
    render(<Box rows={["Name"]} page="0" onSettle={settled} />);
    observer().fire();
    change({ h: 400 });
    settled.mockClear();
    resizeWindow(1000);
    expect(settled).toHaveBeenCalledOnce();
    change({ h: 460 });
    expect(runs).toHaveLength(2);
  });
  it("goes on moving at a phone's foot when the window changes its size", () => {
    above = "none";
    open();
    change({ h: 400 });
    resizeWindow(600);
    expect(runs[0]!.cancelled).toBe(false);
  });
  it("starts anew from where it is when a page has the very height it was growing to, but another place", () => {
    const view = open();
    use("click");
    change({ h: 500 });
    reached = { w: 560, h: 380 };
    turn(view, "1", 500);
    expect(box().offsetTop).toBe(134);
    expect(runs[1]!.keyframes[0]).toEqual({ width: "560px", height: "380px", marginTop: "100px" });
  });
  it("gives the room over it back to the stylesheet when it stands in the middle no more", () => {
    const view = open();
    expect(room().style.getPropertyValue("--k-head")).toBe("0 1 210px");
    turn(view, undefined, 300);
    expect(room().style.getPropertyValue("--k-head")).toBe("");
  });
  it("leaves a box without a page alone", () => {
    render(<Box rows={["Name"]} />);
    resizeWindow(1000);
    expect(room().style.getPropertyValue("--k-head")).toBe("");
  });
});
