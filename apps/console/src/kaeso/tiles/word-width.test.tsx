import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const pen = { font: "", measureText: vi.fn((words: string) => ({ width: words.length * 7.4 })) };
let heard: (() => void) | undefined;
const fonts = { status: "loading", addEventListener: vi.fn((_: string, tell: () => void) => (heard = tell)), removeEventListener: vi.fn() };

describe("how wide words are", () => {
  beforeEach(() => {
    vi.resetModules();
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(pen as unknown as null);
    Object.defineProperty(document, "fonts", { configurable: true, value: fonts });
    fonts.status = "loading";
    pen.measureText.mockClear();
  });
  afterEach(() => {
    vi.restoreAllMocks();
    Reflect.deleteProperty(document, "fonts");
  });

  it("is measured in the page's own type, every digit as the widest, and kept once the type is there", async () => {
    const { wide } = await import("./word-width");
    expect(wide("$12")).toBe(24);
    expect(pen.measureText).toHaveBeenLastCalledWith("$00");
    expect(pen.font).toMatch(/^500 14px /);
    wide("$34");
    expect(pen.measureText).toHaveBeenCalledTimes(2);
    fonts.status = "loaded";
    wide("$56", 12);
    wide("$78", 12);
    expect(pen.measureText).toHaveBeenCalledTimes(3);
  });

  it("is told anew when the type has arrived", async () => {
    const { useWordWidth } = await import("./word-width");
    const seen = new Set<unknown>();
    function Words() {
      const wide = useWordWidth();
      seen.add(wide);
      return <p>{wide("abc")}</p>;
    }
    const { unmount } = render(<Words />);
    expect(screen.getByText("24")).toBeInTheDocument();
    fonts.status = "loaded";
    act(() => heard?.());
    expect(seen.size).toBe(2);
    unmount();
    expect(fonts.removeEventListener).toHaveBeenCalled();
  });
});
