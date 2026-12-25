import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { useSwipeDismiss } from "./swipe-dismiss.js";

function Sheet({ onDismiss, open = true, onDrag }: { onDismiss: () => void; open?: boolean; onDrag?: (out: number | null) => void }) {
  const [el, setEl] = useState<HTMLDivElement | null>(null);
  useSwipeDismiss(el, "left", onDismiss, open, undefined, onDrag);
  return (
    <div ref={setEl} data-testid="sheet">
      Navigation
    </div>
  );
}

function setup() {
  const onDismiss = vi.fn();
  render(<Sheet onDismiss={onDismiss} />);
  const sheet = screen.getByTestId("sheet");
  Object.defineProperty(sheet, "offsetWidth", { configurable: true, value: 320 });
  return { sheet, onDismiss };
}

type Point = { x: number; y?: number; at: number; id?: number; type?: string; primary?: boolean; coalesced?: { x: number; at: number }[] };
function event(kind: string, p: Point) {
  const e = new PointerEvent(kind, {
    clientX: p.x,
    clientY: p.y ?? 400,
    pointerId: p.id ?? 1,
    pointerType: p.type ?? "touch",
    isPrimary: p.primary ?? true,
    button: 0,
  });
  Object.defineProperty(e, "timeStamp", { value: p.at });
  return e;
}
function send(el: HTMLElement, kind: "pointerdown" | "pointermove" | "pointerup", p: Point) {
  const e = event(kind, p);
  if (p.coalesced) Object.defineProperty(e, "getCoalescedEvents", { value: () => p.coalesced!.map((c) => event(kind, { ...p, ...c })) });
  act(() => {
    el.dispatchEvent(e);
  });
}
function swipe(el: HTMLElement, xs: number[], step: number, extra: Partial<Point> = {}) {
  send(el, "pointerdown", { x: xs[0]!, at: 0, ...extra });
  xs.slice(1).forEach((x, i) => send(el, "pointermove", { x, at: (i + 1) * step, ...extra }));
  send(el, "pointerup", { x: xs.at(-1)!, at: xs.length * step, ...extra });
}

describe("useSwipeDismiss", () => {
  it("lets go of a sheet that is closed in the middle of a drag, by Escape or going back", () => {
    const onDrag = vi.fn();
    const onDismiss = vi.fn();
    const { rerender } = render(<Sheet onDismiss={onDismiss} onDrag={onDrag} />);
    const sheet = screen.getByTestId("sheet");
    Object.defineProperty(sheet, "offsetWidth", { configurable: true, value: 320 });
    send(sheet, "pointerdown", { x: 300, at: 0 });
    send(sheet, "pointermove", { x: 200, at: 100 });
    expect(sheet).toHaveStyle({ transform: "translateX(-100px)" });
    rerender(<Sheet onDismiss={onDismiss} onDrag={onDrag} open={false} />);
    expect(sheet.style.transform).toBe("");
    expect(sheet).not.toHaveAttribute("data-swiping");
    expect(onDrag).toHaveBeenLastCalledWith(null);
  });

  it("follows a finger toward the edge and lets a quick flick close the sheet, however short", () => {
    const { sheet, onDismiss } = setup();
    send(sheet, "pointerdown", { x: 200, at: 0 });
    send(sheet, "pointermove", { x: 180, at: 10 });
    expect(sheet).toHaveStyle({ transform: "translateX(-20px)" });
    expect(sheet).toHaveAttribute("data-swiping");
    send(sheet, "pointermove", { x: 160, at: 20 });
    send(sheet, "pointerup", { x: 160, at: 30 });
    expect(onDismiss).toHaveBeenCalledTimes(1);
    expect(sheet).toHaveStyle({ transform: "translateX(-100%)" });
    expect(sheet).not.toHaveAttribute("data-swiping");
  });

  it("closes after a slow drag past a quarter of its width, and springs back from a shorter one", () => {
    const { sheet, onDismiss } = setup();
    swipe(sheet, [200, 180, 160, 140], 400);
    expect(onDismiss).not.toHaveBeenCalled();
    expect(sheet.style.transform).toBe("");
    swipe(sheet, [200, 170, 140, 110], 400);
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it("reads a flick from the last moments only, so a slow drag that crosses the slop just before release stays open", () => {
    const { sheet, onDismiss } = setup();
    send(sheet, "pointerdown", { x: 200, at: 0 });
    for (let i = 1; i <= 9; i++) send(sheet, "pointermove", { x: 200 - i, at: i * 20 });
    send(sheet, "pointerup", { x: 191, at: 196 });
    expect(onDismiss).not.toHaveBeenCalled();
    expect(sheet.style.transform).toBe("");
  });

  it("stays open for a steady drag just under the flick speed whose moves straddle the start of the last 100ms", () => {
    const { sheet, onDismiss } = setup();
    send(sheet, "pointerdown", { x: 200, at: 0 });
    for (let i = 1; i <= 6; i++) send(sheet, "pointermove", { x: 200 - 2 * i, at: 19 * i });
    send(sheet, "pointerup", { x: 188, at: 117 });
    expect(onDismiss).not.toHaveBeenCalled();
  });

  it("stays open for a slow drag whose moves the browser coalesced around the start of the last 100ms", () => {
    const { sheet, onDismiss } = setup();
    send(sheet, "pointerdown", { x: 200, at: 0 });
    for (const [x, at] of [
      [198, 16],
      [197, 32],
      [195, 48],
      [192, 80],
      [190, 96],
      [188, 112],
      [187, 128],
      [185, 144],
      [183, 160],
    ] as const)
      send(sheet, "pointermove", { x, at });
    send(sheet, "pointerup", { x: 183, at: 161 });
    expect(onDismiss).not.toHaveBeenCalled();
  });

  it("closes on a quick flick after the finger rested, even when the flick arrives as one move", () => {
    const { sheet, onDismiss } = setup();
    send(sheet, "pointerdown", { x: 200, at: 0 });
    send(sheet, "pointermove", { x: 175, at: 2000 });
    send(sheet, "pointerup", { x: 175, at: 2016 });
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it("closes on a short flick after a rest that slows down before the release", () => {
    const { sheet, onDismiss } = setup();
    send(sheet, "pointerdown", { x: 200, at: 0 });
    send(sheet, "pointermove", { x: 180, at: 1000 });
    for (const [x, at] of [
      [179, 1016],
      [178, 1032],
      [177, 1048],
      [176, 1064],
      [175, 1080],
    ] as const)
      send(sheet, "pointermove", { x, at });
    send(sheet, "pointerup", { x: 175, at: 1090 });
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it("reads the moves a browser packs into one event, so a slow drag delivered late stays open", () => {
    const { sheet, onDismiss } = setup();
    send(sheet, "pointerdown", { x: 200, at: 0 });
    send(sheet, "pointermove", {
      x: 188,
      at: 1000,
      coalesced: [
        { x: 198, at: 900 },
        { x: 196, at: 925 },
        { x: 193, at: 950 },
        { x: 190, at: 975 },
        { x: 188, at: 1000 },
      ],
    });
    send(sheet, "pointerup", { x: 188, at: 1001 });
    expect(onDismiss).not.toHaveBeenCalled();
  });

  it("stays open when the finger pauses after a flick before lifting", () => {
    const { sheet, onDismiss } = setup();
    send(sheet, "pointerdown", { x: 200, at: 0 });
    send(sheet, "pointermove", { x: 175, at: 120 });
    send(sheet, "pointerup", { x: 175, at: 420 });
    expect(onDismiss).not.toHaveBeenCalled();
  });

  it("resists a drag away from the edge and never closes for it", () => {
    const { sheet, onDismiss } = setup();
    send(sheet, "pointerdown", { x: 100, at: 0 });
    send(sheet, "pointermove", { x: 220, at: 10 });
    const moved = Number(/translateX\(([\d.]+)px\)/.exec(sheet.style.transform)?.[1]);
    expect(moved).toBeGreaterThan(0);
    expect(moved).toBeLessThan(40);
    send(sheet, "pointerup", { x: 220, at: 20 });
    expect(onDismiss).not.toHaveBeenCalled();
  });

  it("leaves vertical drags to scrolling, and ignores the mouse and a second finger", () => {
    const { sheet, onDismiss } = setup();
    send(sheet, "pointerdown", { x: 200, y: 400, at: 0 });
    send(sheet, "pointermove", { x: 195, y: 300, at: 10 });
    send(sheet, "pointermove", { x: 100, y: 290, at: 20 });
    send(sheet, "pointerup", { x: 100, y: 290, at: 30 });
    swipe(sheet, [200, 150, 100], 10, { type: "mouse" });
    send(sheet, "pointerdown", { x: 200, at: 0 });
    send(sheet, "pointerdown", { x: 300, at: 5, id: 2, primary: false });
    send(sheet, "pointermove", { x: 100, at: 10, id: 2, primary: false });
    send(sheet, "pointerup", { x: 100, at: 15, id: 2, primary: false });
    expect(sheet.style.transform).toBe("");
    expect(onDismiss).not.toHaveBeenCalled();
  });
});
