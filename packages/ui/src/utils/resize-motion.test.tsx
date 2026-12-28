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
  playState: AnimationPlayState;
  currentTime: number;
  onfinish: (() => void) | null;
}

let size = { w: 560, h: 300 };
let reached = { w: 0, h: 0 };
let tokens: Record<string, string> = {};
let runs: FakeAnimation[] = [];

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
    playState: "running",
    onfinish: null,
    pause: vi.fn(() => (run.playState = "paused")),
    play: vi.fn(() => (run.playState = "running")),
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
  size = { w: 560, h: 300 };
  tokens = { "--k-duration-dialog": "200ms", "--k-ease-drawer": "cubic-bezier(0.32, 0.72, 0, 1)" };
  vi.stubGlobal("ResizeObserver", FakeObserver);
  vi.spyOn(window, "getComputedStyle").mockImplementation((el) => {
    const shown = el.hasAttribute("data-resizing") ? reached : size;
    return {
      width: `${shown.w}px`,
      height: `${shown.h}px`,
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
  describe("while it is pressed", () => {
    const press = (button = 0) => act(() => void box().dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, button })));
    beforeEach(() => vi.useFakeTimers());
    afterEach(() => vi.useRealTimers());

    it("stands still, so the button under the finger gets its click, and goes on after it", () => {
      render(<Box rows={["Name"]} />);
      observer().fire();
      change({ h: 420 });
      press();
      expect(runs[0]!.pause).toHaveBeenCalledOnce();
      window.dispatchEvent(new Event("pointerup"));
      expect(runs[0]!.play, "not before the click").not.toHaveBeenCalled();
      vi.runAllTimers();
      expect(runs[0]!.play).toHaveBeenCalledOnce();
    });
    it("stays still also when its parts are laid out anew meanwhile", () => {
      render(<Box rows={["Name"]} />);
      observer().fire();
      change({ w: 720, h: 420 });
      press();
      observer().fire();
      expect(runs).toHaveLength(2);
      expect(runs[1]!.pause).toHaveBeenCalledOnce();
    });
    it("waits with what arrives only then, and moves once the press is over", () => {
      render(<Box rows={["Name"]} />);
      observer().fire();
      press();
      change({ h: 420 });
      expect(runs[0]!.keyframes[0]).toEqual({ width: "560px", height: "300px" });
      expect(runs[0]!.pause).toHaveBeenCalledOnce();
      window.dispatchEvent(new Event("pointercancel"));
      vi.runAllTimers();
      expect(runs[0]!.play).toHaveBeenCalledOnce();
    });
    it("waits with reduced motion too, and then has its new size at once, also when it is told of it twice", () => {
      vi.stubGlobal("matchMedia", (q: string) => ({ matches: q.includes("reduce"), addEventListener() {}, removeEventListener() {} }));
      render(<Box rows={["Name"]} />);
      observer().fire();
      press();
      change({ h: 420 });
      observer().fire();
      expect(runs.map((run) => run.options.duration)).toEqual([1, 1]);
      expect(runs[1]!.pause).toHaveBeenCalledOnce();
      window.dispatchEvent(new Event("pointerup"));
      change({ h: 500 });
      expect(runs, "what the click itself changes doesn't wait").toHaveLength(2);
    });
    it("stops a part that opens inside it, and lets it go on only if it still does", () => {
      render(<Box rows={["Name", "Expiry"]} />);
      const part = (text: string) => {
        const run = animate([], {});
        const el = screen.getByText(text);
        el.className = "collapse-motion";
        Object.assign(el, { getAnimations: () => [run] });
        return run;
      };
      const [opens, closed] = [part("Name"), part("Expiry")];
      press();
      expect([opens.playState, closed.playState]).toEqual(["paused", "paused"]);
      closed.playState = "idle";
      window.dispatchEvent(new Event("pointerup"));
      vi.runAllTimers();
      expect(opens.play).toHaveBeenCalledOnce();
      expect(closed.play).not.toHaveBeenCalled();
    });
    it("counts the main button alone, and a press that opens the browser's menu is over with it", () => {
      render(<Box rows={["Name"]} />);
      observer().fire();
      press(2);
      change({ h: 420 });
      expect(runs[0]!.pause).not.toHaveBeenCalled();
      press();
      window.dispatchEvent(new Event("contextmenu"));
      change({ h: 500 });
      expect(runs[1]!.pause).not.toHaveBeenCalled();
    });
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
  it("snaps while a list, a menu or a calendar anchored to a field is open or closing, so the popup never chases a moving field", () => {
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
    positioner.innerHTML = '<div role="dialog"><table role="grid"></table></div>';
    change({ h: 420 });
    expect(runs).toHaveLength(1);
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

describe("a box over the page", () => {
  const open = () => {
    const view = render(<Box rows={["Name"]} page="0" />);
    observer().fire();
    return view;
  };
  const turn = (view: ReturnType<typeof render>, page: string, h: number) => {
    size = { w: 560, h };
    view.rerender(<Box rows={["Name"]} page={page} />);
  };
  const search = (type = "search") => {
    const field = Object.assign(document.createElement("input"), { type });
    screen.getByTestId("frame").append(field);
    act(() => void field.dispatchEvent(new Event("input", { bubbles: true })));
    field.remove();
  };
  const resizeWindow = (height: number) => {
    vi.stubGlobal("innerHeight", height);
    act(() => void window.dispatchEvent(new Event("resize")));
  };
  const onPhone = () => vi.stubGlobal("matchMedia", (q: string) => ({ matches: q.includes("coarse"), addEventListener() {}, removeEventListener() {} }));

  it("leaves its place to its styles, whatever was pressed or typed in it", () => {
    open();
    for (const event of ["click", "keydown", "input"]) act(() => void screen.getByTestId("frame").dispatchEvent(new Event(event, { bubbles: true })));
    change({ h: 420 });
    expect(runs[0]!.keyframes).toEqual([
      { width: "560px", height: "300px" },
      { width: "560px", height: "420px" },
    ]);
    expect(box().style.cssText + box().parentElement!.style.cssText).toBe("");
  });
  it("keeps its height while somebody searches in its list, until another page or a window of another size", () => {
    const view = open();
    search("text");
    expect(box().style.minHeight, "a field that filters nothing").toBe("");
    search();
    expect(box().style.minHeight).toBe("300px");
    size = { w: 560, h: 340 };
    search();
    expect(box().style.minHeight, "as high as when the search began").toBe("300px");
    turn(view, "1", 200);
    expect(box().style.minHeight).toBe("");
    search();
    resizeWindow(1000);
    expect(box().style.minHeight).toBe("");
  });
  it("leaves its height alone at a phone's foot, where the keyboard needs the room", () => {
    onPhone();
    open();
    search();
    expect(box().style.minHeight).toBe("");
  });
  it("has its new size at once when the window changes its own, also on its way, and moves again with the next change", () => {
    const settled = vi.fn();
    render(<Box rows={["Name"]} page="0" onSettle={settled} />);
    observer().fire();
    change({ h: 400 });
    settled.mockClear();
    resizeWindow(1000);
    expect(runs[0]!.cancelled).toBe(true);
    expect(settled).toHaveBeenCalledOnce();
    expect(runs).toHaveLength(1);
    change({ h: 460 });
    expect(runs).toHaveLength(2);
  });
  it("goes on moving at a phone's foot when the window changes its size", () => {
    onPhone();
    open();
    change({ h: 400 });
    resizeWindow(600);
    expect(runs[0]!.cancelled).toBe(false);
  });
});
