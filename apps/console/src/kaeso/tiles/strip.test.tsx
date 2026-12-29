import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { TilesStrip, labelsFor } from "./strip";

const STEPS = [4, 8, 0, 6].map((value, i) => ({ label: `${i + 1} Dec`, name: `${i + 1} December`, value, before: 3, partial: i === 3 }));

beforeEach(() => void vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(400));
afterEach(() => vi.restoreAllMocks());

const onPoint = vi.fn();
function Strip(props: { worse?: boolean }) {
  const [held, setHeld] = useState<number | null>(null);
  return <TilesStrip aria-label="Point in time" steps={STEPS} formatValue={(v) => `$${v}`} held={held} onHold={setHeld} onPoint={onPoint} {...props} />;
}
const bars = () => [...document.querySelectorAll<SVGRectElement>("[data-step]")];
const slider = () => screen.getByRole("slider", { name: "Point in time" });

describe("TilesStrip", () => {
  it("draws each step beside its counterpart, the one still counting fainter", () => {
    render(<Strip />);
    expect(bars().map((b) => Number(b.getAttribute("height")))).toEqual([32, 64, 0, 48]);
    expect(bars().map((b) => b.getAttribute("opacity"))).toEqual(["1", "1", "1", "0.45"]);
    expect(document.querySelectorAll("[data-before]")).toHaveLength(4);
    expect(slider()).toHaveAttribute("aria-valuetext", "4 December: $6");
  });

  it("points at a step under the pointer, holds it on a press and lets go on the next", () => {
    render(<Strip />);
    vi.spyOn(slider(), "getBoundingClientRect").mockReturnValue({ left: 100 } as DOMRect);
    fireEvent.pointerMove(slider(), { clientX: 250 });
    expect(onPoint).toHaveBeenLastCalledWith(1);
    expect(bars().map((b) => b.getAttribute("opacity"))).toEqual(["0.35", "1", "0.35", "0.35"]);
    fireEvent.click(slider(), { clientX: 250 });
    fireEvent.pointerLeave(slider());
    expect(onPoint).toHaveBeenLastCalledWith(null);
    expect(slider()).toHaveAttribute("aria-valuetext", "2 December: $8");
    fireEvent.pointerMove(slider(), { clientX: 250 });
    fireEvent.click(slider(), { clientX: 250 });
    fireEvent.pointerLeave(slider());
    expect(slider()).toHaveAttribute("aria-valuetext", "4 December: $6");
  });

  it("moves by the keyboard, holds with Enter and lets go with Escape", async () => {
    const user = userEvent.setup();
    render(<Strip />);
    await user.tab();
    await user.keyboard("{ArrowLeft}{ArrowLeft}");
    expect(slider()).toHaveAttribute("aria-valuetext", "2 December: $8");
    await user.keyboard("{Enter}{ArrowRight}{Escape}");
    expect(slider()).toHaveAttribute("aria-valuetext", "4 December: $6");
    await user.keyboard("{Home}");
    expect(onPoint).toHaveBeenLastCalledWith(0);
  });

  it("labels the last step always, and of months as many as fit with each year's first", () => {
    const day = (label: string) => ({ label, name: label, value: 1 });
    const days = Array.from({ length: 30 }, (_, i) => day(`${i + 1} Dec`));
    expect(labelsFor(days, 36).at(-1)).toBe(29);
    const months = Array.from({ length: 24 }, (_, i) => ({ ...day(i % 12 === 0 ? String(2025 + i / 12) : "Mar"), opens: i % 12 === 0 }));
    const weeks = months.flatMap((m) => [m, day(""), day(""), day("")]);
    expect(labelsFor(weeks, 40)).toHaveLength(24);
    expect(labelsFor(weeks, 5)).toEqual([0, 12, 24, 36, 48, 60, 72, 84]);
    expect(labelsFor(weeks, 1.2)).toEqual([0, 48]);
    expect(labelsFor(weeks, 0.1)).toEqual([0]);
    expect(labelsFor([], 10)).toEqual([]);
  });

  it("holds the step a finger taps, which pointed at nothing before", () => {
    render(<Strip />);
    vi.spyOn(slider(), "getBoundingClientRect").mockReturnValue({ left: 100 } as DOMRect);
    fireEvent.click(slider(), { clientX: 250 });
    expect(slider()).toHaveAttribute("aria-valuetext", "2 December: $8");
    fireEvent.click(slider(), { clientX: 250 });
    expect(slider()).toHaveAttribute("aria-valuetext", "4 December: $6");
  });

  it("is red where more is worse, and nothing where there is no step", () => {
    const { rerender } = render(<Strip worse />);
    expect(slider().parentElement).toHaveClass("tiles-red");
    rerender(<TilesStrip aria-label="Point in time" steps={[]} formatValue={String} onHold={vi.fn()} onPoint={onPoint} />);
    expect(screen.queryByRole("slider")).not.toBeInTheDocument();
  });

  it("goes on step by step with the arrow keys, holds with Enter, and leaves other keys alone", () => {
    render(<Strip />);
    slider().focus();
    for (const [key, step] of [
      ["ArrowDown", 2],
      ["ArrowUp", 3],
      ["Home", 0],
      ["End", 3],
    ] as const) {
      fireEvent.keyDown(slider(), { key });
      expect(onPoint).toHaveBeenLastCalledWith(step);
    }
    onPoint.mockClear();
    fireEvent.keyDown(slider(), { key: "End" });
    expect(onPoint).not.toHaveBeenCalled();
    fireEvent.keyDown(slider(), { key: "Enter" });
    expect(document.querySelector("circle")).toBeInTheDocument();
    fireEvent.keyDown(slider(), { key: "Enter" });
    expect(document.querySelector("circle")).not.toBeInTheDocument();
    expect(fireEvent.keyDown(slider(), { key: "a" })).toBe(true);
    fireEvent.blur(slider());
    expect(onPoint).toHaveBeenLastCalledWith(null);
  });

  it("keeps the first and the last label inside, and one label where none has room", () => {
    const long = "a label much wider than half of the strip it stands under";
    const both = [
      { label: long, name: "", value: 1 },
      { label: "", name: "", value: 1 },
      { label: "", name: "", value: 1 },
      { label: long, name: "", value: 1 },
    ];
    const { unmount } = render(<TilesStrip aria-label="Point in time" steps={both.slice(0, 2)} formatValue={String} onHold={onPoint} onPoint={onPoint} />);
    expect(document.querySelector("text")).toHaveAttribute("text-anchor", "start");
    unmount();
    render(<TilesStrip aria-label="Point in time" steps={both.slice(1)} formatValue={String} onHold={onPoint} onPoint={onPoint} />);
    expect(document.querySelector("text")).toHaveAttribute("text-anchor", "end");
    const months = Array.from({ length: 24 }, (_, i) => ({ label: i % 2 ? "" : `Month ${i}`, name: "", value: 1, opens: i === 12 }));
    expect(labelsFor(months, 0.5)).toEqual([12]);
  });

  it("draws a period of nothing as an empty line", () => {
    render(
      <TilesStrip
        aria-label="Point in time"
        steps={STEPS.map(({ before: _, ...s }) => ({ ...s, value: 0 }))}
        formatValue={String}
        onHold={onPoint}
        onPoint={onPoint}
      />,
    );
    expect(bars().every((b) => b.getAttribute("height") === "0")).toBe(true);
    expect(document.querySelectorAll("[data-before]")).toHaveLength(0);
  });

  it("goes on without the step pointed at where a shorter period has it no more", () => {
    const strip = (steps: typeof STEPS) => (
      <TilesStrip aria-label="Point in time" steps={steps} formatValue={(v) => `$${v}`} onHold={onPoint} onPoint={onPoint} />
    );
    const { rerender } = render(strip(STEPS));
    vi.spyOn(slider(), "getBoundingClientRect").mockReturnValue({ left: 0 } as DOMRect);
    fireEvent.pointerMove(slider(), { clientX: 390 });
    expect(slider()).toHaveAttribute("aria-valuetext", "4 December: $6");
    rerender(strip(STEPS.slice(0, 1)));
    expect(slider()).toHaveAttribute("aria-valuetext", "1 December: $4");
    expect(bars().map((b) => b.getAttribute("opacity"))).toEqual(["1"]);
  });

  it("lets go at a second press that comes before the first is drawn, and holds again at a third", () => {
    render(<TilesStrip aria-label="Point in time" steps={STEPS} formatValue={String} onHold={onPoint} onPoint={() => {}} />);
    vi.spyOn(slider(), "getBoundingClientRect").mockReturnValue({ left: 0 } as DOMRect);
    onPoint.mockClear();
    for (let i = 0; i < 3; i++) fireEvent.click(slider(), { clientX: 390 });
    expect(onPoint.mock.calls).toEqual([[STEPS.length - 1], [null], [STEPS.length - 1]]);
  });
});
