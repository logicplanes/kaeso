import { act, fireEvent, render, screen } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useKeptRow } from "./kept-row.js";

const TOP = 100;
let above = 8;
let tall = 44;

/** Thirty rows under what stands above them; `drawn` makes the rows new elements, as another shape of the page does. */
function Page({ drawn = "table" }: { drawn?: string }) {
  const body = useRef<HTMLDivElement>(null);
  useKeptRow(body);
  return (
    <div ref={body} data-testid="body">
      {Array.from({ length: 30 }, (_, i) => (
        <div key={`${drawn}-${i}`} {...(drawn === "table" ? { "data-row-index": i } : { "data-row": "", "data-index": i })} />
      ))}
    </div>
  );
}
const body = () => screen.getByTestId("body");
const paint = () => act(() => vi.advanceTimersByTime(40));
const resize = (width: number) => {
  vi.stubGlobal("innerWidth", width);
  fireEvent(window, new Event("resize"));
};

beforeEach(() => {
  [above, tall] = [8, 44];
  vi.useFakeTimers();
  vi.stubGlobal("innerWidth", 820);
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    if (this.dataset.testid) return new DOMRect(0, TOP, 600, 700);
    const i = Number(this.dataset.index ?? this.dataset.rowIndex);
    return new DOMRect(0, TOP + above + i * tall - (this.parentElement?.scrollTop ?? 0), 600, tall);
  });
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("a page that takes another shape", () => {
  it("stays on the row at its top, whatever height the rows get and what moves in above them, and comes back exactly", () => {
    const { rerender } = render(<Page />);
    body().scrollTop = 900;
    resize(600);
    [above, tall] = [96, 58];
    rerender(<Page drawn="list" />);
    paint();
    // Row 20 began 12px above the top.
    expect(body().scrollTop).toBe(96 + 20 * 58 + 12);
    resize(820);
    [above, tall] = [8, 44];
    rerender(<Page />);
    paint();
    expect(body().scrollTop).toBe(900);
  });

  it("leaves a page alone at its top, within one shape, and where the row is gone", () => {
    const { rerender, unmount } = render(<Page />);
    resize(600);
    above = 96;
    paint();
    expect(body().scrollTop).toBe(0);
    body().scrollTop = 500;
    resize(610);
    tall = 58;
    paint();
    expect(body().scrollTop).toBe(500);
    resize(820);
    rerender(<div data-testid="body" />);
    paint();
    unmount();
  });
});
